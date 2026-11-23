//! Shared provider-neutral account presentation for the welcome and settings windows.

use crate::RuntimeConfig;
use auth::{DeviceAuthProvider, Identity, PollResult};
use gpui_kit::component::{
    ActiveTheme, Disableable, IconName, Sizable,
    button::{Button, ButtonVariants},
};
use gpui_kit::{
    Context, EventEmitter, InteractiveElement, IntoElement, ParentElement, Render, Styled, Task,
    TestSupportExt, Window, div,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Emitted after authorization and native credential persistence both succeed.
pub enum AccountEvent {
    SignedIn,
}

pub struct AccountView {
    compact: bool,
    provider: Option<Arc<dyn DeviceAuthProvider>>,
    message: Option<String>,
    account: Option<Identity>,
    verification: Option<(String, String)>,
    busy: bool,
    cancellable: bool,
    _task: Option<Task<()>>,
}

impl EventEmitter<AccountEvent> for AccountView {}

impl AccountView {
    pub fn new(configuration: &RuntimeConfig) -> Self {
        Self {
            compact: false,
            provider: configuration.provider.clone(),
            message: None,
            account: None,
            verification: None,
            busy: false,
            cancellable: false,
            _task: None,
        }
    }

    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        self.compact = compact;
        cx.notify();
    }

    pub fn login(&self) -> Option<&str> {
        self.account.as_ref().map(Identity::login)
    }

    /// Avoid dropping the only observer while native credential storage is committing.
    pub fn can_leave(&self) -> bool {
        !self.busy || self.cancellable
    }

    pub fn cancel_pending(&mut self, cx: &mut Context<Self>) {
        if self.cancellable {
            self.cancel_login(cx);
        }
    }
    fn client(&self) -> anyhow::Result<Arc<dyn DeviceAuthProvider>> {
        self.provider
            .clone()
            .ok_or_else(|| anyhow::anyhow!("登录服务尚未配置，可先在本地使用。"))
    }

    fn cancel_login(&mut self, cx: &mut Context<Self>) {
        if !self.cancellable {
            return;
        }
        self._task = None;
        self.busy = false;
        self.cancellable = false;
        self.verification = None;
        self.message = Some("已取消本次登录；没有保存访问令牌。".into());
        cx.notify();
    }

    fn start_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => {
                self.message = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        self.busy = true;
        self.cancellable = true;
        self.message = Some("正在准备授权…".into());
        let request = cx.background_executor().spawn({
            let client = client.clone();
            async move { client.start().map(Arc::new) }
        });
        self._task = Some(cx.spawn_in(window, async move |view, cx| {
            let grant = match request.await {
                Ok(grant) => grant,
                Err(error) => {
                    if let Err(error) =
                        view.update_in(cx, |view, _, cx| view.fail(format!("{error:#}"), cx))
                    {
                        eprintln!("Sign-in view closed: {error}");
                    }
                    return;
                }
            };
            let deadline = Instant::now() + grant.expires_in();
            if let Err(error) = view.update_in(cx, |view, _, cx| {
                view.verification =
                    Some((grant.user_code().into(), grant.verification_uri().into()));
                view.message = Some("请在浏览器中完成授权。".into());
                cx.notify();
            }) {
                eprintln!("Sign-in view closed: {error}");
                return;
            }
            let mut interval = grant.interval();
            loop {
                cx.background_executor()
                    .timer(interval.min(deadline.saturating_duration_since(Instant::now())))
                    .await;
                if Instant::now() >= deadline {
                    if let Err(error) = view.update_in(cx, |view, _, cx| {
                        view.fail("设备验证码已过期，请重新登录。".into(), cx)
                    }) {
                        eprintln!("Sign-in view closed: {error}");
                    }
                    return;
                }
                let result = cx
                    .background_executor()
                    .spawn({
                        let client = client.clone();
                        let grant = grant.clone();
                        async move { client.poll(&grant) }
                    })
                    .await;
                match result {
                    Ok(PollResult::Pending) => {}
                    Ok(PollResult::SlowDown(required)) => {
                        interval = required.max(interval.saturating_add(Duration::from_secs(5)))
                    }
                    Ok(PollResult::Authorized(session)) => {
                        if let Err(error) = view.update_in(cx, |view, _, cx| {
                            view.cancellable = false;
                            view.verification = None;
                            view.message = Some("正在保存到系统凭据库…".into());
                            cx.notify();
                        }) {
                            eprintln!("Sign-in view closed: {error}");
                            return;
                        }
                        let result = cx
                            .background_executor()
                            .spawn({
                                let client = client.clone();
                                async move {
                                    client.save(&session)?;
                                    Ok::<_, anyhow::Error>(session.user().clone())
                                }
                            })
                            .await;
                        if let Err(error) = view.update_in(cx, |view, _, cx| match result {
                            Ok(user) => {
                                view.account = Some(user);
                                view.busy = false;
                                view.message = None;
                                cx.emit(AccountEvent::SignedIn);
                                cx.notify();
                            }
                            Err(error) => view.fail(format!("{error:#}"), cx),
                        }) {
                            eprintln!("Sign-in view closed: {error}");
                        }
                        return;
                    }
                    Err(error) => {
                        if let Err(error) =
                            view.update_in(cx, |view, _, cx| view.fail(format!("{error:#}"), cx))
                        {
                            eprintln!("Sign-in view closed: {error}");
                        }
                        return;
                    }
                }
            }
        }));
        cx.notify();
    }

    fn account_operation(&mut self, sign_out: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => {
                self.message = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        self.busy = true;
        self.message = Some(
            if sign_out {
                "正在删除本机登录凭据…"
            } else {
                "正在检查已保存的登录…"
            }
            .into(),
        );
        let task = cx.background_executor().spawn(async move {
            if sign_out {
                client.sign_out()?;
                Ok(None)
            } else {
                client
                    .restore()
                    .map(|session| session.map(|session| session.user().clone()))
            }
        });
        self._task = Some(cx.spawn_in(window, async move |view, cx| {
            let result = task.await;
            if let Err(error) = view.update_in(cx, |view, _, cx| match result {
                Ok(user) => {
                    view.account = user;
                    view.busy = false;
                    view.message = if sign_out {
                        Some("已删除本机凭据；如需撤销 服务端授权，请打开“管理授权”。".into())
                    } else if view.account.is_none() {
                        Some("本机没有保存的登录，请重新授权。".into())
                    } else {
                        None
                    };
                    if view.account.is_some() {
                        cx.emit(AccountEvent::SignedIn);
                    }
                    cx.notify();
                }
                Err(error) => view.fail(format!("{error:#}"), cx),
            }) {
                eprintln!("Account operation view closed: {error}");
            }
        }));
        cx.notify();
    }

    fn fail(&mut self, message: String, cx: &mut Context<Self>) {
        self.busy = false;
        self.cancellable = false;
        self.verification = None;
        self.message = Some(message);
        cx.notify();
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("welcome-authentication")
            .test_support()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Button::new("auth-sign-in")
                    .w_full()
                    .large()
                    .icon(IconName::User)
                    .label(if self.busy {
                        "正在连接…".to_owned()
                    } else {
                        format!(
                            "使用 {} 继续",
                            self.provider
                                .as_ref()
                                .map_or("账号", |provider| provider.display_name())
                        )
                    })
                    .loading(self.busy && self.verification.is_none())
                    .disabled(self.provider.is_none() || self.busy)
                    .on_click(cx.listener(|view, _, window, cx| view.start_login(window, cx))),
            )
            .children(self.verification.as_ref().map(|(code, verification_uri)| {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("在浏览器中输入设备码"),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(code.clone()),
                    )
                    .child(
                        Button::new("auth-open-verification")
                            .label("打开验证页面…")
                            .on_click({
                                let verification_uri = verification_uri.clone();
                                move |_, _, cx| cx.open_url(&verification_uri)
                            }),
                    )
            }))
            .children(
                self.message
                    .as_ref()
                    .filter(|_| self.verification.is_none())
                    .map(|message| {
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(message.clone())
                    }),
            )
            .children(self.provider.is_none().then(|| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("登录暂不可用，可以先在本地使用。")
            }))
            .children(self.cancellable.then(|| {
                Button::new("auth-cancel")
                    .ghost()
                    .label("取消登录")
                    .on_click(cx.listener(|view, _, _, cx| view.cancel_login(cx)))
            }))
    }

    fn render_content(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let configured = self.provider.is_some();
        let provider_name = self
            .provider
            .as_ref()
            .map_or("账号", |provider| provider.display_name());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.message.as_ref().map(|message| {
                div()
                    .id("account-feedback")
                    .test_support()
                    .text_sm()
                    .child(message.clone())
            }))
            .child(
                div().text_sm().child(
                    self.account
                        .as_ref()
                        .map(|user| format!("已登录 @{}", user.login()))
                        .unwrap_or_else(|| "尚未登录".into()),
                ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(if configured {
                        "登录凭据仅存入系统钥匙串／凭据库。设置同步尚未实现，不会上传配置。"
                    } else {
                        "登录服务尚未配置，你仍可使用本地工具。"
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("auth-sign-in")
                            .label(format!("使用 {provider_name} 登录…"))
                            .disabled(!configured || self.busy || self.account.is_some())
                            .on_click(
                                cx.listener(|view, _, window, cx| view.start_login(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("auth-restore")
                            .label("恢复本机登录")
                            .disabled(!configured || self.busy || self.account.is_some())
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.account_operation(false, window, cx)
                            })),
                    )
                    .children((!self.compact).then(|| {
                        Button::new("auth-sign-out")
                            .label("退出本机登录")
                            .disabled(!configured || self.busy)
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.account_operation(true, window, cx)
                            }))
                    })),
            )
            .children(self.verification.as_ref().map(|(code, verification_uri)| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().child(format!("设备码：{code}")))
                    .child(
                        Button::new("auth-open-verification")
                            .label("打开授权验证页面…")
                            .on_click({
                                let verification_uri = verification_uri.clone();
                                move |_, _, cx| cx.open_url(&verification_uri)
                            }),
                    )
            }))
            .children(self.cancellable.then(|| {
                Button::new("auth-cancel")
                    .label("取消登录")
                    .on_click(cx.listener(|view, _, _, cx| view.cancel_login(cx)))
            }))
            .children(
                self.provider
                    .as_ref()
                    .and_then(|provider| provider.management_url())
                    .filter(|_| !self.compact)
                    .map(|url| {
                        let url = url.to_owned();
                        Button::new("auth-manage-access")
                            .label("管理授权…")
                            .on_click(move |_, _, cx| cx.open_url(&url))
                    }),
            )
    }
}

impl Render for AccountView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.compact {
            self.render_welcome(cx).into_any_element()
        } else {
            self.render_content(cx).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{AppContext, TestAppContext, WindowOptions, test::TestWindowExt};

    #[gpui_kit::test]
    fn missing_client_id_disables_sign_in(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let directory = tempfile::tempdir().unwrap();
        let configuration = RuntimeConfig::new(directory.path().join("preferences.json"), None);
        let (handle, account) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| AccountView::new(&configuration))
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("auth-sign-in").disabled(), Some(true));
            window.click("auth-sign-in", cx);
            assert!(!account.read(cx).busy);
            assert!(account.read(cx).login().is_none());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn cancelling_pending_login_discards_device_details(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let directory = tempfile::tempdir().unwrap();
        let configuration = RuntimeConfig::new(directory.path().join("preferences.json"), None);
        let (handle, account) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| AccountView::new(&configuration))
            })
            .unwrap()
        });
        cx.update(|cx| {
            account.update(cx, |view, cx| {
                view.busy = true;
                view.cancellable = true;
                view.verification =
                    Some(("ABCD-EFGH".into(), "https://github.com/login/device".into()));
                cx.notify();
            })
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("auth-cancel", cx);
            let view = account.read(cx);
            assert!(view.can_leave());
            assert!(!view.busy);
            assert!(view.verification.is_none());
            assert!(view.login().is_none());
        })
        .unwrap();
    }

    struct ExampleProvider;
    impl DeviceAuthProvider for ExampleProvider {
        fn id(&self) -> &str {
            "example"
        }
        fn display_name(&self) -> &str {
            "Example ID"
        }
        fn start(&self) -> anyhow::Result<auth::DeviceGrant> {
            anyhow::bail!("fixture service offline")
        }
        fn poll(&self, _: &auth::DeviceGrant) -> anyhow::Result<PollResult> {
            anyhow::bail!("fixture must not poll")
        }
        fn save(&self, _: &auth::Session) -> anyhow::Result<()> {
            anyhow::bail!("fixture must not save")
        }
        fn restore(&self) -> anyhow::Result<Option<auth::Session>> {
            Ok(None)
        }
        fn sign_out(&self) -> anyhow::Result<()> {
            Ok(())
        }
    }

    #[gpui_kit::test]
    fn welcome_uses_an_injected_provider_without_github_or_management_actions(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let directory = tempfile::tempdir().unwrap();
        let configuration = RuntimeConfig::new(
            directory.path().join("preferences.json"),
            Some(Arc::new(ExampleProvider)),
        );
        let (handle, account) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| {
                    let mut view = AccountView::new(&configuration);
                    view.set_compact(true, cx);
                    view
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("auth-sign-in").label(),
                Some("使用 Example ID 继续")
            );
            assert_ne!(window.find("auth-sign-in").disabled(), Some(true));
            assert!(window.try_find("auth-restore").is_none());
            assert!(window.try_find("auth-sign-out").is_none());
            assert!(window.try_find("auth-manage-access").is_none());
            window.click("auth-sign-in", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            let account = account.read(cx);
            assert!(!account.busy);
            assert!(
                account
                    .message
                    .as_deref()
                    .is_some_and(|message| message.contains("fixture service offline"))
            );
            assert!(account.login().is_none());
        });
    }

    #[gpui_kit::test]
    fn welcome_pending_state_has_verification_and_cancel_without_management(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let directory = tempfile::tempdir().unwrap();
        let configuration = RuntimeConfig::new(
            directory.path().join("preferences.json"),
            Some(Arc::new(ExampleProvider)),
        );
        let (handle, account) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|cx| {
                    let mut view = AccountView::new(&configuration);
                    view.compact = true;
                    view.busy = true;
                    view.cancellable = true;
                    view.verification = Some((
                        "ABCD-EFGH".into(),
                        "https://identity.example/activate".into(),
                    ));
                    cx.notify();
                    view
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("auth-sign-in").disabled(), Some(true));
            assert!(window.find("auth-open-verification").visible());
            assert!(window.try_find("auth-manage-access").is_none());
            assert!(window.try_find("auth-restore").is_none());
            window.click("auth-cancel", cx);
            assert!(account.read(cx).verification.is_none());
            assert!(!account.read(cx).busy);
            assert!(account.read(cx).can_leave());
        })
        .unwrap();
    }
}
