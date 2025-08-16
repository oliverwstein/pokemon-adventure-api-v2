use std::sync::Arc;
use chrono::Utc;

use pokemon_adventure::prefab_teams::create_battle_player_from_prefab;
use pokemon_adventure::battle::state::BattleState;

use crate::database::{MockUserDatabase, MockBattleDatabase};
use crate::handlers::BattleService;
use crate::types::{
    User, Battle, BattleId, Username, BattleStatus, BattleEvent, BattleEventType, AuthCredentials,
    RegisterRequest, StartNpcBattleRequest, BattleActionRequest
};
use pokemon_adventure::player::PlayerAction;

/// Test utility for creating a BattleService with mock databases
pub fn create_test_battle_service() -> BattleService<MockUserDatabase, MockBattleDatabase> {
    let user_db = Arc::new(MockUserDatabase::new());
    let battle_db = Arc::new(MockBattleDatabase::new());
    BattleService::new(user_db, battle_db)
}

/// Test utility for creating a test user
pub fn create_test_user(username: &str, password_hash: &str) -> User {
    User {
        username: Username(username.to_string()),
        password_hash: password_hash.to_string(),
        active_battle_id: None,
        created_at: Utc::now(),
        last_active: Utc::now(),
    }
}

/// Test utility for creating test auth credentials
pub fn create_test_auth(username: &str, password: &str) -> AuthCredentials {
    AuthCredentials {
        username: username.to_string(),
        password: password.to_string(),
    }
}

/// Test utility for creating a register request
pub fn create_register_request(username: &str, password: &str) -> RegisterRequest {
    RegisterRequest {
        username: username.to_string(),
        password: password.to_string(),
    }
}

/// Test utility for creating a start NPC battle request
pub fn create_start_npc_battle_request(
    username: &str, 
    password: &str, 
    team_id: &str, 
    opponent_id: &str
) -> StartNpcBattleRequest {
    StartNpcBattleRequest {
        auth: create_test_auth(username, password),
        team_id: team_id.to_string(),
        opponent_id: opponent_id.to_string(),
    }
}

/// Test utility for creating a battle action request
pub fn create_battle_action_request(
    username: &str, 
    password: &str, 
    action: PlayerAction
) -> BattleActionRequest {
    BattleActionRequest {
        auth: create_test_auth(username, password),
        action,
    }
}

/// Test utility for creating a minimal test battle
pub fn create_test_battle(battle_id: &str, player1: &str, player2: &str) -> Battle {
    // Create test battle players using prefab teams
    let player1_team = create_battle_player_from_prefab(
        "venusaur_team",
        "p1".to_string(),
        player1.to_string(),
    ).unwrap();
    
    let player2_team = create_battle_player_from_prefab(
        "blastoise_team", 
        "p2".to_string(),
        player2.to_string(),
    ).unwrap();
    
    let battle_state = BattleState::new(battle_id.to_string(), player1_team, player2_team);
    
    Battle {
        battle_id: BattleId(battle_id.to_string()),
        player1_username: Username(player1.to_string()),
        player2_username: Username(player2.to_string()),
        status: BattleStatus::InProgress,
        battle_state,
        events: vec![
            BattleEvent {
                turn_number: 0,
                timestamp: Utc::now(),
                event_type: BattleEventType::BattleStart,
                message: format!("{} vs {} battle started!", player1, player2),
                raw_data: None,
            }
        ],
        created_at: Utc::now(),
        last_updated: Utc::now(),
    }
}

/// Test utility for setting up a user with an active battle
pub async fn setup_user_with_battle(
    service: &BattleService<MockUserDatabase, MockBattleDatabase>,
    username: &str,
    password: &str,
    team_id: &str,
    opponent_id: &str,
) -> Result<BattleId, crate::errors::ApiError> {
    // Register user
    let register_req = create_register_request(username, password);
    service.register_user(register_req).await?;
    
    // Start battle
    let battle_req = create_start_npc_battle_request(username, password, team_id, opponent_id);
    let response = service.start_npc_battle(battle_req).await?;
    
    // Extract battle ID from response
    if let Some(data) = response.data {
        if let Some(battle_id_value) = data.get("battle_id") {
            if let Some(battle_id_str) = battle_id_value.as_str() {
                return Ok(BattleId(battle_id_str.to_string()));
            }
        }
    }
    
    // Fallback: generate battle ID manually (should match the service logic)
    let npc_name = match opponent_id {
        "gym_leader_easy" => "brock",
        "gym_leader_medium" => "misty", 
        "gym_leader_hard" => "lt_surge",
        _ => "unknown",
    };
    Ok(BattleId::new(username, npc_name))
}

/// Test utility for common team IDs
pub mod teams {
    pub const VENUSAUR: &str = "venusaur_team";
    pub const BLASTOISE: &str = "blastoise_team";
    pub const CHARIZARD: &str = "charizard_team";
}

/// Test utility for common opponent IDs
pub mod opponents {
    pub const EASY: &str = "gym_leader_easy";
    pub const MEDIUM: &str = "gym_leader_medium";
    pub const HARD: &str = "gym_leader_hard";
}

/// Test utility for common move actions
pub mod actions {
    use pokemon_adventure::player::PlayerAction;
    
    pub fn use_move(move_index: usize) -> PlayerAction {
        PlayerAction::UseMove { move_index }
    }
    
    pub fn switch_pokemon(pokemon_index: usize) -> PlayerAction {
        PlayerAction::SwitchPokemon { 
            team_index: pokemon_index 
        }
    }
    
    pub fn forfeit() -> PlayerAction {
        PlayerAction::Forfeit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_create_test_battle_service() {
        let _service = create_test_battle_service();
        // Should not panic
    }
    
    #[test]
    fn test_create_test_user() {
        let user = create_test_user("testuser", "hash123");
        assert_eq!(user.username.0, "testuser");
        assert_eq!(user.password_hash, "hash123");
        assert!(user.active_battle_id.is_none());
    }
    
    #[test]
    fn test_create_test_auth() {
        let auth = create_test_auth("user", "pass");
        assert_eq!(auth.username, "user");
        assert_eq!(auth.password, "pass");
    }
    
    #[test]
    fn test_create_test_battle() {
        let battle = create_test_battle("test-battle", "player1", "player2");
        assert_eq!(battle.battle_id.0, "test-battle");
        assert_eq!(battle.player1_username.0, "player1");
        assert_eq!(battle.player2_username.0, "player2");
        assert_eq!(battle.status, BattleStatus::InProgress);
        assert_eq!(battle.events.len(), 1);
    }
    
    #[tokio::test]
    async fn test_setup_user_with_battle() {
        let service = create_test_battle_service();
        
        let result = setup_user_with_battle(
            &service,
            "testuser",
            "password123",
            teams::VENUSAUR,
            opponents::EASY,
        ).await;
        
        assert!(result.is_ok());
        let battle_id = result.unwrap();
        assert!(battle_id.0.contains("testuser"));
        assert!(battle_id.0.contains("brock"));
    }
}