use async_trait::async_trait;
use std::sync::Arc;
use crate::types::{User, Battle, BattleId, Username};
use crate::errors::ApiError;

/// Database operations for user management
#[async_trait]
pub trait UserDatabase: Send + Sync {
    /// Create a new user
    async fn create_user(&self, user: &User) -> Result<(), ApiError>;
    
    /// Get user by username
    async fn get_user(&self, username: &Username) -> Result<Option<User>, ApiError>;
    
    /// Update user (primarily for active_battle_id and last_active)
    async fn update_user(&self, user: &User) -> Result<(), ApiError>;
    
    /// Check if username exists
    async fn user_exists(&self, username: &Username) -> Result<bool, ApiError>;
}

/// Database operations for battle management
#[async_trait]
pub trait BattleDatabase: Send + Sync {
    /// Create a new battle
    async fn create_battle(&self, battle: &Battle) -> Result<(), ApiError>;
    
    /// Get battle by ID
    async fn get_battle(&self, battle_id: &BattleId) -> Result<Option<Battle>, ApiError>;
    
    /// Update battle state and events
    async fn update_battle(&self, battle: &Battle) -> Result<(), ApiError>;
    
    /// Get battles for a user (for future features like battle history)
    async fn get_user_battles(&self, username: &Username, limit: Option<u32>) -> Result<Vec<BattleId>, ApiError>;
}

// Implement traits for Arc<T> to enable shared ownership
#[async_trait]
impl<T: UserDatabase> UserDatabase for Arc<T> {
    async fn create_user(&self, user: &User) -> Result<(), ApiError> {
        self.as_ref().create_user(user).await
    }
    
    async fn get_user(&self, username: &Username) -> Result<Option<User>, ApiError> {
        self.as_ref().get_user(username).await
    }
    
    async fn update_user(&self, user: &User) -> Result<(), ApiError> {
        self.as_ref().update_user(user).await
    }
    
    async fn user_exists(&self, username: &Username) -> Result<bool, ApiError> {
        self.as_ref().user_exists(username).await
    }
}

#[async_trait]
impl<T: BattleDatabase> BattleDatabase for Arc<T> {
    async fn create_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        self.as_ref().create_battle(battle).await
    }
    
    async fn get_battle(&self, battle_id: &BattleId) -> Result<Option<Battle>, ApiError> {
        self.as_ref().get_battle(battle_id).await
    }
    
    async fn update_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        self.as_ref().update_battle(battle).await
    }
    
    async fn get_user_battles(&self, username: &Username, limit: Option<u32>) -> Result<Vec<BattleId>, ApiError> {
        self.as_ref().get_user_battles(username, limit).await
    }
}