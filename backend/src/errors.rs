use std::fmt::Display;

use async_graphql::{Context, Error, ErrorExtensions};

use crate::middleware::TenantContext;

pub const UNAUTHENTICATED: &str = "UNAUTHENTICATED";
pub const BAD_USER_INPUT: &str = "BAD_USER_INPUT";
pub const NOT_FOUND: &str = "NOT_FOUND";
pub const CONFLICT: &str = "CONFLICT";
pub const UPSTREAM_ERROR: &str = "UPSTREAM_ERROR";
const INTERNAL_SERVER_ERROR: &str = "INTERNAL_SERVER_ERROR";

pub fn coded(message: impl Into<String>, code: &str) -> Error {
    Error::new(message).extend_with(|_, extensions| extensions.set("code", code))
}

pub fn internal(message: &'static str) -> impl FnOnce(&dyn Display) -> Error {
    move |error| {
        log::error!("{message}: {error}");
        coded(message, INTERNAL_SERVER_ERROR)
    }
}

pub fn conflict_or_internal(
    error: sqlx::Error,
    conflict: &'static str,
    message: &'static str,
) -> Error {
    match error.as_database_error() {
        Some(database_error) if database_error.is_unique_violation() => coded(conflict, CONFLICT),
        _ => internal(message)(&error),
    }
}

pub fn require_tenant<'a>(ctx: &Context<'a>) -> async_graphql::Result<&'a TenantContext> {
    ctx.data::<TenantContext>()
        .map_err(|_| coded("unauthorized", UNAUTHENTICATED))
}
