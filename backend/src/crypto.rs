use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, Generate, KeyInit},
};
use base64::{Engine as _, engine::general_purpose};

#[derive(Clone)]
pub struct CryptoConfig {
    key: Vec<u8>,
}

impl CryptoConfig {
    pub fn from_env() -> Result<Self, String> {
        match std::env::var("ENCRYPTION_KEY") {
            Ok(key) => Self::from_key(&key),
            Err(std::env::VarError::NotPresent) => {
                log::warn!("ENCRYPTION_KEY is not set; using the insecure development key");
                Self::from_key("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
            }
            Err(error) => Err(format!("ENCRYPTION_KEY is invalid: {error}")),
        }
    }

    pub fn from_key(key: &str) -> Result<Self, String> {
        let key = hex::decode(key).unwrap_or_else(|_| key.as_bytes().to_vec());
        if key.len() != 32 {
            return Err("ENCRYPTION_KEY must be 32 bytes (64 hex characters)".to_string());
        }
        Ok(Self { key })
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;

        let nonce = Nonce::generate();

        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|e| e.to_string())?;

        let mut result = nonce.to_vec();
        result.extend_from_slice(&ciphertext);

        Ok(general_purpose::STANDARD.encode(&result))
    }

    pub fn decrypt(&self, encrypted: &str) -> Result<String, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;

        let decoded = general_purpose::STANDARD
            .decode(encrypted)
            .map_err(|e| e.to_string())?;

        if decoded.len() < 12 {
            return Err("invalid encrypted data".to_string());
        }

        let (nonce_bytes, ciphertext) = decoded.split_at(12);
        let nonce = Nonce::try_from(nonce_bytes).map_err(|e| e.to_string())?;

        let plaintext = cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|e| e.to_string())?;

        String::from_utf8(plaintext).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_tampered_or_foreign_data() {
        let config = CryptoConfig::from_key(&"ab".repeat(32)).unwrap();
        let encrypted = config.encrypt("example-value").unwrap();
        assert_eq!(config.decrypt(&encrypted).unwrap(), "example-value");
        assert_ne!(config.encrypt("example-value").unwrap(), encrypted);

        let other = CryptoConfig::from_key(&"cd".repeat(32)).unwrap();
        assert!(other.decrypt(&encrypted).is_err());

        let mut bytes = general_purpose::STANDARD.decode(&encrypted).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(
            config
                .decrypt(&general_purpose::STANDARD.encode(bytes))
                .is_err()
        );
        assert!(config.decrypt("AAAA").is_err());
    }

    #[test]
    fn requires_a_32_byte_key() {
        assert!(CryptoConfig::from_key("").is_err());
        assert!(CryptoConfig::from_key("abcd").is_err());
        assert!(CryptoConfig::from_key("0123456789abcdef0123456789abcdeX").is_ok());
    }
}
