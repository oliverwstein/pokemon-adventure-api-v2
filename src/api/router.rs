use lambda_runtime::Error;
use serde_json::{json, Value};
use tracing::{info, error};
use std::sync::Arc;

use crate::handlers::BattleService;
use crate::database::{DynamoDbClient, UserDatabase, BattleDatabase};
use crate::types::{
    RegisterRequest, StartNpcBattleRequest, BattleActionRequest, 
    BattleId, Username
};
use crate::errors::ApiError;

#[derive(Clone)]
pub struct Router {
    battle_service: Arc<BattleService<DynamoDbClient, DynamoDbClient>>,
}

impl Router {
    pub async fn new() -> Result<Self, Error> {
        // Get table names from environment
        let users_table = std::env::var("USERS_TABLE_NAME")
            .unwrap_or_else(|_| "pokemon-users-v2".to_string());
        let battles_table = std::env::var("BATTLES_TABLE_NAME")
            .unwrap_or_else(|_| "pokemon-battles-v2".to_string());
        
        // Create database client
        let db_client = Arc::new(
            DynamoDbClient::new(users_table, battles_table).await
                .map_err(|e| format!("Failed to initialize database: {}", e))?
        );

        // Create battle service
        let battle_service = Arc::new(BattleService::new(
            Arc::clone(&db_client),
            Arc::clone(&db_client),
        ));

        Ok(Router { battle_service })
    }

    pub async fn call(&self, event: lambda_runtime::LambdaEvent<Value>) -> Result<Value, Error> {
        let (payload, _context) = event.into_parts();
        
        // Extract HTTP method and path from the Lambda event (API Gateway v2 format)
        let method = payload.get("requestContext")
            .and_then(|ctx| ctx.get("http"))
            .and_then(|http| http.get("method"))
            .and_then(|v| v.as_str())
            .unwrap_or("GET");
            
        // Extract path from rawPath and remove /prod prefix if present
        let raw_path = payload.get("rawPath")
            .and_then(|v| v.as_str())
            .unwrap_or("/");
            
        let path = raw_path.strip_prefix("/prod").unwrap_or(raw_path);

        info!("Processing {} {}", method, path);

        // Route the request
        let response = match (method, path) {
            // Public endpoints (no auth required)
            ("GET", "/available_teams") => self.handle_get_available_teams().await,
            ("GET", "/npc_opponents") => self.handle_get_npc_opponents().await,
            ("GET", path) if path.starts_with("/battles/") => {
                let battle_id = path.strip_prefix("/battles/").unwrap_or("");
                self.handle_get_battle(battle_id).await
            },
            ("GET", path) if path.starts_with("/users/") && path.ends_with("/current_battle") => {
                let username = path.strip_prefix("/users/")
                    .and_then(|s| s.strip_suffix("/current_battle"))
                    .unwrap_or("");
                self.handle_get_user_current_battle(username).await
            },
            
            // Authenticated endpoints
            ("POST", "/register") => self.handle_register(payload).await,
            ("POST", "/battles/npc") => self.handle_start_npc_battle(payload).await,
            ("POST", "/battle/action") => self.handle_battle_action(payload).await,
            
            // Health check
            ("GET", "/health") => Ok(self.success_response(json!({
                "status": "healthy",
                "service": "Pokemon Adventure API v2"
            }))),
            
            // Not found
            _ => Ok(self.error_response(ApiError::invalid_request(
                format!("Endpoint not found: {} {}", method, path)
            ))),
        };

        match response {
            Ok(resp) => Ok(resp),
            Err(e) => {
                error!("Request failed: {}", e);
                Ok(self.error_response(e))
            }
        }
    }

    // Public endpoint handlers

    async fn handle_get_available_teams(&self) -> Result<Value, ApiError> {
        let teams = self.battle_service.get_available_teams().await?;
        Ok(self.success_response(serde_json::to_value(teams)?))
    }

    async fn handle_get_npc_opponents(&self) -> Result<Value, ApiError> {
        let opponents = self.battle_service.get_npc_opponents().await?;
        Ok(self.success_response(serde_json::to_value(opponents)?))
    }

    async fn handle_get_battle(&self, battle_id_str: &str) -> Result<Value, ApiError> {
        if battle_id_str.is_empty() {
            return Err(ApiError::invalid_request("Battle ID is required"));
        }
        
        let battle_id = BattleId(battle_id_str.to_string());
        let battle_state = self.battle_service.get_battle_state(&battle_id).await?;
        Ok(self.success_response(serde_json::to_value(battle_state)?))
    }

    async fn handle_get_user_current_battle(&self, username_str: &str) -> Result<Value, ApiError> {
        if username_str.is_empty() {
            return Err(ApiError::invalid_request("Username is required"));
        }
        
        let username = Username(username_str.to_string());
        let battle = self.battle_service.get_user_current_battle(&username).await?;
        
        match battle {
            Some(battle_state) => Ok(self.success_response(serde_json::to_value(battle_state)?)),
            None => Ok(self.success_response(json!({
                "message": "User is not in an active battle"
            }))),
        }
    }

    // Authenticated endpoint handlers

    async fn handle_register(&self, payload: Value) -> Result<Value, ApiError> {
        let request: RegisterRequest = self.parse_request_body(payload)?;
        let response = self.battle_service.register_user(request).await?;
        Ok(self.success_response(serde_json::to_value(response)?))
    }

    async fn handle_start_npc_battle(&self, payload: Value) -> Result<Value, ApiError> {
        let request: StartNpcBattleRequest = self.parse_request_body(payload)?;
        let response = self.battle_service.start_npc_battle(request).await?;
        Ok(self.success_response(serde_json::to_value(response)?))
    }

    async fn handle_battle_action(&self, payload: Value) -> Result<Value, ApiError> {
        let request: BattleActionRequest = self.parse_request_body(payload)?;
        let response = self.battle_service.submit_battle_action(request).await?;
        Ok(self.success_response(serde_json::to_value(response)?))
    }

    // Helper methods

    fn parse_request_body<T: serde::de::DeserializeOwned>(&self, payload: Value) -> Result<T, ApiError> {
        let body = payload.get("body")
            .and_then(|b| b.as_str())
            .ok_or_else(|| ApiError::invalid_request("Missing request body"))?;
            
        serde_json::from_str(body)
            .map_err(|e| ApiError::invalid_request(format!("Invalid JSON: {}", e)))
    }

    fn success_response(&self, data: Value) -> Value {
        json!({
            "statusCode": 200,
            "headers": {
                "Content-Type": "application/json",
                "Access-Control-Allow-Origin": "*",
                "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
                "Access-Control-Allow-Headers": "Content-Type"
            },
            "body": data.to_string()
        })
    }

    fn error_response(&self, error: ApiError) -> Value {
        json!({
            "statusCode": error.status_code(),
            "headers": {
                "Content-Type": "application/json",
                "Access-Control-Allow-Origin": "*",
                "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
                "Access-Control-Allow-Headers": "Content-Type"
            },
            "body": error.to_json_response().to_string()
        })
    }
}