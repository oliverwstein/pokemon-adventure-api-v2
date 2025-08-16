use pokemon_adventure::{
    battle::state::BattleState,
    moves::Move,
    player::PlayerAction,
    species::Species,
};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

/// Human-readable battle identifier (e.g., "ash-vs-brock-1678886400")
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct BattleId(pub String);

impl BattleId {
    /// Create a new battle ID from participants and timestamp
    pub fn new(player1: &str, player2: &str) -> Self {
        let timestamp = chrono::Utc::now().timestamp();
        Self(format!("{}-vs-{}-{}", 
            Self::sanitize_username(player1),
            Self::sanitize_username(player2),
            timestamp
        ))
    }
    
    /// Sanitize username for use in battle ID
    fn sanitize_username(username: &str) -> String {
        username
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
            .to_lowercase()
    }
}

impl std::fmt::Display for BattleId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// User identifier (username)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Username(pub String);

impl std::fmt::Display for Username {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Authentication credentials
#[derive(Debug, Serialize, Deserialize)]
pub struct AuthCredentials {
    pub username: String,
    pub password: String,
}

/// User record in database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub username: Username,
    pub password_hash: String,
    pub active_battle_id: Option<BattleId>,
    pub created_at: DateTime<Utc>,
    pub last_active: DateTime<Utc>,
}

/// Battle status enumeration
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BattleStatus {
    InProgress,
    CompletedPlayer1Win,
    CompletedPlayer2Win,
    Forfeited,
    Abandoned,
}

/// Battle event for logging
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleEvent {
    pub turn_number: u32,
    pub timestamp: DateTime<Utc>,
    pub event_type: BattleEventType,
    pub message: String,
    pub raw_data: Option<serde_json::Value>, // For future parsing/analysis
}

/// Types of battle events
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BattleEventType {
    BattleStart,
    PlayerAction,
    MoveUsed,
    PokemonSwitched,
    StatusChange,
    Damage,
    PokemonFainted,
    TurnEnd,
    BattleEnd,
}

/// Complete battle record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battle {
    pub battle_id: BattleId,
    pub player1_username: Username,
    pub player2_username: Username,
    pub status: BattleStatus,
    pub battle_state: BattleState,
    pub events: Vec<BattleEvent>,
    pub created_at: DateTime<Utc>,
    pub last_updated: DateTime<Utc>,
}

/// Prefab team information
#[derive(Debug, Serialize, Deserialize)]
pub struct PrefabTeam {
    pub id: String,
    pub name: String,
    pub description: String,
    pub pokemon_count: usize,
    pub average_level: u8,
}

/// NPC opponent information  
#[derive(Debug, Serialize, Deserialize)]
pub struct NpcOpponent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub difficulty: String,
}

/// API Request/Response Types

/// User registration request
#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
}

/// Standard API response for mutations
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiResponse {
    pub success: bool,
    pub message: String,
    pub data: Option<serde_json::Value>,
}

/// Start NPC battle request
#[derive(Debug, Serialize, Deserialize)]
pub struct StartNpcBattleRequest {
    pub auth: AuthCredentials,
    pub team_id: String,
    pub opponent_id: String,
}

/// Battle action request
#[derive(Debug, Serialize, Deserialize)]
pub struct BattleActionRequest {
    pub auth: AuthCredentials,
    pub action: PlayerAction,
}

/// Public battle state response
#[derive(Debug, Serialize, Deserialize)]
pub struct PublicBattleState {
    pub battle_id: BattleId,
    pub player1_username: Username,
    pub player2_username: Username,
    pub status: BattleStatus,
    pub current_turn: u32,
    pub events: Vec<BattleEvent>,
    pub battle_state: Option<BattleState>, // None if battle is over
}

/// Available teams response
#[derive(Debug, Serialize, Deserialize)]
pub struct AvailableTeamsResponse {
    pub teams: Vec<PrefabTeam>,
}

/// Available NPC opponents response
#[derive(Debug, Serialize, Deserialize)]
pub struct NpcOpponentsResponse {
    pub opponents: Vec<NpcOpponent>,
}