//! GitHub provider adapter, statically composed until the host's plugin model is defined.

use anyhow::{Context, Result, ensure};
use auth::{
    CredentialStore, DeviceAuthProvider, DeviceGrant, DevicePoll, Identity, OAuthClient,
    OAuthConfig, PollResult, Session, TokenResponse,
};
use reqwest::blocking::Client;
use serde::Deserialize;
use std::time::Duration;

pub struct GitHubProvider {
    oauth: OAuthClient,
    http: Client,
}

#[derive(Deserialize)]
struct GitHubUser {
    id: u64,
    login: String,
}

impl GitHubProvider {
    pub fn new(client_id: String) -> Result<Self> {
        let configuration = OAuthConfig::new(
            client_id,
            "https://github.com/login/oauth/authorize".into(),
            "https://github.com/login/oauth/access_token".into(),
        )?
        .with_device_endpoint("https://github.com/login/device/code".into())?;
        Ok(Self {
            oauth: OAuthClient::new(configuration)?,
            http: Client::builder()
                .timeout(Duration::from_secs(20))
                .connect_timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("jixue/", env!("CARGO_PKG_VERSION")))
                .build()
                .context("无法创建 GitHub 客户端")?,
        })
    }
    fn identity(&self, access_token: &str) -> Result<Identity> {
        let response = self
            .http
            .get("https://api.github.com/user")
            .bearer_auth(access_token)
            .header("Accept", "application/vnd.github+json")
            .send()
            .context("无法读取 GitHub 账号")?;
        ensure!(
            response.status().is_success(),
            "GitHub 账号查询失败，请重新授权。"
        );
        let user: GitHubUser = response
            .json()
            .map_err(|_| anyhow::anyhow!("GitHub 账号响应无效。"))?;
        ensure!(user.id > 0, "GitHub 返回了无效账号标识。");
        Identity::new(user.id.to_string(), user.login)
    }
    fn store(&self) -> Result<CredentialStore> {
        CredentialStore::new(self.id(), self.oauth.credential_binding())
    }
}

impl DeviceAuthProvider for GitHubProvider {
    fn id(&self) -> &str {
        "github"
    }
    fn display_name(&self) -> &str {
        "GitHub"
    }
    fn start(&self) -> Result<DeviceGrant> {
        let grant = self.oauth.start_device()?;
        ensure!(
            grant.verification_uri() == "https://github.com/login/device",
            "GitHub 返回了非预期验证地址。"
        );
        Ok(grant)
    }
    fn poll(&self, grant: &DeviceGrant) -> Result<PollResult> {
        match self.oauth.poll_device(grant)? {
            DevicePoll::Pending => Ok(PollResult::Pending),
            DevicePoll::SlowDown(interval) => Ok(PollResult::SlowDown(interval)),
            DevicePoll::Authorized(token) => {
                let identity = self.identity(token.access_token().secret())?;
                Ok(PollResult::Authorized(Session::new(identity, token)))
            }
        }
    }
    fn save(&self, session: &Session) -> Result<()> {
        self.store()?.save(session)
    }
    fn restore(&self) -> Result<Option<Session>> {
        match self.store()?.restore()? {
            None => Ok(None),
            Some(session) => {
                ensure!(!session.is_expired(), "GitHub 授权已过期，请重新登录。");
                let identity = self.identity(session.token().access_token().secret())?;
                ensure!(
                    identity.subject() == session.user().subject(),
                    "保存的账号与当前授权不匹配。"
                );
                Ok(Some(session))
            }
        }
    }
    fn sign_out(&self) -> Result<()> {
        self.store()?.clear()
    }
    fn management_url(&self) -> Option<&str> {
        Some("https://github.com/settings/applications")
    }
}
