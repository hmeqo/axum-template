//! 长连接面：`ws`（`/ws`，合进主路由）与 `webtransport`（独立 UDP 监听，`webtransport.enabled` 开关）。

pub mod event;
#[cfg(feature = "webtransport")]
pub mod webtransport;
pub mod ws;

pub use event::AppEvent;

/// `/ws` 入站文本帧上限。
pub(crate) const MAX_TEXT_FRAME_BYTES: usize = 1024 * 1024;

/// 服务端 graceful drain：客户端可以重连到别的实例。
pub(crate) const CLOSE_DRAINING: u16 = 1001;

/// 会话被吊销：客户端不应重连。
pub(crate) const CLOSE_REVOKED: u16 = 1000;

/// 凭证到期：客户端应刷新后重连。
pub(crate) const CLOSE_EXPIRED: u16 = 4001;

/// 长连接的关闭原因；wire code 与 reason 只在这里映射。
#[derive(Clone, Copy)]
pub(crate) enum CloseReason {
    Expired,
    Revoked,
    Draining,
}

impl CloseReason {
    pub(crate) fn code(self) -> u16 {
        match self {
            Self::Expired => CLOSE_EXPIRED,
            Self::Revoked => CLOSE_REVOKED,
            Self::Draining => CLOSE_DRAINING,
        }
    }

    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Expired => "credential expired",
            Self::Revoked => "session revoked",
            Self::Draining => "server shutting down",
        }
    }
}

/// 凭证到期时刻对应的单调时钟截止点；已过期时立即触发。
pub(crate) fn expiry_deadline(expires_at: jiff::Timestamp) -> tokio::time::Instant {
    let remaining = (expires_at.as_second() - jiff::Timestamp::now().as_second()).max(0) as u64;
    tokio::time::Instant::now() + std::time::Duration::from_secs(remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expired_credential_has_an_immediate_deadline() {
        let past = jiff::Timestamp::now() - jiff::Span::new().seconds(1);
        assert!(expiry_deadline(past) <= tokio::time::Instant::now());
    }
}
