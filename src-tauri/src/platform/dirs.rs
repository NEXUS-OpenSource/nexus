//! Where NEXUS keeps its own files.
//!
//! | System | Default location |
//! | --- | --- |
//! | macOS | `~/Library/Application Support/dev.nexus.workspace` |
//! | Windows | `%APPDATA%\dev.nexus.workspace` |
//! | Linux | `$XDG_DATA_HOME/dev.nexus.workspace` (usually `~/.local/share/…`) |
//!
//! Setting `NEXUS_DATA_DIR` to an absolute path uses that folder instead. That is how a portable
//! copy, a second profile or a test run keeps away from the main data.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};

pub const OVERRIDE_VAR: &str = "NEXUS_DATA_DIR";

/// The folder named by `NEXUS_DATA_DIR`, when it is set to an absolute path.
pub fn override_dir() -> Option<PathBuf> {
    parse_override(std::env::var_os(OVERRIDE_VAR))
}

fn parse_override(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let path = PathBuf::from(value.filter(|v| !v.is_empty())?);
    path.is_absolute().then_some(path)
}

/// The data directory, created if needed.
pub fn data_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = match override_dir() {
        Some(dir) => dir,
        None => app.path().app_data_dir()?,
    };
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Keep the handle open for the lifetime of this app. The OS releases the lock on
/// process exit, including crashes. Leave the lock file in place so all contenders
/// open the same file even when the previous process is shutting down.
pub struct ProfileLock {
    _file: File,
}

impl ProfileLock {
    pub fn acquire(dir: &Path) -> crate::error::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join("nexus.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => {
                Err("Another NEXUS instance is using this data folder. Use its window or quit it before reopening this profile.".into())
            }
            Err(std::fs::TryLockError::Error(error)) => {
                Err(crate::error::AppError::Msg(format!("Could not lock the NEXUS data folder: {error}")))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_absolute_override_is_used() {
        assert_eq!(parse_override(None), None);
        assert_eq!(parse_override(Some("".into())), None);
        assert_eq!(parse_override(Some("relative/dir".into())), None);
        let abs = std::env::temp_dir().join("nexus-portable");
        assert_eq!(parse_override(Some(abs.clone().into_os_string())), Some(abs));
    }
}
