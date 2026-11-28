//! JWT 签名密钥：构造时校验长度，`Debug` 不暴露内容。

use std::fmt;

use crate::error::{AppError, Result};

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub const MIN_BYTES: usize = 32;

    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.len() < Self::MIN_BYTES {
            return Err(AppError::config(format!(
                "JWT secret must be at least {} bytes",
                Self::MIN_BYTES
            )));
        }
        Ok(Self(value))
    }

    /// 两个 v4 UUID 的 hex 拼接：64 个十六进制字符，244 位熵。
    pub fn generate() -> Self {
        Self(format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ))
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_minimum_length_is_inclusive() {
        assert!(Secret::new("a".repeat(31)).is_err());
        assert!(Secret::new("a".repeat(32)).is_ok());
    }

    #[test]
    fn generated_secrets_are_hex_and_distinct() {
        let secret = Secret::generate();
        assert_eq!(secret.expose().len(), 64);
        assert!(secret.expose().chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(secret.expose(), Secret::generate().expose());
    }

    #[test]
    fn debug_does_not_print_the_value() {
        let secret = Secret::new("a".repeat(32)).unwrap();
        assert_eq!(format!("{secret:?}"), "Secret(<redacted>)");
    }
}
