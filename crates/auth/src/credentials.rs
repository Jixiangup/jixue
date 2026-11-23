use crate::Session;
use anyhow::{Result, ensure};

/// Native credentials are partitioned by provider ID, authorization server, and client ID.
pub struct CredentialStore {
    service: String,
    binding: String,
}
impl CredentialStore {
    pub fn new(provider_id: &str, binding: String) -> Result<Self> {
        ensure!(
            !provider_id.is_empty()
                && provider_id
                    .bytes()
                    .all(|value| value.is_ascii_alphanumeric() || b".-_".contains(&value)),
            "授权提供方标识无效。"
        );
        Ok(Self {
            service: format!("io.github.jixiangup.jixue.auth.{provider_id}"),
            binding,
        })
    }
    fn entry(&self) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.binding)
            .map_err(|_| anyhow::anyhow!("系统凭据库不可用；不会回退为明文文件。"))
    }
    pub fn save(&self, session: &Session) -> Result<()> {
        let value =
            serde_json::to_string(session).map_err(|_| anyhow::anyhow!("无法编码授权会话。"))?;
        self.entry()?
            .set_password(&value)
            .map_err(|_| anyhow::anyhow!("无法保存本机授权凭据。"))
    }
    pub fn restore(&self) -> Result<Option<Session>> {
        let value = match self.entry()?.get_password() {
            Ok(value) => value,
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(_) => return Err(anyhow::anyhow!("无法读取本机凭据，请解锁系统凭据库。")),
        };
        serde_json::from_str(&value)
            .map(Some)
            .map_err(|_| anyhow::anyhow!("本机授权凭据无效，请重新授权。"))
    }
    pub fn clear(&self) -> Result<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(anyhow::anyhow!("无法删除本机授权凭据。")),
        }
    }
}
