//! Application settings retain appearance preferences and provider-neutral sign-in state.

mod account;
mod preferences;
pub use account::{AccountEvent, AccountView};
pub use preferences::RuntimeConfig;

use gpui_kit::component::{
    Theme, ThemeMode,
    alert::Alert,
    radio::{Radio, RadioGroup},
    setting::{SettingGroup, SettingItem, SettingPage, Settings},
};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Subscription, TestSupportExt, Window, div,
};
use preferences::{Appearance, Preferences};

pub struct SettingsView {
    configuration: RuntimeConfig,
    preferences: Preferences,
    configuration_error: Option<String>,
    message: Option<String>,
    account: Entity<AccountView>,
    focus_handle: FocusHandle,
    _appearance_subscription: Subscription,
    _account_subscription: Subscription,
}

impl SettingsView {
    pub fn new(configuration: RuntimeConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let account = cx.new(|_| AccountView::new(&configuration));
        Self::with_account(configuration, account, window, cx)
    }

    pub fn with_account(
        configuration: RuntimeConfig,
        account: Entity<AccountView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (preferences, configuration_error) =
            match Preferences::load(&configuration.preferences_path) {
                Ok(preferences) => (preferences, None),
                Err(error) => (Preferences::default(), Some(format!("{error:#}"))),
            };
        let subscription = cx.observe_window_appearance(window, |view, window, cx| {
            if view.preferences.appearance == Appearance::System {
                Theme::change(window.appearance(), Some(window), cx);
            }
        });
        let account_subscription = cx.observe(&account, |_, _, cx| cx.notify());
        let view = Self {
            configuration,
            preferences,
            configuration_error,
            message: None,
            account,
            focus_handle: cx.focus_handle(),
            _appearance_subscription: subscription,
            _account_subscription: account_subscription,
        };
        apply_appearance(view.preferences.appearance, window, cx);
        view
    }

    pub fn activate(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    fn set_appearance(
        &mut self,
        appearance: Appearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.configuration_error.is_some() {
            return;
        }
        let preferences = Preferences { appearance };
        match preferences.save(&self.configuration.preferences_path) {
            Ok(()) => {
                self.preferences = preferences;
                self.message = None;
                apply_appearance(appearance, window, cx);
            }
            Err(error) => self.message = Some(format!("{error:#}")),
        }
        cx.notify();
    }

    fn render_appearance(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = match self.preferences.appearance {
            Appearance::System => 0,
            Appearance::Light => 1,
            Appearance::Dark => 2,
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .child("选择工具箱的外观，立即生效并保存在本机。"),
            )
            .child(
                RadioGroup::horizontal("appearance-options")
                    .selected_index(Some(selected))
                    .disabled(self.configuration_error.is_some())
                    .child(Radio::new("appearance-system").label("跟随系统"))
                    .child(Radio::new("appearance-light").label("浅色"))
                    .child(Radio::new("appearance-dark").label("深色"))
                    .on_change(cx.listener(|view, selected, window, cx| {
                        let appearance = match selected {
                            1 => Appearance::Light,
                            2 => Appearance::Dark,
                            _ => Appearance::System,
                        };
                        view.set_appearance(appearance, window, cx);
                    })),
            )
    }
}

/// Apply saved appearance when opening any application window.
pub fn apply_saved_appearance(
    configuration: &RuntimeConfig,
    window: &mut Window,
    cx: &mut App,
) -> anyhow::Result<()> {
    let preferences = Preferences::load(&configuration.preferences_path)?;
    apply_appearance(preferences.appearance, window, cx);
    Ok(())
}

fn apply_appearance(appearance: Appearance, window: &mut Window, cx: &mut App) {
    let forced = match appearance {
        Appearance::System => None,
        Appearance::Light => Some(gpui_kit::WindowAppearance::Light),
        Appearance::Dark => Some(gpui_kit::WindowAppearance::Dark),
    };
    cx.set_window_appearance(forced);
    let mode = forced
        .map(ThemeMode::from)
        .unwrap_or_else(|| ThemeMode::from(cx.window_appearance()));
    Theme::change(mode, Some(window), cx);
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = cx.entity();
        let account = self.account.clone();
        div()
            .id("application-settings")
            .test_support()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .child(ui::page_header(
                ui::page_heading("设置", "管理外观与账号", cx),
                gpui_kit::component::toolbar::Toolbar::new("settings-toolbar"),
                cx,
            ))
            .children(
                self.configuration_error
                    .as_ref()
                    .map(|message| Alert::error("settings-config-error", message.clone())),
            )
            .children(self.message.as_ref().map(|message| {
                div()
                    .id("settings-feedback")
                    .test_support()
                    .p_3()
                    .text_sm()
                    .child(message.clone())
            }))
            .child(
                Settings::new("settings-pages")
                    .page(
                        SettingPage::new("外观")
                            .icon(gpui_kit::component::IconName::Sun)
                            .description("工具箱的显示方式")
                            .group(
                                SettingGroup::new().title("主题").item(
                                    SettingItem::render(move |_, _, cx| {
                                        appearance.update(cx, |view, cx| view.render_appearance(cx))
                                    })
                                    .keywords(["主题", "外观"]),
                                ),
                            ),
                    )
                    .page(
                        SettingPage::new("账号")
                            .icon(gpui_kit::component::IconName::Github)
                            .description("授权与本机账号")
                            .group(
                                SettingGroup::new().title("登录服务").item(
                                    SettingItem::render(move |_, _, _| account.clone())
                                        .keywords(["授权", "账号"]),
                                ),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        AppContext, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size,
        test::TestWindowExt,
    };

    #[gpui_kit::test]
    fn appearance_persists_and_controls_fit_with_larger_text(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(gpui_kit::init);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        Default::default(),
                        size(px(644.), px(566.)),
                    ))),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        SettingsView::new(
                            RuntimeConfig::new(directory.path().join("preferences.json"), None),
                            window,
                            cx,
                        )
                    })
                },
            )
            .unwrap()
        });
        cx.update(|cx| Theme::update(cx, |theme| theme.font_size = px(18.)));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let bounds = window.find("application-settings").bounds();
            for index in 0usize..3 {
                let choice = window.within("appearance-options").find(index);
                assert!(choice.bounds().right() <= bounds.right());
                assert!(choice.bounds().bottom() <= bounds.bottom());
            }
            window.within("appearance-options").click(2usize, cx);
            assert!(view.read(cx).preferences.appearance == Appearance::Dark);
            window.within("appearance-options").click(0usize, cx);
            assert!(view.read(cx).preferences.appearance == Appearance::System);
        })
        .unwrap();
        assert!(
            Preferences::load(&directory.path().join("preferences.json"))
                .unwrap()
                .appearance
                == Appearance::System
        );
    }
}
