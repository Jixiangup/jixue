use crate::DevicePoll;
use anyhow::{Context, Result, bail, ensure};
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, CsrfToken, DeviceAuthorizationUrl, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, RefreshToken, Scope, StandardDeviceAuthorizationResponse,
    TokenResponse, TokenUrl,
    basic::{BasicClient, BasicTokenResponse, BasicTokenType},
};
use reqwest::blocking::Client;
use serde::Deserialize;
use std::time::{Duration, Instant};
use url::Url;

type ProtocolClient = BasicClient<
    oauth2::EndpointSet,
    oauth2::EndpointMaybeSet,
    oauth2::EndpointNotSet,
    oauth2::EndpointNotSet,
    oauth2::EndpointSet,
>;

#[derive(Clone)]
pub struct OAuthConfig {
    client_id: String,
    authorization_url: String,
    token_url: String,
    device_url: Option<String>,
    scopes: Vec<String>,
}

impl OAuthConfig {
    pub fn new(client_id: String, authorization_url: String, token_url: String) -> Result<Self> {
        ensure!(
            !client_id.trim().is_empty()
                && client_id.len() <= 1024
                && !client_id.chars().any(char::is_control),
            "OAuth Client ID 无效。"
        );
        secure_url(&authorization_url)?;
        secure_url(&token_url)?;
        Ok(Self {
            client_id,
            authorization_url,
            token_url,
            device_url: None,
            scopes: Vec::new(),
        })
    }
    pub fn with_device_endpoint(mut self, endpoint: String) -> Result<Self> {
        secure_url(&endpoint)?;
        self.device_url = Some(endpoint);
        Ok(self)
    }
    pub fn with_scopes(mut self, scopes: Vec<String>) -> Self {
        self.scopes = scopes;
        self
    }
}

#[derive(Clone)]
pub struct OAuthClient {
    configuration: OAuthConfig,
    http: Client,
}

/// One in-memory authorization attempt; verifier and state are never logged or persisted.
pub struct AuthorizationAttempt {
    url: Url,
    state: CsrfToken,
    verifier: PkceCodeVerifier,
    redirect: Url,
    binding: String,
    created: Instant,
}
impl AuthorizationAttempt {
    pub fn authorization_url(&self) -> &str {
        self.url.as_str()
    }
}

pub struct DeviceGrant {
    response: StandardDeviceAuthorizationResponse,
    binding: String,
    issued: Instant,
}
impl DeviceGrant {
    pub fn user_code(&self) -> &str {
        self.response.user_code().secret()
    }
    pub fn verification_uri(&self) -> &str {
        self.response.verification_uri().as_str()
    }
    pub fn expires_in(&self) -> Duration {
        self.response.expires_in()
    }
    pub fn interval(&self) -> Duration {
        self.response.interval().max(Duration::from_secs(5))
    }
}

impl OAuthClient {
    pub fn new(configuration: OAuthConfig) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("jixue-auth/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("无法创建授权网络客户端")?;
        Ok(Self {
            configuration,
            http,
        })
    }
    fn protocol(&self) -> Result<ProtocolClient> {
        Ok(
            BasicClient::new(ClientId::new(self.configuration.client_id.clone()))
                .set_auth_uri(AuthUrl::new(self.configuration.authorization_url.clone())?)
                .set_token_uri(TokenUrl::new(self.configuration.token_url.clone())?)
                .set_device_authorization_url_option(
                    self.configuration
                        .device_url
                        .clone()
                        .map(DeviceAuthorizationUrl::new)
                        .transpose()?,
                ),
        )
    }
    pub fn credential_binding(&self) -> String {
        serde_json::json!([
            self.configuration.authorization_url,
            self.configuration.token_url,
            self.configuration.client_id
        ])
        .to_string()
    }
    /// Caller opens the external browser and supplies the registered redirect URI.
    pub fn begin_authorization(&self, redirect_uri: &str) -> Result<AuthorizationAttempt> {
        let redirect = secure_url(redirect_uri)?;
        ensure!(redirect.query().is_none(), "回调地址不能带预置查询参数。");
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let client = self
            .protocol()?
            .set_redirect_uri(RedirectUrl::new(redirect_uri.into())?);
        let mut request = client
            .authorize_url(CsrfToken::new_random)
            .set_pkce_challenge(challenge);
        for scope in &self.configuration.scopes {
            request = request.add_scope(Scope::new(scope.clone()));
        }
        let (url, state) = request.url();
        Ok(AuthorizationAttempt {
            url,
            state,
            verifier,
            redirect,
            binding: self.credential_binding(),
            created: Instant::now(),
        })
    }
    /// Consume the attempt so callback validation and code exchange cannot be reused.
    pub fn finish_authorization(
        &self,
        attempt: AuthorizationAttempt,
        callback: &str,
    ) -> Result<BasicTokenResponse> {
        ensure!(
            attempt.binding == self.credential_binding()
                && attempt.created.elapsed() < Duration::from_secs(600),
            "授权请求不匹配或已过期。"
        );
        let callback = Url::parse(callback).context("授权回调地址无效")?;
        let mut target = callback.clone();
        target.set_query(None);
        ensure!(
            callback.fragment().is_none() && target == attempt.redirect,
            "授权回调地址与请求不匹配。"
        );
        let one = |name: &str| -> Result<Option<String>> {
            let values = callback
                .query_pairs()
                .filter(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
                .collect::<Vec<_>>();
            ensure!(values.len() <= 1, "授权回调包含重复参数。");
            Ok(values.into_iter().next())
        };
        let state = one("state")?.context("授权回调缺少 state")?;
        ensure!(
            CsrfToken::new(state) == attempt.state,
            "授权回调 state 校验失败。"
        );
        ensure!(one("error")?.is_none(), "授权被拒绝或未完成。");
        let code = one("code")?
            .filter(|code| !code.is_empty())
            .context("授权回调缺少 code")?;
        let token = self
            .protocol()?
            .set_redirect_uri(RedirectUrl::new(attempt.redirect.to_string())?)
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(attempt.verifier)
            .request(&self.http)
            .map_err(|_| anyhow::anyhow!("授权码交换失败，请重新登录。"))?;
        validate_token(token)
    }
    pub fn refresh(&self, token: &RefreshToken) -> Result<BasicTokenResponse> {
        validate_token(
            self.protocol()?
                .exchange_refresh_token(token)
                .request(&self.http)
                .map_err(|_| anyhow::anyhow!("刷新授权失败，请重新登录。"))?,
        )
    }
    pub fn start_device(&self) -> Result<DeviceGrant> {
        let client = self.protocol()?;
        let mut request = client
            .exchange_device_code()
            .context("此提供方未配置设备授权端点")?;
        for scope in &self.configuration.scopes {
            request = request.add_scope(Scope::new(scope.clone()));
        }
        let response: StandardDeviceAuthorizationResponse = request
            .request(&self.http)
            .map_err(|_| anyhow::anyhow!("无法开始设备授权，请检查网络和提供方配置。"))?;
        secure_url(response.verification_uri().as_str())?;
        ensure!(
            !response.device_code().secret().is_empty()
                && !response.user_code().secret().is_empty()
                && response.expires_in() > Duration::ZERO
                && response.expires_in() <= Duration::from_secs(3600),
            "设备授权响应不完整。"
        );
        Ok(DeviceGrant {
            response,
            binding: self.credential_binding(),
            issued: Instant::now(),
        })
    }
    /// A single polling step; the caller owns cancellable scheduling and backoff.
    pub fn poll_device(&self, grant: &DeviceGrant) -> Result<DevicePoll> {
        ensure!(
            grant.binding == self.credential_binding(),
            "设备授权属于其他客户端。"
        );
        ensure!(
            grant.issued.elapsed() < grant.expires_in(),
            "设备授权已过期，请重试。"
        );
        let response = self
            .http
            .post(&self.configuration.token_url)
            .header("Accept", "application/json")
            .form(&[
                ("client_id", self.configuration.client_id.as_str()),
                ("device_code", grant.response.device_code().secret()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .context("无法查询设备授权结果")?;
        let status = response.status();
        // OAuth token errors commonly use HTTP 400; parse the protocol body before classifying.
        ensure!(
            status.is_success() || status.as_u16() == 400,
            "授权服务请求失败（HTTP {}）。",
            status.as_u16()
        );
        let value: serde_json::Value = response
            .json()
            .map_err(|_| anyhow::anyhow!("授权服务返回了无效响应。"))?;
        ensure!(
            status.is_success() || value.get("error").is_some(),
            "授权服务在失败响应中返回了不一致的令牌。"
        );
        classify_device(value)
    }
}

fn validate_token(token: BasicTokenResponse) -> Result<BasicTokenResponse> {
    ensure!(
        token.token_type() == &BasicTokenType::Bearer && !token.access_token().secret().is_empty(),
        "授权服务未返回有效 Bearer 令牌。"
    );
    Ok(token)
}

#[derive(Deserialize)]
struct DeviceError {
    error: String,
    interval: Option<u64>,
}
fn classify_device(value: serde_json::Value) -> Result<DevicePoll> {
    if value.get("error").is_some() {
        let error: DeviceError =
            serde_json::from_value(value).map_err(|_| anyhow::anyhow!("设备授权错误响应无效。"))?;
        return match error.error.as_str() {
            "authorization_pending" => Ok(DevicePoll::Pending),
            "slow_down" => Ok(DevicePoll::SlowDown(Duration::from_secs(
                error.interval.unwrap_or(0).min(3600),
            ))),
            "access_denied" => bail!("授权已被拒绝，可重新登录。"),
            "expired_token" => bail!("设备授权已过期，请重试。"),
            _ => bail!("设备授权未完成，请检查提供方与客户端配置。"),
        };
    }
    let token = serde_json::from_value(value).map_err(|_| anyhow::anyhow!("授权令牌响应无效。"))?;
    Ok(DevicePoll::Authorized(validate_token(token)?))
}

fn secure_url(value: &str) -> Result<Url> {
    let url = Url::parse(value).context("OAuth 地址无效")?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
    ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && loopback))
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "OAuth 地址必须使用 HTTPS（本机回环地址除外），且不能包含凭据或片段。"
    );
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn server(
        responses: Vec<(u16, serde_json::Value)>,
    ) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let thread = thread::spawn(move || {
            let mut requests = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(5);
            for (status, body) in responses {
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(Instant::now() < deadline, "missing local OAuth request");
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("fixture failed: {error}"),
                    }
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut bytes = Vec::new();
                loop {
                    let mut buffer = [0; 2048];
                    let count = stream.read(&mut buffer).unwrap();
                    assert!(count > 0);
                    bytes.extend_from_slice(&buffer[..count]);
                    assert!(bytes.len() < 16384);
                    if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]);
                        let length = headers
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|value| value.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                requests.push(String::from_utf8(bytes).unwrap());
                let body = body.to_string();
                stream.write_all(format!("HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
            }
            requests
        });
        (address, thread)
    }

    fn client(address: &str) -> OAuthClient {
        OAuthClient::new(
            OAuthConfig::new(
                "fictional-client".into(),
                format!("{address}/authorize"),
                format!("{address}/token"),
            )
            .unwrap()
            .with_device_endpoint(format!("{address}/device"))
            .unwrap()
            .with_scopes(vec!["profile".into()]),
        )
        .unwrap()
    }

    #[test]
    fn pkce_s256_state_and_public_client_exchange_are_used() {
        let (address, server) = server(vec![(
            200,
            serde_json::json!({"access_token":"fixture-token","token_type":"bearer","expires_in":600,"refresh_token":"fixture-refresh"}),
        )]);
        let client = client(&address);
        let attempt = client
            .begin_authorization("http://127.0.0.1:43210/callback")
            .unwrap();
        let query = attempt
            .url
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(query.get("code_challenge_method").unwrap(), "S256");
        assert_eq!(query.get("response_type").unwrap(), "code");
        assert!(!query.contains_key("code_verifier"));
        assert!(!query.get("state").unwrap().is_empty());
        let verifier = attempt.verifier.secret().clone();
        let callback = format!(
            "http://127.0.0.1:43210/callback?code=fixture-code&state={}",
            attempt.state.secret()
        );
        let token = client.finish_authorization(attempt, &callback).unwrap();
        assert_eq!(token.access_token().secret(), "fixture-token");
        let requests = server.join().unwrap();
        let request = requests.first().unwrap();
        assert!(request.contains("code_verifier="));
        assert!(request.contains(&verifier));
        assert!(request.contains("grant_type=authorization_code"));
        assert!(!request.contains("client_secret"));
    }

    #[test]
    fn invalid_state_duplicate_state_wrong_redirect_and_expiry_stop_before_http() {
        let client = client("https://identity.example");
        for kind in [
            "wrong-state",
            "duplicate-state",
            "wrong-path",
            "fragment",
            "expired",
            "other-client",
        ] {
            let mut attempt = client
                .begin_authorization("http://127.0.0.1:43210/callback")
                .unwrap();
            let state = attempt.state.secret().clone();
            let callback = match kind {
                "wrong-state" => "http://127.0.0.1:43210/callback?code=fixture&state=wrong".into(),
                "duplicate-state" => format!(
                    "http://127.0.0.1:43210/callback?code=fixture&state={state}&state={state}"
                ),
                "wrong-path" => format!("http://127.0.0.1:43210/other?code=fixture&state={state}"),
                "fragment" => {
                    format!("http://127.0.0.1:43210/callback?code=fixture&state={state}#unexpected")
                }
                "expired" => {
                    attempt.created = Instant::now() - Duration::from_secs(601);
                    format!("http://127.0.0.1:43210/callback?code=fixture&state={state}")
                }
                _ => {
                    attempt.binding = "other-client".into();
                    format!("http://127.0.0.1:43210/callback?code=fixture&state={state}")
                }
            };
            assert!(
                client.finish_authorization(attempt, &callback).is_err(),
                "{kind}"
            );
        }
    }

    #[test]
    fn device_flow_accepts_standard_http_400_pending_and_backoff() {
        let (address, server) = server(vec![
            (
                200,
                serde_json::json!({"device_code":"fixture-device","user_code":"ABCD-EFGH","verification_uri":"https://identity.example/activate","expires_in":600}),
            ),
            (400, serde_json::json!({"error":"authorization_pending"})),
            (400, serde_json::json!({"error":"slow_down","interval":12})),
            (
                200,
                serde_json::json!({"access_token":"fixture-token","token_type":"bearer"}),
            ),
        ]);
        let client = client(&address);
        let grant = client.start_device().unwrap();
        assert_eq!(grant.interval(), Duration::from_secs(5));
        assert_eq!(
            grant.verification_uri(),
            "https://identity.example/activate"
        );
        assert!(matches!(
            client.poll_device(&grant).unwrap(),
            DevicePoll::Pending
        ));
        assert!(
            matches!(client.poll_device(&grant).unwrap(), DevicePoll::SlowDown(value) if value == Duration::from_secs(12))
        );
        assert!(matches!(
            client.poll_device(&grant).unwrap(),
            DevicePoll::Authorized(_)
        ));
        let requests = server.join().unwrap();
        assert!(requests.first().unwrap().contains("scope=profile"));
        assert!(
            requests
                .get(1)
                .unwrap()
                .contains("device_code=fixture-device")
        );
        assert!(
            requests
                .iter()
                .all(|request| !request.contains("client_secret"))
        );
    }

    #[test]
    fn refresh_uses_the_standard_refresh_grant() {
        let (address, server) = server(vec![(
            200,
            serde_json::json!({"access_token":"refreshed-token","token_type":"bearer"}),
        )]);
        assert_eq!(
            client(&address)
                .refresh(&RefreshToken::new("fictional-refresh".into()))
                .unwrap()
                .access_token()
                .secret(),
            "refreshed-token"
        );
        let requests = server.join().unwrap();
        assert!(
            requests
                .first()
                .unwrap()
                .contains("grant_type=refresh_token")
        );
    }

    #[test]
    fn unsafe_endpoints_and_invalid_tokens_are_refused() {
        for url in [
            "http://identity.example/token",
            "https://user:password@identity.example/token",
            "https://identity.example/token#secret",
            "file:///tmp/token",
        ] {
            assert!(
                OAuthConfig::new(
                    "fixture".into(),
                    "https://identity.example/authorize".into(),
                    url.into()
                )
                .is_err()
            );
        }
        for value in [
            serde_json::json!({}),
            serde_json::json!({"token_type":"bearer","access_token":""}),
            serde_json::json!({"token_type":"mac","access_token":"fixture"}),
            serde_json::json!({"error":"access_denied"}),
            serde_json::json!({"error":"expired_token"}),
        ] {
            assert!(classify_device(value).is_err());
        }
    }
}
