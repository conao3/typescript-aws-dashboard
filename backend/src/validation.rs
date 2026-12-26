use async_graphql::Result;

use crate::errors::{BAD_USER_INPUT, coded};

const MAX_TEXT_CHARS: usize = 255;
pub const MAX_PASSWORD_BYTES: usize = 71;

fn check(valid: bool, message: String) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(coded(message, BAD_USER_INPUT))
    }
}

pub fn no_null(field: &str, value: &str) -> Result<()> {
    check(
        !value.contains('\0'),
        format!("{field} must not contain null characters"),
    )
}

pub fn text(field: &str, value: &str) -> Result<()> {
    check(!value.trim().is_empty(), format!("{field} is required"))?;
    check(
        value.chars().count() <= MAX_TEXT_CHARS,
        format!("{field} must be at most {MAX_TEXT_CHARS} characters"),
    )?;
    no_null(field, value)
}

pub fn token(field: &str, value: &str) -> Result<()> {
    text(field, value)?;
    check(
        !value.contains(char::is_whitespace),
        format!("{field} must not contain whitespace"),
    )
}

pub fn email(field: &str, value: &str) -> Result<()> {
    token(field, value)?;
    check(
        value
            .rsplit_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty()),
        format!("{field} must be an email address"),
    )
}

pub fn password(field: &str, value: &str) -> Result<()> {
    check(!value.is_empty(), format!("{field} is required"))?;
    check(
        value.len() <= MAX_PASSWORD_BYTES,
        format!("{field} must be at most {MAX_PASSWORD_BYTES} bytes"),
    )?;
    no_null(field, value)
}

pub fn region(value: &str) -> Result<()> {
    text("region", value)?;
    check(
        value.len() <= 63
            && !value.starts_with('-')
            && !value.ends_with('-')
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
        "region must be an AWS region name".to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_typical_values() {
        assert!(text("name", "Production Account").is_ok());
        assert!(token("slug", "my-org").is_ok());
        assert!(email("email", "reader@example.test").is_ok());
        assert!(password("password", &"a".repeat(71)).is_ok());
        assert!(region("ap-northeast-1").is_ok());
    }

    #[test]
    fn rejects_blank_oversized_and_malformed_values() {
        for value in ["", "  ", "a\0b", &"a".repeat(256)] {
            assert!(text("name", value).is_err());
        }
        assert!(token("slug", "my org").is_err());
        for value in ["reader", "@example.test", "reader@", " reader@example.test"] {
            assert!(email("email", value).is_err());
        }
        for value in ["", "a\0b", &"a".repeat(72)] {
            assert!(password("password", value).is_err());
        }
        for value in ["", "us-east-1.example.test/", "US-EAST-1", "-us", "us-"] {
            assert!(region(value).is_err());
        }
    }
}
