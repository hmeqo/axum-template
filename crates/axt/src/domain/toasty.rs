use crate::error::Result;

#[macro_export]
macro_rules! app_models {
    () => {
        toasty::models!(
            $crate::domain::user::User,
            $crate::domain::rbac::Role,
            $crate::domain::rbac::UserRole,
            $crate::domain::auth::RefreshToken,
            $crate::domain::auth::Session,
            $crate::domain::file::File,
        )
    };
}

/// 仅当记录不存在时把 toasty 错误视为 `None`；其它错误（连接失败等）照常上抛。
pub trait ToastyResultExt<T> {
    fn optional(self) -> Result<Option<T>>;
}

impl<T> ToastyResultExt<T> for std::result::Result<T, toasty::Error> {
    fn optional(self) -> Result<Option<T>> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.is_record_not_found() => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
