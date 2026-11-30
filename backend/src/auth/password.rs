use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier},
};

use crate::error::{AppError, AppResult};

/// Argon2id with the crate's default parameters and a random salt (PHC string).
pub fn hash(password: &str) -> AppResult<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("password hash failed: {e}")))
}

pub fn verify(password: &str, hash: &str) -> bool {
    Argon2::default()
        .verify_password(password.as_bytes(), hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let h = hash("secret123").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("secret123", &h));
    }

    #[test]
    fn wrong_password_is_false() {
        let h = hash("secret123").unwrap();
        assert!(!verify("secret124", &h));
    }

    #[test]
    fn garbage_hash_is_false() {
        assert!(!verify("x", "not-a-hash"));
    }
}
