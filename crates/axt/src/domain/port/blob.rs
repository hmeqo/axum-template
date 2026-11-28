use std::{ffi::OsString, time::SystemTime};

use tokio::io::AsyncRead;

use crate::{domain::id::FileId, error::Result};

/// 存储目录里的一个条目。
#[derive(Debug, Clone)]
pub struct BlobEntry {
    /// 目录名；文件存储下就是 `FileId` 的文本，非 UTF-8 时保留原样。
    pub name: OsString,
    /// 目录里 `origin` 的长度；没有 `origin` 即 `None`。
    pub origin_len: Option<u64>,
    /// `origin` 的 mtime；没有 `origin` 时退回目录自身的 mtime。
    pub modified: SystemTime,
}

/// 一条可流式下发的存储内容及其长度。
pub struct BlobReader {
    pub stream: Box<dyn AsyncRead + Send + Unpin>,
    pub len: u64,
}

impl std::fmt::Debug for BlobReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlobReader")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

/// 文件服务需要的全部存储操作；方法集合就是调用点。
#[async_trait::async_trait]
pub trait BlobStore: Send + Sync {
    async fn write(&self, id: FileId, data: &[u8]) -> Result<()>;
    async fn open(&self, id: FileId) -> Result<Option<BlobReader>>;
    async fn write_thumb(&self, id: FileId, name: &str, data: &[u8]) -> Result<()>;
    async fn open_thumb(&self, id: FileId, name: &str) -> Result<Option<BlobReader>>;
    async fn list_derivatives(&self, id: FileId) -> Result<Vec<String>>;
    async fn delete_derivative(&self, id: FileId, name: &str) -> Result<()>;
    async fn delete(&self, id: FileId) -> Result<()>;
    async fn list(&self) -> Result<Vec<BlobEntry>>;
    async fn delete_entry(&self, name: &std::ffi::OsStr) -> Result<()>;
}
