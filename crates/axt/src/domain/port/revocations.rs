use crate::domain::id::{SessionId, UserId};

/// 活连接的吊销：会话删除后，来自它的长连接必须关闭且不再重连。
pub trait SessionRevocations: Send + Sync {
    fn revoke_user(&self, user_id: UserId) -> usize;
    fn revoke_user_except(&self, user_id: UserId, keep: SessionId) -> usize;
    fn revoke_session(&self, session_id: SessionId) -> usize;
}
