use pokemon_adventure_api_v2::{
    types::*,
    handlers::BattleService,
    database::{MockUserDatabase, MockBattleDatabase},
};
use pokemon_adventure::player::PlayerAction;
use std::sync::Arc;
use chrono::Utc;

// Test utility functions
fn create_test_battle_service() -> BattleService<MockUserDatabase, MockBattleDatabase> {
    let user_db = Arc::new(MockUserDatabase::new());
    let battle_db = Arc::new(MockBattleDatabase::new());
    BattleService::new(user_db, battle_db)
}

fn create_test_auth(username: &str, password: &str) -> AuthCredentials {
    AuthCredentials {
        username: username.to_string(),
        password: password.to_string(),
    }
}

fn create_register_request(username: &str, password: &str) -> RegisterRequest {
    RegisterRequest {
        username: username.to_string(),
        password: password.to_string(),
    }
}

fn create_start_npc_battle_request(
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

fn create_battle_action_request(
    username: &str, 
    password: &str, 
    action: PlayerAction
) -> BattleActionRequest {
    BattleActionRequest {
        auth: create_test_auth(username, password),
        action,
    }
}

async fn setup_user_with_battle(
    service: &BattleService<MockUserDatabase, MockBattleDatabase>,
    username: &str,
    password: &str,
    team_id: &str,
    opponent_id: &str,
) -> Result<BattleId, pokemon_adventure_api_v2::ApiError> {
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
    
    // Fallback: generate battle ID manually
    let npc_name = match opponent_id {
        "gym_leader_easy" => "brock",
        "gym_leader_medium" => "misty", 
        "gym_leader_hard" => "lt_surge",
        _ => "unknown",
    };
    Ok(BattleId::new(username, npc_name))
}

mod teams {
    pub const VENUSAUR: &str = "venusaur_team";
    pub const BLASTOISE: &str = "blastoise_team";
    pub const CHARIZARD: &str = "charizard_team";
}

mod opponents {
    pub const EASY: &str = "gym_leader_easy";
    pub const MEDIUM: &str = "gym_leader_medium";
    pub const HARD: &str = "gym_leader_hard";
}

mod actions {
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

/// Test the complete user registration flow
#[tokio::test]
async fn test_user_registration_flow() {
    let service = create_test_battle_service();
    
    // Test successful registration
    let register_req = create_register_request("newuser", "securepassword");
    let result = service.register_user(register_req).await;
    assert!(result.is_ok());
    
    let response = result.unwrap();
    assert!(response.success);
    assert!(response.message.contains("registered successfully"));
    
    // Test duplicate registration fails
    let register_req = create_register_request("newuser", "differentpassword");
    let result = service.register_user(register_req).await;
    assert!(result.is_err());
}

/// Test the complete battle creation and management flow
#[tokio::test]
async fn test_battle_creation_flow() {
    let service = create_test_battle_service();
    
    // Register user
    let register_req = create_register_request("battleuser", "password123");
    service.register_user(register_req).await.unwrap();
    
    // Test available teams endpoint
    let teams_response = service.get_available_teams().await.unwrap();
    assert!(!teams_response.teams.is_empty());
    assert!(teams_response.teams.iter().any(|t| t.id == teams::VENUSAUR));
    
    // Test NPC opponents endpoint
    let opponents_response = service.get_npc_opponents().await.unwrap();
    assert!(!opponents_response.opponents.is_empty());
    assert!(opponents_response.opponents.iter().any(|o| o.id == opponents::EASY));
    
    // Start a battle
    let battle_req = create_start_npc_battle_request(
        "battleuser", 
        "password123", 
        teams::VENUSAUR, 
        opponents::EASY
    );
    let result = service.start_npc_battle(battle_req).await;
    assert!(result.is_ok());
    
    let response = result.unwrap();
    assert!(response.success);
    assert!(response.message.contains("Battle started"));
    
    // Extract battle ID from response
    let data = response.data.unwrap();
    let battle_id_str = data["battle_id"].as_str().unwrap();
    let battle_id = BattleId(battle_id_str.to_string());
    
    // Get public battle state
    let battle_state = service.get_battle_state(&battle_id).await.unwrap();
    assert_eq!(battle_state.status, BattleStatus::InProgress);
    assert_eq!(battle_state.player1_username.0, "battleuser");
    assert!(battle_state.player2_username.0.contains("npc"));
    assert!(battle_state.battle_state.is_some());
    
    // Get user's current battle
    let user_battle = service.get_user_current_battle(&Username("battleuser".to_string())).await.unwrap();
    assert!(user_battle.is_some());
    let user_battle = user_battle.unwrap();
    assert_eq!(user_battle.battle_id, battle_id);
}

/// Test the complete battle action flow
#[tokio::test]
async fn test_battle_action_flow() {
    let service = create_test_battle_service();
    
    // Setup user with an active battle
    let battle_id = setup_user_with_battle(
        &service,
        "actionuser",
        "password123",
        teams::VENUSAUR,
        opponents::EASY,
    ).await.unwrap();
    
    // Submit a battle action (use first move)
    let action_req = create_battle_action_request(
        "actionuser",
        "password123",
        actions::use_move(0)
    );
    let result = service.submit_battle_action(action_req).await;
    assert!(result.is_ok());
    
    let response = result.unwrap();
    assert!(response.success);
    
    // Check that events were generated
    let data = response.data.unwrap();
    let events = data["events"].as_array().unwrap();
    assert!(!events.is_empty());
    
    // Get updated battle state
    let battle_state = service.get_battle_state(&battle_id).await.unwrap();
    assert!(!battle_state.events.is_empty());
    
    // Turn number should have increased
    assert!(battle_state.current_turn > 0);
}

/// Test error handling for invalid actions
#[tokio::test]
async fn test_invalid_action_handling() {
    let service = create_test_battle_service();
    
    // Test action without active battle
    service.register_user(create_register_request("nouser", "password123")).await.unwrap();
    
    let action_req = create_battle_action_request(
        "nouser",
        "password123",
        actions::use_move(0)
    );
    let result = service.submit_battle_action(action_req).await;
    assert!(result.is_err());
    
    // Test starting battle when already in one
    setup_user_with_battle(
        &service,
        "busyuser",
        "password123",
        teams::VENUSAUR,
        opponents::EASY,
    ).await.unwrap();
    
    let battle_req = create_start_npc_battle_request(
        "busyuser",
        "password123",
        teams::BLASTOISE,
        opponents::MEDIUM,
    );
    let result = service.start_npc_battle(battle_req).await;
    assert!(result.is_err());
}

/// Test authentication edge cases
#[tokio::test]
async fn test_authentication_edge_cases() {
    let service = create_test_battle_service();
    
    // Test action with non-existent user
    let action_req = create_battle_action_request(
        "nonexistent",
        "password123",
        actions::use_move(0)
    );
    let result = service.submit_battle_action(action_req).await;
    assert!(result.is_err());
    
    // Test action with wrong password
    service.register_user(create_register_request("realuser", "correctpassword")).await.unwrap();
    
    let action_req = create_battle_action_request(
        "realuser",
        "wrongpassword",
        actions::use_move(0)
    );
    let result = service.submit_battle_action(action_req).await;
    assert!(result.is_err());
}

/// Test battle state consistency across operations
#[tokio::test]
async fn test_battle_state_consistency() {
    let service = create_test_battle_service();
    
    // Setup battle
    let battle_id = setup_user_with_battle(
        &service,
        "consistency_user",
        "password123",
        teams::CHARIZARD,
        opponents::HARD,
    ).await.unwrap();
    
    // Get initial state
    let initial_state = service.get_battle_state(&battle_id).await.unwrap();
    let initial_turn = initial_state.current_turn;
    let initial_event_count = initial_state.events.len();
    
    // Perform action
    let action_req = create_battle_action_request(
        "consistency_user",
        "password123",
        actions::use_move(1) // Use second move
    );
    service.submit_battle_action(action_req).await.unwrap();
    
    // Get updated state
    let updated_state = service.get_battle_state(&battle_id).await.unwrap();
    
    // Verify state progression
    assert!(updated_state.current_turn > initial_turn);
    assert!(updated_state.events.len() > initial_event_count);
    
    // Verify battle is still accessible via user query
    let user_battle = service.get_user_current_battle(&Username("consistency_user".to_string())).await.unwrap();
    assert!(user_battle.is_some());
    let user_battle = user_battle.unwrap();
    assert_eq!(user_battle.battle_id, battle_id);
    assert_eq!(user_battle.current_turn, updated_state.current_turn);
}

/// Test multiple users with concurrent battles
#[tokio::test]
async fn test_concurrent_battles() {
    let service = Arc::new(create_test_battle_service());
    
    // Create multiple users with battles
    let mut handles = vec![];
    
    for i in 0..3 {
        let service_clone: Arc<BattleService<MockUserDatabase, MockBattleDatabase>> = Arc::clone(&service);
        let handle = tokio::spawn(async move {
            let username = format!("user{}", i);
            let password = "password123";
            
            let battle_id = setup_user_with_battle(
                &*service_clone,
                &username,
                password,
                teams::VENUSAUR,
                opponents::EASY,
            ).await.unwrap();
            
            // Perform some actions
            for move_index in 0..2 {
                let action_req = create_battle_action_request(
                    &username,
                    password,
                    actions::use_move(move_index)
                );
                service_clone.submit_battle_action(action_req).await.unwrap();
            }
            
            battle_id
        });
        handles.push(handle);
    }
    
    // Wait for all operations to complete
    let mut battle_ids = vec![];
    for handle in handles {
        let battle_id = handle.await.unwrap();
        battle_ids.push(battle_id);
    }
    
    // Verify all battles are distinct and accessible
    assert_eq!(battle_ids.len(), 3);
    for (i, battle_id) in battle_ids.iter().enumerate() {
        let battle_state = service.get_battle_state(battle_id).await.unwrap();
        assert_eq!(battle_state.player1_username.0, format!("user{}", i));
        assert!(battle_state.current_turn > 0); // Actions were performed
    }
}

/// Test the Pokemon switching mechanic
#[tokio::test]
async fn test_pokemon_switching() {
    let service = create_test_battle_service();
    
    let battle_id = setup_user_with_battle(
        &service,
        "switch_user",
        "password123",
        teams::BLASTOISE,
        opponents::MEDIUM,
    ).await.unwrap();
    
    // Try to switch to second Pokemon (index 1)
    let switch_req = create_battle_action_request(
        "switch_user",
        "password123",
        actions::switch_pokemon(1)
    );
    let result = service.submit_battle_action(switch_req).await;
    assert!(result.is_ok());
    
    let response = result.unwrap();
    assert!(response.success);
    
    // Verify action was processed
    let battle_state = service.get_battle_state(&battle_id).await.unwrap();
    assert!(battle_state.current_turn > 0);
}

/// Test forfeit functionality
#[tokio::test]
async fn test_forfeit_battle() {
    let service = create_test_battle_service();
    
    let battle_id = setup_user_with_battle(
        &service,
        "forfeit_user",
        "password123",
        teams::CHARIZARD,
        opponents::EASY,
    ).await.unwrap();
    
    // Forfeit the battle
    let forfeit_req = create_battle_action_request(
        "forfeit_user",
        "password123",
        actions::forfeit()
    );
    let result = service.submit_battle_action(forfeit_req).await;
    assert!(result.is_ok());
    
    let response = result.unwrap();
    assert!(response.success);
    assert!(response.message.contains("Battle ended"));
    
    // Verify battle is no longer in progress
    let battle_state = service.get_battle_state(&battle_id).await.unwrap();
    assert_ne!(battle_state.status, BattleStatus::InProgress);
    
    // Verify user no longer has an active battle
    let user_battle = service.get_user_current_battle(&Username("forfeit_user".to_string())).await.unwrap();
    assert!(user_battle.is_none());
}

/// Test edge case: getting non-existent battle
#[tokio::test]
async fn test_nonexistent_battle() {
    let service = create_test_battle_service();
    
    let result = service.get_battle_state(&BattleId("nonexistent-battle".to_string())).await;
    assert!(result.is_err());
}

/// Test edge case: getting battle for non-existent user
#[tokio::test]
async fn test_nonexistent_user_battle() {
    let service = create_test_battle_service();
    
    let result = service.get_user_current_battle(&Username("nonexistent".to_string())).await;
    assert!(result.is_err());
}