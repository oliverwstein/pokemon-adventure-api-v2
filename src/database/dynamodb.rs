use aws_sdk_dynamodb::{Client, Error as DynamoError};
use aws_sdk_dynamodb::types::AttributeValue;
use async_trait::async_trait;
use std::collections::HashMap;
use chrono::{DateTime, Utc};

use crate::database::traits::{UserDatabase, BattleDatabase};
use crate::types::{User, Battle, BattleId, Username};
use crate::errors::ApiError;

pub struct DynamoDbClient {
    client: Client,
    users_table: String,
    battles_table: String,
}

impl DynamoDbClient {
    pub async fn new(users_table: String, battles_table: String) -> Result<Self, ApiError> {
        let config = aws_config::load_from_env().await;
        let client = Client::new(&config);
        
        Ok(DynamoDbClient {
            client,
            users_table,
            battles_table,
        })
    }

    /// Convert User to DynamoDB item
    fn user_to_item(&self, user: &User) -> Result<HashMap<String, AttributeValue>, ApiError> {
        let mut item = HashMap::new();
        
        item.insert("username".to_string(), AttributeValue::S(user.username.0.clone()));
        item.insert("password_hash".to_string(), AttributeValue::S(user.password_hash.clone()));
        item.insert("created_at".to_string(), AttributeValue::S(user.created_at.to_rfc3339()));
        item.insert("last_active".to_string(), AttributeValue::S(user.last_active.to_rfc3339()));
        
        if let Some(ref battle_id) = user.active_battle_id {
            item.insert("active_battle_id".to_string(), AttributeValue::S(battle_id.0.clone()));
        }
        
        Ok(item)
    }

    /// Convert DynamoDB item to User
    fn item_to_user(&self, item: HashMap<String, AttributeValue>) -> Result<User, ApiError> {
        let username = item.get("username")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing username"))?
            .clone();
            
        let password_hash = item.get("password_hash")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing password_hash"))?
            .clone();
            
        let created_at = item.get("created_at")
            .and_then(|av| av.as_s().ok())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| ApiError::database_error("Invalid created_at"))?;
            
        let last_active = item.get("last_active")
            .and_then(|av| av.as_s().ok())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| ApiError::database_error("Invalid last_active"))?;
            
        let active_battle_id = item.get("active_battle_id")
            .and_then(|av| av.as_s().ok())
            .map(|s| BattleId(s.clone()));
            
        Ok(User {
            username: Username(username),
            password_hash,
            active_battle_id,
            created_at,
            last_active,
        })
    }

    /// Convert Battle to DynamoDB item
    fn battle_to_item(&self, battle: &Battle) -> Result<HashMap<String, AttributeValue>, ApiError> {
        let mut item = HashMap::new();
        
        item.insert("battle_id".to_string(), AttributeValue::S(battle.battle_id.0.clone()));
        item.insert("player1_username".to_string(), AttributeValue::S(battle.player1_username.0.clone()));
        item.insert("player2_username".to_string(), AttributeValue::S(battle.player2_username.0.clone()));
        item.insert("status".to_string(), AttributeValue::S(serde_json::to_string(&battle.status)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize status: {}", e)))?));
        item.insert("created_at".to_string(), AttributeValue::S(battle.created_at.to_rfc3339()));
        item.insert("last_updated".to_string(), AttributeValue::S(battle.last_updated.to_rfc3339()));
        
        // Serialize battle state and events as JSON
        let battle_state_json = serde_json::to_string(&battle.battle_state)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize battle state: {}", e)))?;
        item.insert("battle_state".to_string(), AttributeValue::S(battle_state_json));
        
        let events_json = serde_json::to_string(&battle.events)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize events: {}", e)))?;
        item.insert("events".to_string(), AttributeValue::S(events_json));
        
        Ok(item)
    }

    /// Convert DynamoDB item to Battle
    fn item_to_battle(&self, item: HashMap<String, AttributeValue>) -> Result<Battle, ApiError> {
        let battle_id = item.get("battle_id")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing battle_id"))?
            .clone();
            
        let player1_username = item.get("player1_username")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing player1_username"))?
            .clone();
            
        let player2_username = item.get("player2_username")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing player2_username"))?
            .clone();
            
        let status_str = item.get("status")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing status"))?;
        let status = serde_json::from_str(status_str)
            .map_err(|e| ApiError::database_error(format!("Failed to deserialize status: {}", e)))?;
            
        let created_at = item.get("created_at")
            .and_then(|av| av.as_s().ok())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| ApiError::database_error("Invalid created_at"))?;
            
        let last_updated = item.get("last_updated")
            .and_then(|av| av.as_s().ok())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| ApiError::database_error("Invalid last_updated"))?;
            
        let battle_state_json = item.get("battle_state")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing battle_state"))?;
        let battle_state = serde_json::from_str(battle_state_json)
            .map_err(|e| ApiError::database_error(format!("Failed to deserialize battle state: {}", e)))?;
            
        let events_json = item.get("events")
            .and_then(|av| av.as_s().ok())
            .ok_or_else(|| ApiError::database_error("Missing events"))?;
        let events = serde_json::from_str(events_json)
            .map_err(|e| ApiError::database_error(format!("Failed to deserialize events: {}", e)))?;
            
        Ok(Battle {
            battle_id: BattleId(battle_id),
            player1_username: Username(player1_username),
            player2_username: Username(player2_username),
            status,
            battle_state,
            events,
            created_at,
            last_updated,
        })
    }
}

#[async_trait]
impl UserDatabase for DynamoDbClient {
    async fn create_user(&self, user: &User) -> Result<(), ApiError> {
        let item = self.user_to_item(user)?;
        
        self.client
            .put_item()
            .table_name(&self.users_table)
            .set_item(Some(item))
            .condition_expression("attribute_not_exists(username)")
            .send()
            .await
            .map_err(|e| {
                if e.to_string().contains("ConditionalCheckFailedException") {
                    ApiError::user_exists(&user.username.0)
                } else {
                    ApiError::database_error(format!("Failed to create user: {}", e))
                }
            })?;
            
        Ok(())
    }

    async fn get_user(&self, username: &Username) -> Result<Option<User>, ApiError> {
        let result = self.client
            .get_item()
            .table_name(&self.users_table)
            .key("username", AttributeValue::S(username.0.clone()))
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to get user: {}", e)))?;

        match result.item {
            Some(item) => Ok(Some(self.item_to_user(item)?)),
            None => Ok(None),
        }
    }

    async fn update_user(&self, user: &User) -> Result<(), ApiError> {
        let mut update_expression = "SET last_active = :last_active".to_string();
        let mut expression_values = HashMap::new();
        expression_values.insert(":last_active".to_string(), 
            AttributeValue::S(user.last_active.to_rfc3339()));
        
        if let Some(ref battle_id) = user.active_battle_id {
            update_expression.push_str(", active_battle_id = :battle_id");
            expression_values.insert(":battle_id".to_string(), 
                AttributeValue::S(battle_id.0.clone()));
        } else {
            update_expression.push_str(" REMOVE active_battle_id");
        }

        self.client
            .update_item()
            .table_name(&self.users_table)
            .key("username", AttributeValue::S(user.username.0.clone()))
            .update_expression(update_expression)
            .set_expression_attribute_values(Some(expression_values))
            .condition_expression("attribute_exists(username)")
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to update user: {}", e)))?;
            
        Ok(())
    }

    async fn user_exists(&self, username: &Username) -> Result<bool, ApiError> {
        let result = self.client
            .get_item()
            .table_name(&self.users_table)
            .key("username", AttributeValue::S(username.0.clone()))
            .projection_expression("username")
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to check user existence: {}", e)))?;

        Ok(result.item.is_some())
    }
}

#[async_trait]
impl BattleDatabase for DynamoDbClient {
    async fn create_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        let item = self.battle_to_item(battle)?;
        
        self.client
            .put_item()
            .table_name(&self.battles_table)
            .set_item(Some(item))
            .condition_expression("attribute_not_exists(battle_id)")
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to create battle: {}", e)))?;
            
        Ok(())
    }

    async fn get_battle(&self, battle_id: &BattleId) -> Result<Option<Battle>, ApiError> {
        let result = self.client
            .get_item()
            .table_name(&self.battles_table)
            .key("battle_id", AttributeValue::S(battle_id.0.clone()))
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to get battle: {}", e)))?;

        match result.item {
            Some(item) => Ok(Some(self.item_to_battle(item)?)),
            None => Ok(None),
        }
    }

    async fn update_battle(&self, battle: &Battle) -> Result<(), ApiError> {
        let battle_state_json = serde_json::to_string(&battle.battle_state)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize battle state: {}", e)))?;
        let events_json = serde_json::to_string(&battle.events)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize events: {}", e)))?;
        let status_json = serde_json::to_string(&battle.status)
            .map_err(|e| ApiError::database_error(format!("Failed to serialize status: {}", e)))?;

        self.client
            .update_item()
            .table_name(&self.battles_table)
            .key("battle_id", AttributeValue::S(battle.battle_id.0.clone()))
            .update_expression("SET battle_state = :state, events = :events, #status = :status, last_updated = :timestamp")
            .expression_attribute_names("#status", "status")
            .expression_attribute_values(":state", AttributeValue::S(battle_state_json))
            .expression_attribute_values(":events", AttributeValue::S(events_json))
            .expression_attribute_values(":status", AttributeValue::S(status_json))
            .expression_attribute_values(":timestamp", AttributeValue::S(battle.last_updated.to_rfc3339()))
            .condition_expression("attribute_exists(battle_id)")
            .send()
            .await
            .map_err(|e| ApiError::database_error(format!("Failed to update battle: {}", e)))?;
            
        Ok(())
    }

    async fn get_user_battles(&self, _username: &Username, _limit: Option<u32>) -> Result<Vec<BattleId>, ApiError> {
        // This would require GSI on player1_username and player2_username
        // For now, return empty - we'll implement this when we add battle history features
        Ok(Vec::new())
    }
}