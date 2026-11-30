use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub jwt_secret: String,
    pub port: u16,
    pub frontend_origin: String,
    pub cookie_secure: bool,
    /// Accept simulated (no-gateway) order confirmation from any logged-in user.
    pub allow_simulated_payments: bool,
    /// Shared secret a payment gateway sends in `x-payment-secret` to confirm orders.
    pub payment_webhook_secret: Option<String>,
    /// Trust `x-forwarded-for` (only behind a proxy that overwrites it).
    pub trust_proxy: bool,
}

/// Panics on placeholder or low-entropy secrets so a copied `.env.example` can't reach prod.
fn assert_strong_secret(secret: &str) {
    let mut seen = [false; 256];
    for b in secret.bytes() {
        seen[b as usize] = true;
    }
    let distinct = seen.iter().filter(|s| **s).count();
    let lower = secret.to_lowercase();
    assert!(
        secret.len() >= 32,
        "JWT_SECRET must be at least 32 bytes long"
    );
    assert!(
        !lower.contains("change-me") && !lower.contains("replace-with") && distinct >= 12,
        "JWT_SECRET is a placeholder or too weak; generate one with `openssl rand -hex 32`"
    );
}

impl Config {
    pub fn from_env() -> Self {
        let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");
        assert_strong_secret(&jwt_secret);
        let cookie_secure = env::var("COOKIE_SECURE").is_ok_and(|v| v == "true");
        let allow_simulated_payments =
            env::var("ALLOW_SIMULATED_PAYMENTS").is_ok_and(|v| v == "true");
        assert!(
            !(cookie_secure && allow_simulated_payments),
            "ALLOW_SIMULATED_PAYMENTS must be false when COOKIE_SECURE=true (production)"
        );
        Self {
            database_url: env::var("DATABASE_URL").expect("DATABASE_URL must be set"),
            jwt_secret,
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(8080),
            frontend_origin: env::var("FRONTEND_ORIGIN")
                .unwrap_or_else(|_| "http://localhost:3000".into()),
            cookie_secure,
            allow_simulated_payments,
            payment_webhook_secret: env::var("PAYMENT_WEBHOOK_SECRET")
                .ok()
                .filter(|v| !v.is_empty()),
            trust_proxy: env::var("TRUST_PROXY").is_ok_and(|v| v == "true"),
        }
    }

    /// Fixed config for integration tests (no environment access).
    pub fn for_tests() -> Self {
        Self {
            database_url: String::new(),
            jwt_secret: "test-secret-test-secret-test-secret-0000".into(),
            port: 0,
            frontend_origin: "http://localhost:3000".into(),
            cookie_secure: false,
            allow_simulated_payments: true,
            payment_webhook_secret: None,
            trust_proxy: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::assert_strong_secret;

    #[test]
    #[should_panic(expected = "placeholder")]
    fn rejects_example_placeholder() {
        assert_strong_secret("change-me-32-chars-minimum-please-0000");
    }

    #[test]
    #[should_panic(expected = "placeholder")]
    fn rejects_replace_with_placeholder() {
        assert_strong_secret("replace-with-64-hex-chars-from-openssl-rand-hex-32");
    }

    #[test]
    #[should_panic(expected = "placeholder")]
    fn rejects_low_entropy() {
        assert_strong_secret("abababababababababababababababababab");
    }

    #[test]
    fn accepts_random_hex() {
        assert_strong_secret("9f2c41d7a0b8e35c6d1f4a7b2e8c05d39a6f1b4e7c2d8a05f3b9e6c1d4a72e8b");
    }
}
