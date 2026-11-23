//! OAuth capabilities and provider contracts. No identity provider or UI is embedded here.

mod credentials;
mod oauth;
pub use credentials::CredentialStore;
pub use oauth::{AuthorizationAttempt, DeviceGrant, OAuthClient, OAuthConfig};
pub use oauth2::{TokenResponse, basic::BasicTokenResponse};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    subject: String,
    display_name: String,
}

impl Identity {
    pub fn new(subject: String, display_name: String) -> Result<Self> {
        anyhow::ensure!(
            !subject.is_empty() && !display_name.is_empty(),
            "身份提供方返回了空的账号标识。"
        );
        Ok(Self {
            subject,
            display_name,
        })
    }
    pub fn subject(&self) -> &str {
        &self.subject
    }
    pub fn login(&self) -> &str {
        &self.display_name
    }
}

#[derive(Serialize, Deserialize)]
pub struct Session {
    identity: Identity,
    token: BasicTokenResponse,
    expires_at: Option<u64>,
}

impl Session {
    pub fn new(identity: Identity, token: BasicTokenResponse) -> Self {
        let expires_at = token
            .expires_in()
            .map(|duration| now().saturating_add(duration.as_secs()));
        Self {
            identity,
            token,
            expires_at,
        }
    }
    pub fn user(&self) -> &Identity {
        &self.identity
    }
    pub fn token(&self) -> &BasicTokenResponse {
        &self.token
    }
    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|expires| now() >= expires)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

pub enum PollResult {
    Pending,
    SlowDown(Duration),
    Authorized(Session),
}

pub enum DevicePoll {
    Pending,
    SlowDown(Duration),
    Authorized(BasicTokenResponse),
}

/// A statically composed provider adapter. This is not a dynamic plugin ABI.
pub trait DeviceAuthProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn start(&self) -> Result<DeviceGrant>;
    fn poll(&self, grant: &DeviceGrant) -> Result<PollResult>;
    fn save(&self, session: &Session) -> Result<()>;
    fn restore(&self) -> Result<Option<Session>>;
    fn sign_out(&self) -> Result<()>;
    fn management_url(&self) -> Option<&str> {
        None
    }
}
