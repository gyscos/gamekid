//! The parents' password (argon2), login cookie and bearer tokens.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::http::{HeaderMap, header};

/// Name of the login cookie.
pub const COOKIE: &str = "gk_session";
/// How long a login lasts.
pub const SESSION_S: u64 = 30 * 86400;

/// The PHC string (argon2id, random salt) of `password`.
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).expect("the OS random source works");
    let salt = SaltString::encode_b64(&salt)?;
    Ok(Argon2::default().hash_password(password.as_bytes(), &salt)?.to_string())
}

/// Whether `password` matches the PHC string `hash` (false if `hash` is malformed).
pub fn is_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
}

/// Whether `hash` is a PHC string that [`is_password`] can check.
pub fn is_valid_hash(hash: &str) -> bool {
    PasswordHash::new(hash).is_ok()
}

/// The value of cookie `name` in a `Cookie` header.
pub fn cookie_value<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header.split(';').filter_map(|pair| pair.trim().split_once('=')).find(|(key, _)| *key == name).map(|(_, value)| value)
}

/// The token of an `Authorization: Bearer <token>` header.
pub fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
}

/// `Set-Cookie` value of the login cookie (`value` empty: expire it).
pub fn set_cookie(value: &str, is_https: bool) -> String {
    let max_age = if value.is_empty() { 0 } else { SESSION_S };
    let secure = if is_https { "; Secure" } else { "" };
    format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords() {
        let hash = hash_password("correct horse").unwrap();
        assert!(is_valid_hash(&hash));
        assert!(is_password("correct horse", &hash));
        assert!(!is_password("wrong", &hash));
        assert!(!is_password("correct horse", "not a hash"));
    }

    #[test]
    fn cookies() {
        assert_eq!(cookie_value("a=1; gk_session=abc; b=2", COOKIE), Some("abc"));
        assert_eq!(cookie_value("a=1", COOKIE), None);
        assert!(set_cookie("abc", true).ends_with("; Secure"));
        assert!(set_cookie("", false).contains("Max-Age=0"));
    }
}
