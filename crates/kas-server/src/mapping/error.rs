//! Application and domain errors → wire [`ApiError`].

use kas_app::AppError;
use kas_domain::DomainError;
use kas_protocol::{ApiError, ErrorCode};

/// Maps an application error onto the wire [`ApiError`].
#[must_use]
pub(crate) fn api_error(err: AppError) -> ApiError {
    match err {
        AppError::Domain(domain) => domain_api_error(domain),
        AppError::NotFound { entity, id } => ApiError {
            code: ErrorCode::NotFound,
            message: format!("{entity} `{id}` not found"),
        },
        AppError::AlreadyExists { entity, id } => ApiError {
            code: ErrorCode::AlreadyExists,
            message: format!("{entity} `{id}` already exists"),
        },
        AppError::Storage(message) => ApiError {
            code: ErrorCode::Internal,
            message,
        },
        AppError::Provider(message) => ApiError {
            code: ErrorCode::ProviderUnavailable,
            message,
        },
        AppError::Runtime(message)
        | AppError::Validation(message)
        | AppError::Cancelled(message) => ApiError {
            code: ErrorCode::BadRequest,
            message,
        },
        AppError::Busy(message) => ApiError {
            code: ErrorCode::InvalidTransition,
            message,
        },
        AppError::Conflict(message) => ApiError {
            code: ErrorCode::AlreadyExists,
            message,
        },
    }
}

fn domain_api_error(err: DomainError) -> ApiError {
    match err {
        DomainError::Invalid { field, reason } => ApiError {
            code: ErrorCode::BadRequest,
            message: format!("invalid {field}: {reason}"),
        },
        DomainError::InvalidTransition {
            machine,
            from,
            command,
        } => ApiError {
            code: ErrorCode::InvalidTransition,
            message: format!("{machine} cannot apply `{command}` in state `{from}`"),
        },
        DomainError::UnknownPermissionOption { option_id } => ApiError {
            code: ErrorCode::BadRequest,
            message: format!("permission option `{option_id}` is not offered"),
        },
        DomainError::PermissionAlreadyResolved => ApiError {
            code: ErrorCode::InvalidTransition,
            message: "permission request is already resolved".into(),
        },
    }
}
