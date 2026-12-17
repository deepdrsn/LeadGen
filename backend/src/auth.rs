//! Multi-user authentication.
//!
//! The API is gated behind bearer-token sessions. Each registered user has an
//! account (username + password) stored in the central `users` table, and their
//! data lives in an isolated per-user database. Passwords are never stored in
//! plaintext: they are hashed with PBKDF2-HMAC-SHA256.
//!
//! Sessions are stored in the central SQLite database and remain valid across
//! server restarts until their configured expiration time or explicit logout.

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use ring::{digest, pbkdf2};
use ring::rand::{SecureRandom, SystemRandom};
use std::num::NonZeroU32;

use crate::db::Db;

const CRED_LEN: usize = 32;
const ITERATIONS: u32 = 100_000;
const SESSION_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;
const SESSION_RENEW_AFTER_SECONDS: i64 = 24 * 60 * 60;
const RATE_LIMIT_WINDOW_SECONDS: i64 = 15 * 60;
const RATE_LIMIT_MAX_ATTEMPTS: usize = 10;

fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    SystemRandom::new()
        .fill(&mut buf)
        .expect("secure random number generator unavailable");
    buf
}

/// Hash a password to a self-describing `base64(salt)$base64(hash)` string.
pub fn hash_password(password: &str) -> String {
    let salt = random_bytes(16);
    let mut out = [0u8; CRED_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ITERATIONS).unwrap(),
        &salt,
        password.as_bytes(),
        &mut out,
    );
    format!("{}${}", B64.encode(salt), B64.encode(out))
}

/// Constant-time check of a password against a stored hash string.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let Some((salt_b64, hash_b64)) = stored.split_once('$') else {
        return false;
    };
    let Ok(salt) = B64.decode(salt_b64) else {
        return false;
    };
    let Ok(expected) = B64.decode(hash_b64) else {
        return false;
    };
    let mut out = [0u8; CRED_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ITERATIONS).unwrap(),
        &salt,
        password.as_bytes(),
        &mut out,
    );
    constant_time_eq(&out, &expected)
}

/// Constant-time byte comparison (no short-circuit on the first mismatch).
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Create a persistent session token bound to a logged-in user.
pub fn create_session(db: &Db, username: &str) -> Result<String, String> {
    let token = generate_session_token();
    let now = chrono::Utc::now().timestamp();
    db.create_session_record(&token, username, now)
        .map_err(|e| format!("failed to create session: {e}"))?;
    Ok(token)
}

pub fn generate_session_token() -> String {
    B64.encode(random_bytes(32))
}

/// Generate a human-readable single-use recovery key (`LG-XXXX-XXXX-XXXX`)
/// from the system CSPRNG.
pub fn generate_recovery_key() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = random_bytes(12);
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect();
    format!(
        "LG-{}-{}-{}",
        chars[0..4].iter().collect::<String>(),
        chars[4..8].iter().collect::<String>(),
        chars[8..12].iter().collect::<String>(),
    )
}

/// If the bearer token is a current valid session, return the username it
/// belongs to. Expired sessions are lazily evicted, and active sessions older
/// than 24 hours are renewed via a sliding window.
pub fn username_for_token(db: &Db, token: &str) -> Option<String> {
    let now = chrono::Utc::now().timestamp();
    let cutoff = now - SESSION_TTL_SECONDS;
    let _ = db.purge_expired_sessions(cutoff);
    match db.session_username(token) {
        Some((username, created)) if created >= cutoff => {
            if now - created >= SESSION_RENEW_AFTER_SECONDS {
                let _ = db.renew_session_record(token, now);
            }
            Some(username)
        }
        Some(_) => {
            let _ = db.revoke_session_record(token);
            None
        }
        None => None,
    }
}

/// Explicitly renew an active session and return its new expiration epoch.
pub fn renew_session(db: &Db, token: &str) -> Option<i64> {
    let username = username_for_token(db, token)?;
    let _ = username;
    let now = chrono::Utc::now().timestamp();
    if db.renew_session_record(token, now).is_ok() {
        Some(now + SESSION_TTL_SECONDS)
    } else {
        None
    }
}

/// Persistent sliding-window throttle for login and password recovery attempts.
pub struct LoginThrottle;

impl LoginThrottle {
    pub fn subject_hash(scope: &str, key: &str) -> String {
        let subject = format!("{scope}\0{}", key.trim().to_ascii_lowercase());
        digest::digest(&digest::SHA256, subject.as_bytes())
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[cfg(test)]
    pub fn is_blocked(
        db: &Db,
        scope: &str,
        key: &str,
        now: i64,
    ) -> Result<bool, rusqlite::Error> {
        let subject_hash = Self::subject_hash(scope, key);
        db.count_auth_failures(scope, &subject_hash, now - RATE_LIMIT_WINDOW_SECONDS)
            .map(|attempts| attempts >= RATE_LIMIT_MAX_ATTEMPTS)
    }

    pub fn try_begin_attempt(
        db: &Db,
        scope: &str,
        key: &str,
        now: i64,
    ) -> Result<bool, rusqlite::Error> {
        let subject_hash = Self::subject_hash(scope, key);
        db.try_begin_auth_attempt(
            scope,
            &subject_hash,
            now,
            now - RATE_LIMIT_WINDOW_SECONDS,
            RATE_LIMIT_MAX_ATTEMPTS,
        )
    }

    pub fn reset(db: &Db, scope: &str, key: &str) -> Result<(), rusqlite::Error> {
        let subject_hash = Self::subject_hash(scope, key);
        db.clear_auth_failures(scope, &subject_hash)
    }

}

/// Invalidate a session (logout).
pub fn revoke_session(db: &Db, token: &str) {
    let _ = db.revoke_session_record(token);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies_password() {
        let h = hash_password("correct horse");
        // Not stored in plaintext.
        assert!(!h.contains("correct horse"));
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("wrong", &h));
    }

    #[test]
    fn verify_rejects_malformed() {
        assert!(!verify_password("x", "not-a-hash"));
        assert!(!verify_password("x", "salt_only$"));
    }

    #[test]
    fn constant_time_comparison_works() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"ab", b"abc"));
        assert!(!constant_time_eq(&[0u8; 0], b"x"));
    }

    #[test]
    fn sessions_create_and_validate() {
        let path = std::env::temp_dir().join(format!(
            "leadgen-auth-test-{}-{}.db",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let db = Db::new(path.to_str().unwrap()).unwrap();
        db.register_user("alice", "$hash").unwrap();
        db.register_user("bob", "$hash").unwrap();
        let t1 = create_session(&db, "alice").unwrap();
        let t2 = create_session(&db, "bob").unwrap();
        assert!(username_for_token(&db, &t1).is_some());
        assert!(username_for_token(&db, &t2).is_some());
        assert!(username_for_token(&db, "bogus-token").is_none());
        // Session is bound to the user who logged in.
        assert_eq!(username_for_token(&db, &t1).as_deref(), Some("alice"));
        assert_eq!(username_for_token(&db, &t2).as_deref(), Some("bob"));
        revoke_session(&db, &t1);
        assert!(username_for_token(&db, &t1).is_none());
        assert!(username_for_token(&db, &t2).is_some());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn login_throttle_blocks_after_max_attempts_and_resets() {
        let db = Db::new(":memory:").unwrap();
        let now = 1_700_000_000;
        for i in 0..RATE_LIMIT_MAX_ATTEMPTS {
            assert!(!LoginThrottle::is_blocked(&db, "login", "alice", now + i as i64).unwrap());
            assert!(LoginThrottle::try_begin_attempt(&db, "login", "alice", now + i as i64).unwrap());
        }
        assert!(LoginThrottle::is_blocked(&db, "login", "ALICE", now + 20).unwrap());
        assert!(!LoginThrottle::try_begin_attempt(&db, "login", "alice", now + 20).unwrap());
        // Window expires after 15 minutes
        assert!(
            !LoginThrottle::is_blocked(&db, "login", "alice", now + RATE_LIMIT_WINDOW_SECONDS + 30)
                .unwrap()
        );
        assert!(LoginThrottle::try_begin_attempt(&db, "login", "alice", now + RATE_LIMIT_WINDOW_SECONDS + 30).unwrap());
        assert!(LoginThrottle::try_begin_attempt(&db, "login", "bob", now).unwrap());
        LoginThrottle::reset(&db, "login", "bob").unwrap();
        assert!(!LoginThrottle::is_blocked(&db, "login", "bob", now + 1).unwrap());
        assert!(!LoginThrottle::is_blocked(&db, "recovery", "alice", now + 1).unwrap());
    }

    #[test]
    fn login_throttle_survives_database_reopen() {
        let path = std::env::temp_dir().join(format!(
            "leadgen-auth-throttle-{}-{}.db",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let now = 1_700_000_000;
        {
            let db = Db::new(path.to_str().unwrap()).unwrap();
            assert!(LoginThrottle::try_begin_attempt(&db, "login", "alice", now).unwrap());
        }
        let reopened = Db::new(path.to_str().unwrap()).unwrap();
        assert_eq!(
            reopened
                .count_auth_failures(
                    "login",
                    &LoginThrottle::subject_hash("login", "ALICE"),
                    now - RATE_LIMIT_WINDOW_SECONDS,
                )
                .unwrap(),
            1
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn concurrent_login_attempts_are_atomically_capped() {
        let db = Db::new(":memory:").unwrap();
        let now = 1_700_000_000;
        let handles: Vec<_> = (0..32)
            .map(|_| {
                let db = db.clone();
                std::thread::spawn(move || {
                    LoginThrottle::try_begin_attempt(&db, "login", "alice", now).unwrap()
                })
            })
            .collect();
        let admitted = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .filter(|admitted| *admitted)
            .count();
        assert_eq!(admitted, RATE_LIMIT_MAX_ATTEMPTS);
    }

    #[test]
    fn recovery_key_format_and_sliding_renewal_work() {
        let key = generate_recovery_key();
        assert!(key.starts_with("LG-"));
        assert_eq!(key.len(), 17);

        let db = Db::new(":memory:").unwrap();
        db.register_user("alice", "$hash").unwrap();
        let token = create_session(&db, "alice").unwrap();
        // Backdate session by 2 days (still valid, past renew threshold).
        let two_days_ago = chrono::Utc::now().timestamp() - (2 * 24 * 60 * 60);
        db.renew_session_record(&token, two_days_ago).unwrap();
        assert_eq!(username_for_token(&db, &token).as_deref(), Some("alice"));
        let (_, updated_ts) = db.session_username(&token).unwrap();
        assert!(updated_ts > two_days_ago);
        assert!(renew_session(&db, &token).is_some());
    }
}
