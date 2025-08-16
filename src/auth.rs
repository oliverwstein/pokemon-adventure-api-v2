use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Utc;

use crate::database::UserDatabase;
use crate::types::{User, Username, AuthCredentials};
use crate::errors::ApiError;

pub struct AuthService<D: UserDatabase> {
    db: D,
}

impl<D: UserDatabase> AuthService<D> {
    pub fn new(db: D) -> Self {
        Self { db }
    }

    /// Hash a password for storage
    pub fn hash_password(password: &str) -> Result<String, ApiError> {
        hash(password, DEFAULT_COST)
            .map_err(|e| ApiError::internal_error(format!("Failed to hash password: {}", e)))
    }

    /// Verify a password against a hash
    pub fn verify_password(password: &str, hash: &str) -> Result<bool, ApiError> {
        verify(password, hash)
            .map_err(|e| ApiError::internal_error(format!("Failed to verify password: {}", e)))
    }

    /// Register a new user
    pub async fn register_user(&self, username: String, password: String) -> Result<User, ApiError> {
        // Validate username
        if username.trim().is_empty() {
            return Err(ApiError::invalid_request("Username cannot be empty"));
        }
        
        if username.len() > 50 {
            return Err(ApiError::invalid_request("Username too long (max 50 characters)"));
        }
        
        // Check for valid characters (alphanumeric + underscore)
        if !username.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(ApiError::invalid_request("Username can only contain letters, numbers, and underscores"));
        }

        // Validate password
        if password.len() < 6 {
            return Err(ApiError::invalid_request("Password must be at least 6 characters"));
        }

        let username = Username(username.to_lowercase());

        // Check if user already exists
        if self.db.user_exists(&username).await? {
            return Err(ApiError::user_exists(&username.0));
        }

        // Hash password
        let password_hash = Self::hash_password(&password)?;

        // Create user
        let user = User {
            username: username.clone(),
            password_hash,
            active_battle_id: None,
            created_at: Utc::now(),
            last_active: Utc::now(),
        };

        // Save to database
        self.db.create_user(&user).await?;

        Ok(user)
    }

    /// Authenticate user credentials
    pub async fn authenticate(&self, credentials: &AuthCredentials) -> Result<User, ApiError> {
        let username = Username(credentials.username.to_lowercase());
        
        // Get user from database
        let user = self.db.get_user(&username).await?
            .ok_or_else(|| ApiError::auth_failed("Invalid username or password"))?;

        // Verify password
        if !Self::verify_password(&credentials.password, &user.password_hash)? {
            return Err(ApiError::auth_failed("Invalid username or password"));
        }

        // Update last_active timestamp
        let mut updated_user = user.clone();
        updated_user.last_active = Utc::now();
        self.db.update_user(&updated_user).await?;

        Ok(updated_user)
    }

    /// Get user by username (for admin/public endpoints)
    pub async fn get_user(&self, username: &Username) -> Result<Option<User>, ApiError> {
        self.db.get_user(username).await
    }

    /// Update user's active battle
    pub async fn set_active_battle(&self, username: &Username, battle_id: Option<crate::types::BattleId>) -> Result<(), ApiError> {
        let mut user = self.db.get_user(username).await?
            .ok_or_else(|| ApiError::user_not_found(&username.0))?;
        
        user.active_battle_id = battle_id;
        user.last_active = Utc::now();
        
        self.db.update_user(&user).await
    }
}