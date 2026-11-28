use std::path::{Path, PathBuf};

use crate::{
    config::{meta::ENV_PREFIX, paths},
    error::{AppError, Result},
};

fn var(suffix: &str) -> Option<String> {
    std::env::var(format!("{}_{suffix}", ENV_PREFIX.as_str()))
        .ok()
        .filter(|v| !v.is_empty())
}

/// `AXT_HOME`：配置与数据的显式根目录。
pub fn home() -> Option<PathBuf> {
    var("HOME").map(PathBuf::from)
}

/// 在任何路径被解析之前校验 `AXT_HOME`；`~` 由 shell 展开，程序不解释。
pub fn validate_home() -> Result<()> {
    if let Some(home) = home()
        && !home.is_absolute()
    {
        return Err(AppError::config(
            "AXT_HOME must be an absolute path (`~` is expanded by the shell)",
        ));
    }
    Ok(())
}

/// 运行 profile（`AXT_ENV`），决定叠加哪个 `config.<name>.toml`。
pub fn profile() -> Option<String> {
    var("ENV")
}

/// 显式指定的配置文件，设置后不叠加其它来源。
pub fn config_file_override() -> Option<String> {
    var("CONFIG_FILE")
}

/// 加载 `.env`：只填充尚未设置的环境变量，因此真实环境变量始终优先。
pub fn load_env_file() -> Result<()> {
    if let Some(path) = var("ENV_FILE") {
        return load_dotenv(Path::new(&path));
    }

    let path = paths::env_file();
    if path.is_file() {
        load_dotenv(&path)?;
    }
    Ok(())
}

fn load_dotenv(path: &Path) -> Result<()> {
    dotenvy::from_path(path).map_err(|e| AppError::config(format!("{}: {e}", path.display())))
}
