//! 凭据词汇：用户名与新设密码的构造约束，以及密码列的哈希。

use argon2::{
    Argon2, PasswordHasher, PasswordVerifier, password_hash::phc::PasswordHash as PhcHash,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    bail,
    error::{AppError, ErrorCode, Result},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

impl Username {
    pub const MIN_CHARS: usize = 3;
    pub const MAX_CHARS: usize = 20;

    pub fn new(raw: impl Into<String>) -> Result<Self> {
        let raw = raw.into();
        check_len(&raw, Self::MIN_CHARS, Self::MAX_CHARS, "Username")?;
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub const MIN_CHARS: usize = 8;
    pub const MAX_CHARS: usize = 32;

    pub fn new(raw: impl Into<String>) -> Result<Self> {
        let raw = raw.into();
        check_len(&raw, Self::MIN_CHARS, Self::MAX_CHARS, "Password")?;
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn check_len(raw: &str, min: usize, max: usize, label: &str) -> Result<()> {
    if (min..=max).contains(&raw.chars().count()) {
        return Ok(());
    }

    bail!(AppError::business_msg(
        ErrorCode::InputInvalidFields,
        format!("{label} must be between {min} and {max} characters"),
    ))
}

/// 密码列的列类型。
#[derive(Clone, PartialEq, Serialize, Deserialize, toasty::Embed, ToSchema)]
#[serde(transparent)]
pub struct PasswordHash(String);

impl std::fmt::Debug for PasswordHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordHash(<redacted>)")
    }
}

impl PasswordHash {
    pub fn hash(plain: &Password) -> Result<Self> {
        let argon2 = Argon2::default();
        let hash = argon2
            .hash_password(plain.as_str().as_bytes())
            .map_err(|e| AppError::internal(format!("Password hashing failed: {e}")))?;
        Ok(Self(hash.to_string()))
    }

    /// 校验既有密码：接受任意明文，登录时不套长度策略。
    pub fn verify(&self, plain: &str) -> Result<bool> {
        let parsed = PhcHash::new(&self.0)
            .map_err(|e| AppError::internal(format!("Invalid password hash: {e}")))?;
        Ok(Argon2::default()
            .verify_password(plain.as_bytes(), &parsed)
            .is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_bounds_are_inclusive() {
        assert_eq!(Username::new("abc").unwrap().as_str(), "abc");
        assert_eq!(Username::new("a".repeat(20)).unwrap().as_str().len(), 20);
        assert!(Username::new("ab").is_err());
        assert!(Username::new("a".repeat(21)).is_err());
    }

    #[test]
    fn password_bounds_are_inclusive() {
        assert!(Password::new("12345678").is_ok());
        assert_eq!(Password::new("a".repeat(32)).unwrap().as_str().len(), 32);
        assert!(Password::new("1234567").is_err());
        assert!(Password::new("a".repeat(33)).is_err());
    }

    #[test]
    fn bounds_count_characters_not_bytes() {
        assert!(Username::new("汉".repeat(20)).is_ok());
        assert!(Password::new("密".repeat(11)).is_ok());
    }

    #[test]
    fn violations_are_client_visible_input_errors() {
        let err = Username::new("ab").unwrap_err();
        assert_eq!(err.code(), Some(ErrorCode::InputInvalidFields));
    }

    #[test]
    fn hash_then_verify_roundtrip() {
        let hash = PasswordHash::hash(&Password::new("test_password_123").unwrap()).unwrap();
        assert!(hash.verify("test_password_123").unwrap());
        assert!(!hash.verify("wrong_password").unwrap());
    }
}
