use crate::authorization::errors::AuthorizationError;
use crate::connection::constants::DEMO_CONNECTION_NOT_CHANGEABLE_MESSAGE;
use crate::grant::constants::{GRANT_NOT_FOUND_MESSAGE, RESOURCE_NOT_FOUND_MESSAGE};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GrantError {
    #[error("Database error: {0}")]
    Database(#[from] sea_orm::DbErr),
    #[error("{0}")]
    Unauthorized(#[from] AuthorizationError),
    #[error("{0}")]
    InvalidRequest(String),
    #[error("{RESOURCE_NOT_FOUND_MESSAGE}")]
    ResourceNotFound,
    #[error("{GRANT_NOT_FOUND_MESSAGE}")]
    GrantNotFound,
    #[error("{DEMO_CONNECTION_NOT_CHANGEABLE_MESSAGE}")]
    DemoConnectionNotChangeable,
    #[error("{0}")]
    Internal(String),
}
