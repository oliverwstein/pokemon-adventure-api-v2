use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use async_trait::async_trait;
use chrono::Utc;

use crate::database::traits::{UserDatabase, BattleDatabase};
use crate::types::{User, Battle, BattleId, Username};
use crate::errors::ApiError;

/// In-memory mock implementation of UserDatabase for testing
#[derive(Debug, Clone)]
pub struct MockUserDatabase {
    users: Arc<RwLock<HashMap<String, User>>>,
}

impl MockUserDatabase {
    pub fn new() -> Self {
        Self {
            users: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a user directly for testing purposes
    pub fn add_user(&self, user: User) {
        let mut users = self.users.write().unwrap();
        users.insert(user.username.0.clone(), user);
    }

    /// Get all users for testing purposes
    pub fn get_all_users(&self) -> Vec<User> {
        let users = self.users.read().unwrap();
        users.values().cloned().collect()
    }

    /// Clear all users for testing cleanup
    pub fn clear(&self) {
        let mut users = self.users.write().unwrap();
        users.clear();
    }
}

impl Default for MockUserDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl UserDatabase for MockUserDatabase {
    async fn create_user(&self, user: &User) -> Result<(), ApiError> {
        let mut users = self.users.write().unwrap();
        
        if users.contains_key(&user.username.0) {
            return Err(ApiError::user_exists(&user.username.0));
        }
        
        users.insert(user.username.0.clone(), user.clone());
        Ok(())
    }

    async fn get_user(&self, username: &Username) -> Result<Option<User>, ApiError> {
        let users = self.users.read().unwrap();
        Ok(users.get(&username.0).cloned())
    }

    async fn update_user(&self, user: &User) -> Result<(), ApiError> {
        let mut users = self.users.write().unwrap();
        
        if !users.contains_key(&user.username.0) {
            return Err(ApiError::user_not_found(&user.username.0));
        }
        
        // Update with current timestamp
        let mut updated_user = user.clone();
        updated_user.last_active = Utc::now();
        
        users.insert(user.username.0.clone(), updated_user);
        Ok(())
    }

    async fn user_exists(&self, username: &Username) -> Result<bool, ApiError> {
        let users = self.users.read().unwrap();
        Ok(users.contains_key(&username.0))
    }
}

/// In-memory mock implementation of BattleDatabase for testing
#[derive(Debug, Clone)]
pub struct MockBattleDatabase {
    battles: Arc<RwLock<HashMap<String, Battle>>>,
}

impl MockBattleDatabase {
    pub fn new() -> Self {
        Self {
            battles: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a battle directly for testing purposes
    pub fn add_battle(&self, battle: Battle) {
        let mut battles = self.battles.write().unwrap();
        battles.insert(battle.battle_id.0.clone(), battle);
    }

    /// Get all battles for testing purposes
    pub fn get_all_battles(&self) -> Vec<Battle> {
        let battles = self.battles.read().unwrap();
        battles.values().cloned().collect()
    }

    /// Clear all battles for testing cleanup
    pub fn clear(&self) {
        let mut battles = self.battles.write().unwrap();
        battles.clear();
    }
}

impl Default for MockBattleDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BattleDatabase for MockBattleDatabase {
    async fn create_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        let mut battles = self.battles.write().unwrap();
        
        if battles.contains_key(&battle.battle_id.0) {
            return Err(ApiError::invalid_request(format!(
                "Battle with ID '{}' already exists", 
                battle.battle_id.0
            )));
        }
        
        battles.insert(battle.battle_id.0.clone(), battle.clone());
        Ok(())
    }

    async fn get_battle(&self, battle_id: &BattleId) -> Result<Option<Battle>, ApiError> {
        let battles = self.battles.read().unwrap();
        Ok(battles.get(&battle_id.0).cloned())
    }

    async fn update_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        let mut battles = self.battles.write().unwrap();
        
        if !battles.contains_key(&battle.battle_id.0) {
            return Err(ApiError::battle_not_found(&battle.battle_id.0));
        }
        
        // Update with current timestamp
        let mut updated_battle = battle.clone();
        updated_battle.last_updated = Utc::now();
        
        battles.insert(battle.battle_id.0.clone(), updated_battle);
        Ok(())
    }

    async fn get_user_battles(&self, username: &Username, limit: Option<u32>) -> Result<Vec<BattleId>, ApiError> {
        let battles = self.battles.read().unwrap();
        
        let mut user_battles: Vec<BattleId> = battles
            .values()
            .filter(|battle| {
                battle.player1_username == *username || battle.player2_username == *username
            })
            .map(|battle| battle.battle_id.clone())
            .collect();
        
        // Sort by creation time (most recent first) 
        user_battles.sort_by(|a, b| {
            let battle_a = battles.get(&a.0).unwrap();
            let battle_b = battles.get(&b.0).unwrap();
            battle_b.created_at.cmp(&battle_a.created_at)
        });
        
        // Apply limit if specified
        if let Some(limit) = limit {
            user_battles.truncate(limit as usize);
        }
        
        Ok(user_battles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BattleStatus, BattleEvent, BattleEventType};
    use pokemon_adventure::battle::state::BattleState;
    use pokemon_adventure::player::BattlePlayer;
    use chrono::Utc;

    fn create_test_user(username: &str) -> User {
        User {
            username: Username(username.to_string()),
            password_hash: "test_hash".to_string(),
            active_battle_id: None,
            created_at: Utc::now(),
            last_active: Utc::now(),
        }
    }

    fn create_test_battle(battle_id: &str, player1: &str, player2: &str) -> Battle {
        // Create minimal battle state for testing
        let player1_team = BattlePlayer::new(
            "p1".to_string(),
            player1.to_string(),
            vec![]
        );
        let player2_team = BattlePlayer::new(
            "p2".to_string(), 
            player2.to_string(),
            vec![]
        );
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
                    message: "Battle started!".to_string(),
                    raw_data: None,
                }
            ],
            created_at: Utc::now(),
            last_updated: Utc::now(),
        }
    }

    #[tokio::test]
    async fn test_mock_user_database() {
        let db = MockUserDatabase::new();
        let test_user = create_test_user("testuser");
        
        // Test user doesn't exist initially
        assert!(!db.user_exists(&test_user.username).await.unwrap());
        assert!(db.get_user(&test_user.username).await.unwrap().is_none());
        
        // Test creating user
        db.create_user(&test_user).await.unwrap();
        assert!(db.user_exists(&test_user.username).await.unwrap());
        
        // Test getting user
        let retrieved_user = db.get_user(&test_user.username).await.unwrap().unwrap();
        assert_eq!(retrieved_user.username, test_user.username);
        
        // Test duplicate user creation fails
        let result = db.create_user(&test_user).await;
        assert!(result.is_err());
        
        // Test updating user
        let mut updated_user = test_user.clone();
        updated_user.active_battle_id = Some(BattleId("test-battle".to_string()));
        db.update_user(&updated_user).await.unwrap();
        
        let retrieved_user = db.get_user(&test_user.username).await.unwrap().unwrap();
        assert!(retrieved_user.active_battle_id.is_some());
        
        // Test clear functionality
        db.clear();
        assert!(!db.user_exists(&test_user.username).await.unwrap());
    }

    #[tokio::test]
    async fn test_mock_battle_database() {
        let db = MockBattleDatabase::new();
        let test_battle = create_test_battle("test-battle", "player1", "player2");
        
        // Test battle doesn't exist initially
        assert!(db.get_battle(&test_battle.battle_id).await.unwrap().is_none());
        
        // Test creating battle
        db.create_battle(&test_battle).await.unwrap();
        
        // Test getting battle
        let retrieved_battle = db.get_battle(&test_battle.battle_id).await.unwrap().unwrap();
        assert_eq!(retrieved_battle.battle_id, test_battle.battle_id);
        assert_eq!(retrieved_battle.player1_username, test_battle.player1_username);
        
        // Test duplicate battle creation fails
        let result = db.create_battle(&test_battle).await;
        assert!(result.is_err());
        
        // Test updating battle
        let mut updated_battle = test_battle.clone();
        updated_battle.status = BattleStatus::CompletedPlayer1Win;
        db.update_battle(&updated_battle).await.unwrap();
        
        let retrieved_battle = db.get_battle(&test_battle.battle_id).await.unwrap().unwrap();
        assert_eq!(retrieved_battle.status, BattleStatus::CompletedPlayer1Win);
        
        // Test getting user battles
        let player1_battles = db.get_user_battles(&Username("player1".to_string()), None).await.unwrap();
        assert_eq!(player1_battles.len(), 1);
        assert_eq!(player1_battles[0], test_battle.battle_id);
        
        let player2_battles = db.get_user_battles(&Username("player2".to_string()), Some(1)).await.unwrap();
        assert_eq!(player2_battles.len(), 1);
        
        let other_battles = db.get_user_battles(&Username("other".to_string()), None).await.unwrap();
        assert_eq!(other_battles.len(), 0);
        
        // Test clear functionality
        db.clear();
        assert!(db.get_battle(&test_battle.battle_id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_mock_database_concurrency() {
        let user_db = Arc::new(MockUserDatabase::new());
        let battle_db = Arc::new(MockBattleDatabase::new());
        
        // Test concurrent access
        let user_db_clone = Arc::clone(&user_db);
        let battle_db_clone = Arc::clone(&battle_db);
        
        let handle1 = tokio::spawn(async move {
            let user = create_test_user("user1");
            user_db_clone.create_user(&user).await.unwrap();
            
            let battle = create_test_battle("battle1", "user1", "user2");
            battle_db_clone.create_battle(&battle).await.unwrap();
        });
        
        let user_db_clone = Arc::clone(&user_db);
        let battle_db_clone = Arc::clone(&battle_db);
        
        let handle2 = tokio::spawn(async move {
            let user = create_test_user("user2");
            user_db_clone.create_user(&user).await.unwrap();
            
            let battle = create_test_battle("battle2", "user2", "user1");
            battle_db_clone.create_battle(&battle).await.unwrap();
        });
        
        // Wait for both operations to complete
        handle1.await.unwrap();
        handle2.await.unwrap();
        
        // Verify both users and battles were created
        assert_eq!(user_db.get_all_users().len(), 2);
        assert_eq!(battle_db.get_all_battles().len(), 2);
    }
}