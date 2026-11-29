//! Configuration files and data directories on disk.
//!
//! Resolution order (configuration.md): built-in defaults, the shipped
//! `config/default.toml`, the user configuration file, then command-line
//! flags. This module finds and reads the user file; parsing and merging is
//! done by `limitmenoi_core::config`.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// File name of the user configuration file.
pub const CONFIG_FILE: &str = "config.toml";

/// Directory name under the platform configuration directory.
pub const APP_DIR: &str = "limitmenoi";

/// The target platform, as far as configuration paths are concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// `%APPDATA%\limitmenoi\config.toml`
    Windows,
    /// `~/Library/Application Support/limitmenoi/config.toml`
    MacOs,
    /// `$XDG_CONFIG_HOME/limitmenoi/config.toml`, else
    /// `~/.config/limitmenoi/config.toml`
    Unix,
}

impl Platform {
    /// The platform this binary was built for.
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Unix
        }
    }
}

/// The default user configuration path for the current platform and
/// environment, or `None` when the needed environment variable is unset.
pub fn default_config_path() -> Option<PathBuf> {
    default_config_path_for(Platform::current(), |name| std::env::var_os(name))
}

/// [`default_config_path`] for an explicit platform and environment lookup.
/// Empty or relative environment values are ignored.
pub fn default_config_path_for(
    platform: Platform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match platform {
        Platform::Windows => absolute("APPDATA")?,
        Platform::MacOs => absolute("HOME")?
            .join("Library")
            .join("Application Support"),
        Platform::Unix => match absolute("XDG_CONFIG_HOME") {
            Some(dir) => dir,
            None => absolute("HOME")?.join(".config"),
        },
    };
    Some(base.join(APP_DIR).join(CONFIG_FILE))
}

/// The default `storage.data_dir` for the current platform and environment,
/// or `None` when the needed environment variable is unset.
pub fn default_data_dir() -> Option<PathBuf> {
    default_data_dir_for(Platform::current(), |name| std::env::var_os(name))
}

/// [`default_data_dir`] for an explicit platform and environment lookup:
/// `%LOCALAPPDATA%\limitmenoi` (Windows; local, not roaming, data),
/// `~/Library/Application Support/limitmenoi` (macOS), and
/// `$XDG_DATA_HOME/limitmenoi`, else `~/.local/share/limitmenoi` (Unix).
/// Empty or relative environment values are ignored.
pub fn default_data_dir_for(
    platform: Platform,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match platform {
        Platform::Windows => absolute("LOCALAPPDATA")?,
        Platform::MacOs => absolute("HOME")?
            .join("Library")
            .join("Application Support"),
        Platform::Unix => match absolute("XDG_DATA_HOME") {
            Some(dir) => dir,
            None => absolute("HOME")?.join(".local").join("share"),
        },
    };
    Some(base.join(APP_DIR))
}

/// Why a configuration file could not be read.
#[derive(Debug)]
pub struct ReadError {
    /// The file that failed.
    pub path: PathBuf,
    /// The underlying error.
    pub source: io::Error,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read {}: {}", self.path.display(), self.source)
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Reads a configuration file. A missing file is not an error when
/// `optional` is true (the default user file need not exist); an explicitly
/// requested file must exist.
pub fn read_config_file(path: &Path, optional: bool) -> Result<Option<String>, ReadError> {
    // Refuse directories, FIFOs and devices (`--config /dev/zero` would
    // never finish reading).
    if let Ok(meta) = std::fs::metadata(path) {
        if !meta.is_file() {
            return Err(ReadError {
                path: path.to_path_buf(),
                source: io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"),
            });
        }
    }
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if optional && e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ReadError {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(v))
        }
    }

    fn abs(path: &str) -> PathBuf {
        // Absolute on both Windows and Unix test hosts.
        std::env::temp_dir().join(path)
    }

    #[test]
    fn windows_uses_appdata() {
        let appdata = abs("AppData");
        let vars = [("APPDATA", appdata.to_str().unwrap())];

        assert_eq!(
            default_config_path_for(Platform::Windows, env(&vars)),
            Some(appdata.join("limitmenoi").join("config.toml"))
        );
    }

    #[test]
    fn unix_prefers_xdg_config_home() {
        let xdg = abs("xdg");
        let home = abs("home");
        let vars = [
            ("XDG_CONFIG_HOME", xdg.to_str().unwrap()),
            ("HOME", home.to_str().unwrap()),
        ];

        assert_eq!(
            default_config_path_for(Platform::Unix, env(&vars)),
            Some(xdg.join("limitmenoi").join("config.toml"))
        );
    }

    #[test]
    fn unix_falls_back_to_home_dot_config() {
        let home = abs("home");
        let vars = [("HOME", home.to_str().unwrap())];

        assert_eq!(
            default_config_path_for(Platform::Unix, env(&vars)),
            Some(home.join(".config").join("limitmenoi").join("config.toml"))
        );
    }

    #[test]
    fn macos_uses_application_support() {
        let home = abs("home");
        let vars = [("HOME", home.to_str().unwrap())];

        assert_eq!(
            default_config_path_for(Platform::MacOs, env(&vars)),
            Some(
                home.join("Library")
                    .join("Application Support")
                    .join("limitmenoi")
                    .join("config.toml")
            )
        );
    }

    #[test]
    fn data_directories_follow_each_platform_convention() {
        let local = abs("Local");
        let home = abs("home");
        let xdg = abs("xdg-data");
        let windows = [("LOCALAPPDATA", local.to_str().unwrap())];
        let home_only = [("HOME", home.to_str().unwrap())];
        let with_xdg = [
            ("XDG_DATA_HOME", xdg.to_str().unwrap()),
            ("HOME", home.to_str().unwrap()),
        ];

        assert_eq!(
            default_data_dir_for(Platform::Windows, env(&windows)),
            Some(local.join("limitmenoi"))
        );
        assert_eq!(
            default_data_dir_for(Platform::MacOs, env(&home_only)),
            Some(
                home.join("Library")
                    .join("Application Support")
                    .join("limitmenoi")
            )
        );
        assert_eq!(
            default_data_dir_for(Platform::Unix, env(&with_xdg)),
            Some(xdg.join("limitmenoi"))
        );
        assert_eq!(
            default_data_dir_for(Platform::Unix, env(&home_only)),
            Some(home.join(".local").join("share").join("limitmenoi"))
        );
        assert_eq!(default_data_dir_for(Platform::Windows, env(&[])), None);
    }

    #[test]
    fn missing_or_relative_environment_gives_no_path() {
        assert_eq!(default_config_path_for(Platform::Windows, env(&[])), None);
        let vars = [("XDG_CONFIG_HOME", "relative/dir"), ("HOME", "")];
        assert_eq!(default_config_path_for(Platform::Unix, env(&vars)), None);
    }

    fn scratch_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("limitmenoi-storage-tests")
            .join(format!("{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_an_existing_file() {
        let path = scratch_dir("reads").join("config.toml");
        std::fs::write(&path, "[policy]\nlevel = \"safe\"\n").unwrap();

        let text = read_config_file(&path, false).unwrap();

        assert_eq!(text.as_deref(), Some("[policy]\nlevel = \"safe\"\n"));
    }

    #[test]
    fn missing_optional_file_is_none() {
        let path = scratch_dir("optional").join("absent.toml");

        assert!(read_config_file(&path, true).unwrap().is_none());
    }

    #[test]
    fn a_directory_is_rejected_even_when_optional() {
        let dir = scratch_dir("directory");

        let err = read_config_file(&dir, true).unwrap_err();

        assert_eq!(err.path, dir);
        assert_eq!(err.source.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn missing_required_file_is_an_error_naming_the_path() {
        let path = scratch_dir("required").join("absent.toml");

        let err = read_config_file(&path, false).unwrap_err();

        assert_eq!(err.path, path);
        assert!(err.to_string().contains("absent.toml"), "{err}");
    }
}
