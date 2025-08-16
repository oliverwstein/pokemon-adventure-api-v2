pub mod dynamodb;
pub mod traits;
pub mod mock;

pub use traits::{UserDatabase, BattleDatabase};
pub use dynamodb::DynamoDbClient;
pub use mock::{MockUserDatabase, MockBattleDatabase};