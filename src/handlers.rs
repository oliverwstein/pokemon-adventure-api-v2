use std::sync::Arc;
use chrono::Utc;

use pokemon_adventure::{
    battle::{state::{BattleState, EventBus, TurnRng, BattleEvent as EngineBattleEvent}, engine::resolve_turn},
    player::PlayerAction,
    prefab_teams::{create_battle_player_from_prefab, create_random_npc_team},
};

use crate::auth::AuthService;
use crate::database::{UserDatabase, BattleDatabase};
use crate::types::{
    Battle, BattleId, Username, BattleStatus, BattleEvent, BattleEventType,
    RegisterRequest, StartNpcBattleRequest, BattleActionRequest,
    PublicBattleState, ApiResponse, AvailableTeamsResponse, NpcOpponentsResponse,
    PrefabTeam, NpcOpponent
};
use crate::errors::ApiError;

pub struct BattleService<U: UserDatabase, B: BattleDatabase> {
    auth_service: AuthService<Arc<U>>,
    battle_db: Arc<B>,
    user_db: Arc<U>,
}

impl<U: UserDatabase + 'static, B: BattleDatabase + 'static> BattleService<U, B> {
    pub fn new(user_db: Arc<U>, battle_db: Arc<B>) -> Self {
        let auth_service = AuthService::new(Arc::clone(&user_db));
        Self {
            auth_service,
            battle_db,
            user_db,
        }
    }

    /// Register a new user
    pub async fn register_user(&self, request: RegisterRequest) -> Result<ApiResponse, ApiError> {
        let user = self.auth_service.register_user(request.username, request.password).await?;
        
        Ok(ApiResponse {
            success: true,
            message: format!("User '{}' registered successfully", user.username.0),
            data: None,
        })
    }

    /// Get available prefab teams
    pub async fn get_available_teams(&self) -> Result<AvailableTeamsResponse, ApiError> {
        // These would typically come from the pokemon-adventure engine
        // For now, hardcode the teams that we know exist
        let teams = vec![
            PrefabTeam {
                id: "venusaur_team".to_string(),
                name: "Grass Masters".to_string(),
                description: "Venusaur-led team with strong Grass/Poison types".to_string(),
                pokemon_count: 6,
                average_level: 60,
            },
            PrefabTeam {
                id: "blastoise_team".to_string(),
                name: "Water Specialists".to_string(),
                description: "Blastoise-led team with defensive water strategies".to_string(),
                pokemon_count: 6,
                average_level: 60,
            },
            PrefabTeam {
                id: "charizard_team".to_string(),
                name: "Fire Power".to_string(),
                description: "Charizard-led team with aggressive fire tactics".to_string(),
                pokemon_count: 6,
                average_level: 60,
            },
        ];

        Ok(AvailableTeamsResponse { teams })
    }

    /// Get available NPC opponents
    pub async fn get_npc_opponents(&self) -> Result<NpcOpponentsResponse, ApiError> {
        let opponents = vec![
            NpcOpponent {
                id: "gym_leader_easy".to_string(),
                name: "Gym Leader Brock".to_string(),
                description: "Rock-type specialist with defensive strategies".to_string(),
                difficulty: "Easy".to_string(),
            },
            NpcOpponent {
                id: "gym_leader_medium".to_string(),
                name: "Gym Leader Misty".to_string(),
                description: "Water-type master with balanced tactics".to_string(),
                difficulty: "Medium".to_string(),
            },
            NpcOpponent {
                id: "gym_leader_hard".to_string(),
                name: "Gym Leader Lt. Surge".to_string(),
                description: "Electric-type powerhouse with aggressive tactics".to_string(),
                difficulty: "Hard".to_string(),
            },
        ];

        Ok(NpcOpponentsResponse { opponents })
    }

    /// Start a new NPC battle
    pub async fn start_npc_battle(&self, request: StartNpcBattleRequest) -> Result<ApiResponse, ApiError> {
        // Authenticate user
        let user = self.auth_service.authenticate(&request.auth).await?;
        
        // Check if user is already in a battle
        if user.active_battle_id.is_some() {
            return Err(ApiError::invalid_action(
                "You are already in an active battle. Use /battle/action to continue or forfeit first."
            ));
        }

        // Create battle ID
        let npc_name = self.get_npc_name(&request.opponent_id)?;
        let battle_id = BattleId::new(&user.username.0, &npc_name);

        // Create battle state using pokemon-adventure engine
        let battle_state = self.create_battle_state(&user.username.0, &request.team_id, &request.opponent_id).await?;

        // Create initial battle events
        let events = vec![
            BattleEvent {
                turn_number: 0,
                timestamp: Utc::now(),
                event_type: BattleEventType::BattleStart,
                message: format!("{} challenges {} to a Pokemon battle!", user.username.0, npc_name),
                raw_data: None,
            }
        ];

        // Create battle record
        let battle = Battle {
            battle_id: battle_id.clone(),
            player1_username: user.username.clone(),
            player2_username: Username(format!("npc_{}", request.opponent_id)),
            status: BattleStatus::InProgress,
            battle_state,
            events,
            created_at: Utc::now(),
            last_updated: Utc::now(),
        };

        // Save battle to database
        self.battle_db.create_battle(&battle).await?;

        // Update user's active battle
        self.auth_service.set_active_battle(&user.username, Some(battle_id.clone())).await?;

        Ok(ApiResponse {
            success: true,
            message: format!("Battle started! Battle ID: {}", battle_id),
            data: Some(serde_json::json!({
                "battle_id": battle_id,
                "message": "Battle started! Choose your first action."
            })),
        })
    }

    /// Submit a battle action
    pub async fn submit_battle_action(&self, request: BattleActionRequest) -> Result<ApiResponse, ApiError> {
        // Authenticate user
        let user = self.auth_service.authenticate(&request.auth).await?;
        
        // Get user's active battle
        let battle_id = user.active_battle_id
            .ok_or_else(|| ApiError::no_active_battle(&user.username.0))?;

        // Load battle from database
        let mut battle = self.battle_db.get_battle(&battle_id).await?
            .ok_or_else(|| ApiError::battle_not_found(&battle_id.0))?;

        // Verify user is participant
        if battle.player1_username != user.username {
            return Err(ApiError::not_authorized(&user.username.0));
        }

        // Check if battle is still in progress
        if battle.status != BattleStatus::InProgress {
            return Err(ApiError::invalid_action("Battle is no longer in progress"));
        }

        // Process the action using pokemon-adventure engine
        let (updated_battle_state, battle_events) = self.process_battle_action(
            battle.battle_state,
            &request.action,
            &user.username.0
        ).await?;

        // Update battle record
        battle.battle_state = updated_battle_state;
        battle.events.extend(battle_events.clone());
        battle.last_updated = Utc::now();

        // Check if battle ended
        if self.is_battle_finished(&battle.battle_state) {
            battle.status = self.determine_winner(&battle.battle_state, &user.username);
            // Clear user's active battle
            self.auth_service.set_active_battle(&user.username, None).await?;
        }

        // Save updated battle
        self.battle_db.update_battle(&battle).await?;

        // Create response with recent events
        let event_messages: Vec<String> = battle_events.iter().map(|e| e.message.clone()).collect();
        
        let message = if battle.status != BattleStatus::InProgress {
            format!("Battle ended! {}", self.get_battle_result_message(&battle.status))
        } else {
            "Action processed successfully. Choose your next move.".to_string()
        };

        Ok(ApiResponse {
            success: true,
            message,
            data: Some(serde_json::json!({
                "events": event_messages,
                "battle_status": battle.status,
                "battle_id": battle.battle_id
            })),
        })
    }

    /// Get public battle state
    pub async fn get_battle_state(&self, battle_id: &BattleId) -> Result<PublicBattleState, ApiError> {
        let battle = self.battle_db.get_battle(battle_id).await?
            .ok_or_else(|| ApiError::battle_not_found(&battle_id.0))?;

        let current_turn = battle.events.iter()
            .filter(|e| matches!(e.event_type, BattleEventType::TurnEnd))
            .count() as u32;

        Ok(PublicBattleState {
            battle_id: battle.battle_id,
            player1_username: battle.player1_username,
            player2_username: battle.player2_username,
            status: battle.status,
            current_turn,
            events: battle.events,
            battle_state: if battle.status == BattleStatus::InProgress {
                Some(battle.battle_state)
            } else {
                None
            },
        })
    }

    /// Get user's current battle
    pub async fn get_user_current_battle(&self, username: &Username) -> Result<Option<PublicBattleState>, ApiError> {
        let user = self.user_db.get_user(username).await?
            .ok_or_else(|| ApiError::user_not_found(&username.0))?;

        if let Some(battle_id) = user.active_battle_id {
            Ok(Some(self.get_battle_state(&battle_id).await?))
        } else {
            Ok(None)
        }
    }

    // Helper methods

    fn get_npc_name(&self, opponent_id: &str) -> Result<String, ApiError> {
        match opponent_id {
            "gym_leader_easy" => Ok("brock".to_string()),
            "gym_leader_medium" => Ok("misty".to_string()),
            "gym_leader_hard" => Ok("lt_surge".to_string()),
            _ => Err(ApiError::invalid_request(format!("Unknown opponent: {}", opponent_id))),
        }
    }

    async fn create_battle_state(&self, player_name: &str, team_id: &str, opponent_id: &str) -> Result<BattleState, ApiError> {
        // Create player from prefab team
        let player = create_battle_player_from_prefab(
            team_id,
            "player_1".to_string(),
            player_name.to_string(),
        ).map_err(|e| ApiError::engine_error(format!("Failed to create player team: {}", e)))?;

        // Create NPC opponent based on opponent_id
        let npc = match opponent_id {
            "gym_leader_easy" => create_random_npc_team("easy"),
            "gym_leader_medium" => create_random_npc_team("medium"), 
            "gym_leader_hard" => create_random_npc_team("hard"),
            _ => return Err(ApiError::invalid_request(format!("Unknown opponent: {}", opponent_id))),
        }.map_err(|e| ApiError::engine_error(format!("Failed to create NPC team: {}", e)))?;

        // Create battle state
        let battle_id = format!("{}-vs-{}", player_name, self.get_npc_name(opponent_id)?);
        let battle_state = BattleState::new(battle_id, player, npc);

        Ok(battle_state)
    }

    async fn process_battle_action(
        &self,
        mut battle_state: BattleState,
        action: &PlayerAction,
        player_name: &str,
    ) -> Result<(BattleState, Vec<BattleEvent>), ApiError> {
        // Set player action in battle state 
        battle_state.action_queue[0] = Some(action.clone());

        // Generate NPC action automatically
        let npc_action = self.generate_npc_action(&battle_state)?;
        battle_state.action_queue[1] = Some(npc_action);

        // Create turn RNG for deterministic behavior (in production, this would be random)
        let turn_rng = TurnRng::new_for_test(vec![50, 50, 50, 50, 50, 50, 50, 50]);

        // Resolve the turn using pokemon-adventure engine
        let event_bus = resolve_turn(&mut battle_state, turn_rng);

        // Convert engine events to our API events
        let api_events = self.convert_engine_events(event_bus, &battle_state, player_name).await?;

        Ok((battle_state, api_events))
    }

    fn generate_npc_action(&self, battle_state: &BattleState) -> Result<PlayerAction, ApiError> {
        // Simple AI: use the first available move
        // In a more sophisticated implementation, this would analyze the battle state
        let npc_player = &battle_state.players[1];
        
        if let Some(active_pokemon) = npc_player.active_pokemon() {
            // Find first available move with PP > 0
            for (index, move_slot) in active_pokemon.moves.iter().enumerate() {
                if let Some(move_inst) = move_slot {
                    if move_inst.pp > 0 {
                        return Ok(PlayerAction::UseMove { move_index: index });
                    }
                }
            }
        }
        
        // If no moves available, forfeit (this shouldn't happen in normal gameplay)
        Ok(PlayerAction::Forfeit)
    }

    async fn convert_engine_events(
        &self, 
        event_bus: EventBus, 
        battle_state: &BattleState,
        player_name: &str
    ) -> Result<Vec<BattleEvent>, ApiError> {
        let mut api_events = Vec::new();
        let current_turn = battle_state.turn_number;
        
        // Convert pokemon-adventure events to our API event format
        for engine_event in event_bus.events() {
            let event_type = match engine_event {
                EngineBattleEvent::MoveUsed { .. } => BattleEventType::MoveUsed,
                EngineBattleEvent::DamageDealt { .. } => BattleEventType::Damage,
                EngineBattleEvent::StatusApplied { .. } => BattleEventType::StatusChange,
                EngineBattleEvent::PokemonStatusApplied { .. } => BattleEventType::StatusChange,
                EngineBattleEvent::PokemonFainted { .. } => BattleEventType::PokemonFainted,
                EngineBattleEvent::PokemonSwitched { .. } => BattleEventType::PokemonSwitched,
                _ => BattleEventType::PlayerAction, // Default for other events
            };

            let message = format!("{:?}", engine_event); // Use debug format for now
            
            api_events.push(BattleEvent {
                turn_number: current_turn,
                timestamp: Utc::now(),
                event_type,
                message,
                raw_data: Some(serde_json::to_value(engine_event).unwrap_or_default()),
            });
        }

        // Add turn end event
        api_events.push(BattleEvent {
            turn_number: current_turn,
            timestamp: Utc::now(),
            event_type: BattleEventType::TurnEnd,
            message: format!("Turn {} completed", current_turn),
            raw_data: None,
        });

        Ok(api_events)
    }

    fn is_battle_finished(&self, battle_state: &BattleState) -> bool {
        use pokemon_adventure::battle::state::GameState;
        
        // Check if battle is in a finished state
        matches!(
            battle_state.game_state, 
            GameState::Player1Win | GameState::Player2Win | GameState::Draw
        )
    }

    fn determine_winner(&self, battle_state: &BattleState, _player_username: &Username) -> BattleStatus {
        use pokemon_adventure::battle::state::GameState;
        
        match battle_state.game_state {
            GameState::Player1Win => BattleStatus::CompletedPlayer1Win,
            GameState::Player2Win => BattleStatus::CompletedPlayer2Win,
            GameState::Draw => BattleStatus::CompletedPlayer1Win, // Treat draw as player 1 win for now
            _ => BattleStatus::InProgress,
        }
    }

    fn get_battle_result_message(&self, status: &BattleStatus) -> String {
        match status {
            BattleStatus::CompletedPlayer1Win => "Player 1 wins!".to_string(),
            BattleStatus::CompletedPlayer2Win => "Player 2 wins!".to_string(),
            BattleStatus::Forfeited => "Battle was forfeited.".to_string(),
            BattleStatus::Abandoned => "Battle was abandoned.".to_string(),
            BattleStatus::InProgress => "Battle is still in progress.".to_string(),
        }
    }
}