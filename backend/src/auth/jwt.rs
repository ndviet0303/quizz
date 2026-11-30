use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const TOKEN_TTL_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub iat: i64,
    pub exp: i64,
}

/// Signs an HS256 token valid for 7 days.
pub fn issue(user_id: Uuid, secret: &str) -> String {
    issue_at(user_id, secret, Utc::now().timestamp(), TOKEN_TTL_SECS)
}

/// Same as [`issue`] with an explicit issue time and lifetime (used by tests to mint expired tokens).
pub fn issue_at(user_id: Uuid, secret: &str, iat: i64, ttl_secs: i64) -> String {
    let claims = Claims {
        sub: user_id,
        iat,
        exp: iat + ttl_secs,
    };
    jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()).expect("HMAC key from bytes"),
    )
    .expect("HS256 signing with a byte secret cannot fail")
}

/// Returns the user id when the signature is valid and the token has not expired.
pub fn decode(token: &str, secret: &str) -> Option<Uuid> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 0;
    let key = DecodingKey::from_secret(secret.as_bytes()).ok()?;
    jsonwebtoken::decode::<Claims>(token, &key, &validation)
        .ok()
        .map(|d| d.claims.sub)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "unit-test-secret-unit-test-secret-00";

    #[test]
    fn round_trip() {
        let id = Uuid::new_v4();
        assert_eq!(decode(&issue(id, SECRET), SECRET), Some(id));
    }

    #[test]
    fn tampered_token_is_none() {
        let mut t = issue(Uuid::new_v4(), SECRET);
        t.push('x');
        assert_eq!(decode(&t, SECRET), None);
        assert_eq!(
            decode(
                &issue(Uuid::new_v4(), SECRET),
                "another-secret-another-secret-0000"
            ),
            None
        );
    }

    #[test]
    fn expired_token_is_none() {
        let t = issue_at(Uuid::new_v4(), SECRET, 1_000, 10);
        assert_eq!(decode(&t, SECRET), None);
    }
}
