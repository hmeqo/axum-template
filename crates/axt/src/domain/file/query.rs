//! 文件表上的具名操作：按所属用户的分页与计数。

use toasty::Db;

use crate::{
    domain::{file::File, id::UserId, pagination::Pagination},
    error::Result,
};

/// 该用户自己的文件，最新的在前。
pub async fn list_files(db: &mut Db, user_id: UserId, pagination: Pagination) -> Result<Vec<File>> {
    Ok(File::all()
        .filter(File::fields().user_id().eq(user_id))
        .order_by(File::fields().created_at().desc())
        .order_by(File::fields().id().desc())
        .limit(pagination.limit())
        .offset(pagination.offset())
        .exec(db)
        .await?)
}

pub async fn count_files(db: &mut Db, user_id: UserId) -> Result<u64> {
    Ok(File::all()
        .filter(File::fields().user_id().eq(user_id))
        .count()
        .exec(db)
        .await?)
}
