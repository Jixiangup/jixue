use std::path::PathBuf;

use anyhow::{Context as _, Result};
use fs2::FileExt;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, TitleBar,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle, Global,
    InteractiveElement, IntoElement, ParentElement, Render, Styled, Subscription, TestSupportExt,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, rems, size,
};
use settings::{AccountEvent, AccountView, RuntimeConfig, SettingsView};

use crate::app::{AppShell, OpenSettings};

gpui_kit::actions!(windows, [CloseAuxiliaryWindow]);

pub(crate) fn acquire_instance_lock(configuration: &RuntimeConfig) -> Result<std::fs::File> {
    let path = configuration.instance_lock_path();
    std::fs::create_dir_all(path.parent().context("配置目录无效")?)
        .context("无法创建应用配置目录")?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .context("无法打开单实例锁")?;
    file.try_lock_exclusive()
        .context("积雪已经在运行，或应用目录无法锁定。请使用已打开的窗口。")?;
    Ok(file)
}

pub(crate) struct Windows {
    configuration: RuntimeConfig,
    clone_root: Option<PathBuf>,
    pub(crate) account: Entity<AccountView>,
    pub(crate) welcome: Option<AnyWindowHandle>,
    pub(crate) main: Option<AnyWindowHandle>,
    pub(crate) settings: Option<AnyWindowHandle>,
}

impl Global for Windows {}

pub(crate) fn initialize(configuration: RuntimeConfig, clone_root: Option<PathBuf>, cx: &mut App) {
    if cx.has_global::<Windows>() {
        return;
    }
    let account = cx.new(|_| AccountView::new(&configuration));
    cx.set_global(Windows {
        configuration,
        clone_root,
        account,
        welcome: None,
        main: None,
        settings: None,
    });
    cx.on_window_closed(|cx, id| {
        let registry = cx.global_mut::<Windows>();
        let main_closed = registry.main.is_some_and(|handle| handle.window_id() == id);
        if main_closed {
            registry.main = None;
        }
        if registry
            .welcome
            .is_some_and(|handle| handle.window_id() == id)
        {
            registry.welcome = None;
        }
        if registry
            .settings
            .is_some_and(|handle| handle.window_id() == id)
        {
            registry.settings = None;
        }
        if main_closed {
            cx.quit();
        }
    })
    .detach();
}

fn options(title: &str, width: f32, height: f32, minimum: (f32, f32), cx: &App) -> WindowOptions {
    // These are OS window bounds; content uses the theme's relative scale.
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..TitleBar::title_bar_options()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        ))),
        window_min_size: Some(size(px(minimum.0), px(minimum.1))),
        ..TitleBar::window_options()
    }
}

pub(crate) fn open_welcome(cx: &mut App) -> Result<AnyWindowHandle> {
    if let Some(handle) = cx.global::<Windows>().welcome
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return Ok(handle);
    }
    let account = cx.global::<Windows>().account.clone();
    account.update(cx, |account, cx| account.set_compact(true, cx));
    let (handle, _) = gpui_kit::open_window(
        options("积雪", 440., 500., (400., 460.), cx),
        cx,
        |window, cx| cx.new(|cx| WelcomeWindow::new(account, window, cx)),
    )?;
    cx.global_mut::<Windows>().welcome = Some(handle);
    Ok(handle)
}

pub(crate) fn open_main(cx: &mut App) -> Result<AnyWindowHandle> {
    if let Some(handle) = cx.global::<Windows>().main
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return Ok(handle);
    }
    let registry = cx.global::<Windows>();
    let configuration = registry.configuration.clone();
    let clone_root = registry.clone_root.clone();
    let (handle, _) = gpui_kit::open_window(
        options("积雪", 1080., 720., (900., 600.), cx),
        cx,
        |window, cx| cx.new(|cx| AppShell::new(clone_root, configuration, window, cx)),
    )?;
    cx.global_mut::<Windows>().main = Some(handle);
    Ok(handle)
}

pub(crate) fn open_settings(cx: &mut App) -> Result<AnyWindowHandle> {
    if let Some(handle) = cx.global::<Windows>().settings
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return Ok(handle);
    }
    let registry = cx.global::<Windows>();
    let configuration = registry.configuration.clone();
    let account = registry.account.clone();
    account.update(cx, |account, cx| account.set_compact(false, cx));
    let (handle, _) = gpui_kit::open_window(
        options("积雪设置", 800., 620., (660., 500.), cx),
        cx,
        |window, cx| cx.new(|cx| SettingsWindow::new(configuration, account, window, cx)),
    )?;
    cx.global_mut::<Windows>().settings = Some(handle);
    Ok(handle)
}

struct WelcomeWindow {
    account: Entity<AccountView>,
    error: Option<String>,
    focus_handle: FocusHandle,
    _account_subscription: Subscription,
    _signed_in_subscription: Subscription,
}

impl WelcomeWindow {
    fn new(account: Entity<AccountView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let observed = cx.observe(&account, |_, _, cx| cx.notify());
        let signed_in =
            cx.subscribe_in(&account, window, |view, _, _: &AccountEvent, window, cx| {
                view.enter_main(window, cx);
            });
        let configuration = cx.global::<Windows>().configuration.clone();
        let error = settings::apply_saved_appearance(&configuration, window, cx)
            .err()
            .map(|error| format!("{error:#}"));
        let close_account = account.clone();
        window.on_window_should_close(cx, move |_, cx| {
            if !close_account.read(cx).can_leave() {
                return false;
            }
            close_account.update(cx, |account, cx| account.cancel_pending(cx));
            true
        });
        Self {
            account,
            error,
            focus_handle,
            _account_subscription: observed,
            _signed_in_subscription: signed_in,
        }
    }

    fn enter_main(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.account.read(cx).can_leave() {
            return;
        }
        self.account
            .update(cx, |account, cx| account.cancel_pending(cx));
        match open_main(cx) {
            Ok(_) => window.remove_window(),
            Err(error) => {
                self.error = Some(format!("无法打开工具箱：{error:#}"));
                cx.notify();
            }
        }
    }
}

impl Render for WelcomeWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("welcome-window")
            .test_support()
            .track_focus(&self.focus_handle)
            .key_context("WelcomeWindow")
            .on_action(cx.listener(|view, _: &CloseAuxiliaryWindow, window, cx| {
                if view.account.read(cx).can_leave() {
                    view.account
                        .update(cx, |account, cx| account.cancel_pending(cx));
                    window.remove_window();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(ui::window_title_bar("welcome-toolbar", "积雪"))
            .child(
                div()
                    .id("welcome-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .min_h_full()
                            .p_6()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(rems(20.))
                                    .text_center()
                                    .flex()
                                    .flex_col()
                                    .gap_6()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .size_12()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(cx.theme().radius)
                                                    .bg(cx.theme().muted)
                                                    .child(Icon::new(IconName::Asterisk).size_6()),
                                            )
                                            .child(
                                                div()
                                                    .text_2xl()
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .child("积雪"),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("让日常小事，顺手一些。"),
                                            ),
                                    )
                                    .child(self.account.clone())
                                    .child(
                                        Button::new("skip-login")
                                            .ghost()
                                            .w_full()
                                            .label("先在本地使用")
                                            .disabled(!self.account.read(cx).can_leave())
                                            .on_click(cx.listener(|view, _, window, cx| {
                                                view.enter_main(window, cx)
                                            })),
                                    )
                                    .children(
                                        self.error
                                            .as_ref()
                                            .map(|error| div().text_sm().child(error.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("无需账号也能使用全部本地工具"),
                                    ),
                            ),
                    ),
            )
    }
}

struct SettingsWindow {
    account: Entity<AccountView>,
    view: Entity<SettingsView>,
}

impl SettingsWindow {
    fn new(
        configuration: RuntimeConfig,
        account: Entity<AccountView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view =
            cx.new(|cx| SettingsView::with_account(configuration, account.clone(), window, cx));
        view.update(cx, |view, cx| view.activate(window, cx));
        let closing_account = account.clone();
        window.on_window_should_close(cx, move |_, cx| {
            if !closing_account.read(cx).can_leave() {
                return false;
            }
            closing_account.update(cx, |account, cx| account.cancel_pending(cx));
            true
        });
        Self { account, view }
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-window")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .key_context("SettingsWindow")
            .on_action(|_: &OpenSettings, window, _| window.activate_window())
            .on_action(cx.listener(|view, _: &CloseAuxiliaryWindow, window, cx| {
                if view.account.read(cx).can_leave() {
                    view.account
                        .update(cx, |account, cx| account.cancel_pending(cx));
                    window.remove_window();
                }
            }))
            .child(ui::window_title_bar("settings-window-toolbar", "设置"))
            .child(div().flex_1().min_h_0().child(self.view.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, test::TestWindowExt};

    fn setup(cx: &mut TestAppContext, directory: &std::path::Path) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            initialize(
                RuntimeConfig::new(directory.join("preferences.json"), None),
                Some(directory.join("clones")),
                cx,
            );
        });
    }

    #[test]
    fn second_gui_instance_cannot_acquire_the_same_configuration_lock() {
        let directory = tempfile::tempdir().unwrap();
        let configuration = RuntimeConfig::new(directory.path().join("preferences.json"), None);
        let guard = acquire_instance_lock(&configuration).unwrap();
        assert!(acquire_instance_lock(&configuration).is_err());
        drop(guard);
        assert!(acquire_instance_lock(&configuration).is_ok());
    }

    #[gpui_kit::test]
    fn skipping_welcome_opens_a_larger_main_window_without_starting_login(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        setup(cx, directory.path());
        let welcome = cx.update(|cx| open_welcome(cx).unwrap());
        cx.update_window(welcome, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.viewport_size(), size(px(440.), px(500.)));
            assert_eq!(window.find("auth-sign-in").disabled(), Some(true));
            assert!(window.find("skip-login").visible());
            for mode in [
                gpui_kit::component::ThemeMode::Light,
                gpui_kit::component::ThemeMode::Dark,
            ] {
                gpui_kit::component::Theme::change(mode, None, cx);
                gpui_kit::component::Theme::update(cx, |theme| theme.font_size = px(18.));
                window.render_frame(cx);
                let bounds = window.find("welcome-window").bounds();
                for id in ["skip-login", "auth-sign-in"] {
                    let control = window.find(id);
                    assert!(control.visible());
                    assert!(control.bounds().right() <= bounds.right());
                    assert!(control.bounds().bottom() <= bounds.bottom());
                }
                let login = window.find("auth-sign-in").bounds();
                let skip = window.find("skip-login").bounds();
                assert_eq!(login.left(), skip.left());
                assert_eq!(login.right(), skip.right());
                assert!(skip.top() >= login.bottom());
                assert!(window.try_find("auth-restore").is_none());
                assert!(window.try_find("auth-sign-out").is_none());
            }
            window.click("skip-login", cx);
        })
        .unwrap();
        cx.run_until_parked();
        let main = cx.update(|cx| {
            let registry = cx.global::<Windows>();
            assert!(registry.welcome.is_none());
            assert!(registry.account.read(cx).login().is_none());
            assert_eq!(cx.windows().len(), 1);
            registry.main.unwrap()
        });
        cx.update_window(main, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.viewport_size(), size(px(1080.), px(720.)));
            assert!(window.find("account-menu").visible());
            assert!(window.find("open-app-clone").visible());
        })
        .unwrap();
        assert!(!directory.path().join("preferences.json").exists());
    }

    #[gpui_kit::test]
    fn successful_authorization_event_enters_main_and_settings_can_reopen(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        setup(cx, directory.path());
        cx.update(|cx| {
            open_welcome(cx).unwrap();
            let account = cx.global::<Windows>().account.clone();
            account.update(cx, |_, cx| cx.emit(AccountEvent::SignedIn));
        });
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(cx.global::<Windows>().main.is_some());
            assert!(cx.global::<Windows>().welcome.is_none());
        });
        let first = cx.update(|cx| open_settings(cx).unwrap());
        cx.update(|cx| assert_eq!(open_settings(cx).unwrap(), first));
        cx.update_window(first, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        let second = cx.update(|cx| open_settings(cx).unwrap());
        assert_ne!(first.window_id(), second.window_id());
        cx.update_window(second, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("application-settings").visible());
        })
        .unwrap();
        cx.update(|cx| assert_eq!(cx.windows().len(), 2));
    }
}
