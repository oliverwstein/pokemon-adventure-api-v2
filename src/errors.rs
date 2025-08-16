use thiserror::Error;

#[derive(Error, Debug)]
pub enum ApiError {
    #[error("Authentication failed: {message}")]
    AuthenticationFailed { message: String },

    #[error("User '{username}' not found")]
    UserNotFound { username: String },

    #[error("User '{username}' already exists")]
    UserAlreadyExists { username: String },

    #[error("Battle '{battle_id}' not found")]
    BattleNotFound { battle_id: String },

    #[error("User '{username}' is not in an active battle")]
    NoActiveBattle { username: String },

    #[error("User '{username}' is not authorized for this battle")]
    NotAuthorizedForBattle { username: String },

    #[error("Invalid action: {message}")]
    InvalidAction { message: String },

    #[error("Database error: {message}")]
    DatabaseError { message: String },

    #[error("Battle engine error: {message}")]
    EngineError { message: String },

    #[error("Invalid request: {message}")]
    InvalidRequest { message: String },

    #[error("Internal server error: {message}")]
    InternalError { message: String },
}

impl ApiError {
    /// Convert error to HTTP status code
    pub fn status_code(&self) -> u16 {
        match self {
            ApiError::AuthenticationFailed { .. } => 401,
            ApiError::UserNotFound { .. } => 404,
            ApiError::UserAlreadyExists { .. } => 409,
            ApiError::BattleNotFound { .. } => 404,
            ApiError::NoActiveBattle { .. } => 404,
            ApiError::NotAuthorizedForBattle { .. } => 403,
            ApiError::InvalidAction { .. } => 400,
            ApiError::InvalidRequest { .. } => 400,
            ApiError::DatabaseError { .. } => 500,
            ApiError::EngineError { .. } => 500,
            ApiError::InternalError { .. } => 500,
        }
    }

    /// Convert error to JSON response
    pub fn to_json_response(&self) -> serde_json::Value {
        serde_json::json!({
            "error": true,
            "message": self.to_string(),
            "status_code": self.status_code()
        })
    }

    /// Helper constructors
    pub fn auth_failed(message: impl Into<String>) -> Self {
        ApiError::AuthenticationFailed { message: message.into() }
    }

    pub fn user_not_found(username: impl Into<String>) -> Self {
        ApiError::UserNotFound { username: username.into() }
    }

    pub fn user_exists(username: impl Into<String>) -> Self {
        ApiError::UserAlreadyExists { username: username.into() }
    }

    pub fn battle_not_found(battle_id: impl Into<String>) -> Self {
        ApiError::BattleNotFound { battle_id: battle_id.into() }
    }

    pub fn no_active_battle(username: impl Into<String>) -> Self {
        ApiError::NoActiveBattle { username: username.into() }
    }

    pub fn not_authorized(username: impl Into<String>) -> Self {
        ApiError::NotAuthorizedForBattle { username: username.into() }
    }

    pub fn invalid_action(message: impl Into<String>) -> Self {
        ApiError::InvalidAction { message: message.into() }
    }

    pub fn database_error(message: impl Into<String>) -> Self {
        ApiError::DatabaseError { message: message.into() }
    }

    pub fn engine_error(message: impl Into<String>) -> Self {
        ApiError::EngineError { message: message.into() }
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        ApiError::InvalidRequest { message: message.into() }
    }

    pub fn internal_error(message: impl Into<String>) -> Self {
        ApiError::InternalError { message: message.into() }
    }
}

// Implement From trait for serde_json::Error
impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        ApiError::internal_error(format!("JSON serialization error: {}", error))
    }
}