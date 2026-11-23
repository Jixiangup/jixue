use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct RuntimeConfig {
    pub(crate) preferences_path: PathBuf,
    pub(crate) provider: Option<std::sync::Arc<dyn auth::DeviceAuthProvider>>,
    values: HashMap<String, String>,
}

impl RuntimeConfig {
    /// Read local dotenv values without mutating the process environment; real environment wins.
    pub fn load() -> Result<Self> {
        let env_path = std::env::var_os("JIXUE_ENV_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".env"));
        let local = read_env(&env_path)?;
        let value = |name: &str| {
            std::env::var(name)
                .ok()
                .or_else(|| local.get(name).cloned())
        };
        let directory = match value("JIXUE_CONFIG_DIR").filter(|value| !value.trim().is_empty()) {
            Some(value) => PathBuf::from(value),
            None => directories::ProjectDirs::from("", "", "Jixue")
                .context("无法确定系统配置目录，请配置 JIXUE_CONFIG_DIR")?
                .config_dir()
                .to_path_buf(),
        };
        Ok(Self {
            preferences_path: directory.join("preferences.json"),
            provider: None,
            values: local,
        })
    }

    /// Application composition reads provider-specific configuration; settings stays neutral.
    pub fn value(&self, name: &str) -> Option<String> {
        std::env::var(name)
            .ok()
            .or_else(|| self.values.get(name).cloned())
    }

    pub fn with_provider(mut self, provider: std::sync::Arc<dyn auth::DeviceAuthProvider>) -> Self {
        self.provider = Some(provider);
        self
    }

    /// A process-lifetime GUI lock scoped to this configuration directory.
    pub fn instance_lock_path(&self) -> PathBuf {
        self.preferences_path.with_file_name("desktop.lock")
    }

    /// Explicit paths allow callers and tests to isolate application preferences.
    pub fn new(
        preferences_path: PathBuf,
        provider: Option<std::sync::Arc<dyn auth::DeviceAuthProvider>>,
    ) -> Self {
        Self {
            preferences_path,
            provider,
            values: HashMap::new(),
        }
    }
}

fn read_env(path: &Path) -> Result<HashMap<String, String>> {
    let entries = match dotenvy::from_path_iter(path) {
        Ok(entries) => entries,
        Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(HashMap::new());
        }
        Err(_) => anyhow::bail!("无法读取 .env 配置，请检查文件路径与格式。"),
    };
    entries
        .collect::<std::result::Result<HashMap<_, _>, _>>()
        .map_err(|_| {
            anyhow::anyhow!(".env 配置格式无效；请参照 .env.example，配置值不会写入日志。")
        })
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preferences {
    #[serde(default)]
    pub(crate) appearance: Appearance,
}

impl Preferences {
    pub(crate) fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).context("外观配置格式无效，未覆盖原文件"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).context("无法读取外观配置"),
        }
    }

    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        let directory = path.parent().context("配置文件缺少父目录")?;
        std::fs::create_dir_all(directory).context("无法创建配置目录")?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(directory).context("无法创建临时配置")?;
        serde_json::to_writer_pretty(&mut temporary, self).context("无法编码外观配置")?;
        temporary.write_all(b"\n").context("无法写入外观配置")?;
        temporary.as_file().sync_all().context("无法保存外观配置")?;
        temporary
            .persist(path)
            .map_err(|error| error.error)
            .context("无法替换外观配置")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_round_trips_without_account_secrets() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("preferences.json");
        assert!(Preferences::load(&path).unwrap().appearance == Appearance::System);
        Preferences {
            appearance: Appearance::Dark,
        }
        .save(&path)
        .unwrap();
        assert!(Preferences::load(&path).unwrap().appearance == Appearance::Dark);
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(value, serde_json::json!({"appearance":"dark"}));
    }

    #[test]
    fn malformed_preferences_are_not_silently_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("preferences.json");
        std::fs::write(&path, b"invalid").unwrap();
        assert!(Preferences::load(&path).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"invalid");
    }

    #[test]
    fn dotenv_is_read_without_changing_process_environment() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fixture.env");
        std::fs::write(&path, "JIXUE_GITHUB_CLIENT_ID=fictional-client\n").unwrap();
        assert_eq!(
            read_env(&path)
                .unwrap()
                .get("JIXUE_GITHUB_CLIENT_ID")
                .map(String::as_str),
            Some("fictional-client")
        );
        std::fs::write(&path, "INVALID='unterminated").unwrap();
        assert!(read_env(&path).is_err());
    }
}
