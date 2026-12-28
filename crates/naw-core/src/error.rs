//! Shared application error type.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Names what is wrong for the operator; never quotes a secret.
    #[error("configuration error: {0}")]
    Config(String),
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("cache error")]
    Valkey(#[from] deadpool_redis::PoolError),
    #[error("cache error")]
    ValkeyCommand(#[from] deadpool_redis::redis::RedisError),
    #[error("internal error")]
    Internal,
}

/// Internal response marker for the monitoring middleware. Never sent over HTTP.
#[derive(Clone, Copy)]
pub struct PoolTimeout;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // Details go to the log, never to the response body.
        let (status, message) = match &self {
            AppError::Config(_) | AppError::Internal => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
            AppError::Database(err) => {
                tracing::error!(error = %err, "database error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
            AppError::Valkey(err) => {
                tracing::error!(error = %err, "cache error");
                (StatusCode::SERVICE_UNAVAILABLE, "cache unavailable")
            }
            AppError::ValkeyCommand(err) => {
                tracing::error!(error = %err, "cache command error");
                (StatusCode::SERVICE_UNAVAILABLE, "cache unavailable")
            }
        };
        let mut response = (
            status,
            Json(json!({ "status": status.as_u16(), "message": message })),
        )
            .into_response();
        if matches!(self, AppError::Database(sqlx::Error::PoolTimedOut)) {
            response.extensions_mut().insert(PoolTimeout);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pool_timeouts_get_the_marker() {
        for (error, expected) in [
            (sqlx::Error::PoolTimedOut, true),
            (sqlx::Error::RowNotFound, false),
        ] {
            let response = AppError::Database(error).into_response();
            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(
                response.extensions().get::<PoolTimeout>().is_some(),
                expected
            );
        }
    }
}
