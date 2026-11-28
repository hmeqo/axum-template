//! JWT 密钥文件：位置与安全读写；所有文件系统细节只在这里。

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

use crate::{
    domain::secret::Secret,
    error::{AppError, Result},
};

pub struct SecretFile {
    path: PathBuf,
}

impl SecretFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// 读取现有密钥；缺失或为空时生成一个新的并持久化。
    pub fn load_or_create(&self) -> Result<Secret> {
        if let Some(secret) = self.read()? {
            return Ok(secret);
        }
        self.create()
    }

    fn read(&self) -> Result<Option<Secret>> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(self.io_error(error)),
        };

        self.check_regular_and_private(&metadata)?;

        let value = fs::read_to_string(&self.path).map_err(|error| self.io_error(error))?;
        if value.trim().is_empty() {
            return Ok(None);
        }

        Secret::new(value.trim().to_owned()).map(Some).map_err(|_| {
            AppError::config(format!(
                "{} is shorter than {} bytes; delete it to regenerate",
                self.path.display(),
                Secret::MIN_BYTES
            ))
        })
    }

    fn create(&self) -> Result<Secret> {
        self.ensure_parent()?;
        let secret = Secret::generate();

        match self.write_new(&secret) {
            Ok(()) => Ok(secret),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if let Some(existing) = self.read()? {
                    return Ok(existing);
                }
                self.write_existing(&secret)?;
                Ok(secret)
            }
            Err(error) => Err(self.io_error(error)),
        }
    }

    fn write_new(&self, secret: &Secret) -> io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&self.path)?;
        file.write_all(secret.expose().as_bytes())
    }

    fn write_existing(&self, secret: &Secret) -> Result<()> {
        let metadata = fs::symlink_metadata(&self.path).map_err(|error| self.io_error(error))?;
        self.check_regular_and_private(&metadata)?;

        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.path)
            .map_err(|error| self.io_error(error))?;
        file.write_all(secret.expose().as_bytes())
            .map_err(|error| self.io_error(error))
    }

    fn ensure_parent(&self) -> Result<()> {
        let Some(parent) = self.path.parent() else {
            return Ok(());
        };

        let created = !parent.exists();
        fs::create_dir_all(parent).map_err(|error| self.io_error(error))?;

        #[cfg(unix)]
        if created {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
                .map_err(|error| self.io_error(error))?;
        }

        Ok(())
    }

    fn check_regular_and_private(&self, metadata: &fs::Metadata) -> Result<()> {
        if !metadata.file_type().is_file() {
            return Err(AppError::config(format!(
                "{} must be a regular file, not a symlink or special file",
                self.path.display()
            )));
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(AppError::config(format!(
                    "{} must not be accessible by group or others; run `chmod 600 {}` or delete it",
                    self.path.display(),
                    self.path.display()
                )));
            }
        }

        Ok(())
    }

    fn io_error(&self, error: io::Error) -> AppError {
        AppError::config(format!("{}: {error}", self.path.display()))
    }
}

#[cfg(test)]
fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("axt-secret-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_created_and_reused() {
        let dir = temp_dir();
        let path = dir.join("jwt-secret");
        let file = SecretFile::new(path.clone());

        let first = file.load_or_create().unwrap();
        let second = file.load_or_create().unwrap();
        assert_eq!(first.expose(), second.expose());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_file_is_regenerated() {
        let dir = temp_dir();
        let path = dir.join("jwt-secret");
        fs::write(&path, "").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }

        let secret = SecretFile::new(path.clone()).load_or_create().unwrap();
        assert_eq!(secret.expose().len(), 64);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_group_readable_file_is_rejected() {
        let dir = temp_dir();
        let path = dir.join("jwt-secret");
        fs::write(&path, "a".repeat(32)).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        }

        assert!(SecretFile::new(path).load_or_create().is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_is_rejected() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir();
        let target = dir.join("target");
        let link = dir.join("jwt-secret");
        fs::write(&target, "a".repeat(32)).unwrap();
        symlink(&target, &link).unwrap();

        assert!(SecretFile::new(link).load_or_create().is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
