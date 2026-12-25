use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub exp: i64,
}

pub struct JwtConfig {
    secret: String,
}

impl JwtConfig {
    pub fn from_env() -> Result<Self, String> {
        match std::env::var("JWT_SECRET") {
            Ok(secret) => Self::from_secret(secret),
            Err(std::env::VarError::NotPresent) => {
                log::warn!("JWT_SECRET is not set; using the insecure development secret");
                Self::from_secret("development-secret-change-in-production".to_string())
            }
            Err(error) => Err(format!("JWT_SECRET is invalid: {error}")),
        }
    }

    pub fn from_secret(secret: String) -> Result<Self, String> {
        if secret.trim().is_empty() {
            return Err("JWT_SECRET must not be empty".to_string());
        }
        Ok(Self { secret })
    }

    pub fn generate_token(
        &self,
        user_id: Uuid,
        tenant_id: Uuid,
        email: String,
    ) -> Result<String, jsonwebtoken::errors::Error> {
        let expiration = Utc::now()
            .checked_add_signed(Duration::hours(24))
            .expect("valid timestamp")
            .timestamp();

        let claims = Claims {
            sub: user_id,
            tenant_id,
            email,
            exp: expiration,
        };

        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.secret.as_bytes())?,
        )
    }

    pub fn verify_token(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let token_data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes())?,
            &Validation::default(),
        )?;

        Ok(token_data.claims)
    }
}

const UNKNOWN_ACCOUNT_HASH: &str = "$2b$12$LQv3c1yqBWVHxkd0LHAkCOmmCGG0vUDwFasF.zf5ZRzjyV3nepc/O";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LoginAccount {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub is_active: bool,
}

pub async fn hash_password(password: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || bcrypt::non_truncating_hash(password, bcrypt::DEFAULT_COST))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

pub async fn find_login_account(
    password: String,
    accounts: Vec<LoginAccount>,
) -> Result<Option<LoginAccount>, String> {
    tokio::task::spawn_blocking(move || {
        if accounts.is_empty() {
            let _ = bcrypt::verify(&password, UNKNOWN_ACCOUNT_HASH);
        }
        accounts.into_iter().find(|account| {
            bcrypt::verify(&password, &account.password_hash).unwrap_or_else(|error| {
                log::error!("invalid password hash for user {}: {error}", account.id);
                false
            })
        })
    })
    .await
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: u128, password_hash: String) -> LoginAccount {
        LoginAccount {
            id: Uuid::from_u128(id),
            tenant_id: Uuid::from_u128(id + 100),
            email: "reader@example.test".into(),
            password_hash,
            is_active: true,
        }
    }

    #[test]
    fn rejects_empty_secrets() {
        assert!(JwtConfig::from_secret(String::new()).is_err());
        assert!(JwtConfig::from_secret("  ".into()).is_err());
    }

    #[tokio::test]
    async fn login_matches_the_password_across_tenants_sharing_an_email() {
        let accounts = vec![
            account(1, "corrupt".into()),
            account(2, bcrypt::hash("first", 4).unwrap()),
            account(3, bcrypt::hash("second", 4).unwrap()),
        ];
        let find = |password: &str| find_login_account(password.into(), accounts.clone());
        assert_eq!(
            find("second").await.unwrap().unwrap().id,
            Uuid::from_u128(3)
        );
        assert!(find("other").await.unwrap().is_none());
        assert!(
            find_login_account("password".into(), vec![])
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn hashes_the_longest_valid_password() {
        let password = "a".repeat(crate::validation::MAX_PASSWORD_BYTES);
        let hash = hash_password(password.clone()).await.unwrap();
        assert!(bcrypt::verify(password, &hash).unwrap());
    }

    #[test]
    fn unknown_account_hash_costs_as_much_as_a_real_one() {
        let parts: bcrypt::HashParts = UNKNOWN_ACCOUNT_HASH.parse().unwrap();
        assert_eq!(parts.get_cost(), bcrypt::DEFAULT_COST);
    }

    #[test]
    fn seed_users_accept_the_documented_password() {
        let hashes: Vec<_> = include_str!("../seed.sql")
            .split('\'')
            .filter(|value| value.starts_with("$2b$"))
            .collect();
        assert_eq!(hashes.len(), 2);
        for hash in hashes {
            assert!(bcrypt::verify("password", hash).unwrap());
        }
    }
}
