use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use anyhow::{Context as _, Result};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable,
    alert::Alert,
    avatar::Avatar,
    button::Button,
    group_box::{GroupBox, GroupBoxVariants},
    menu::DropdownMenu,
    scroll::ScrollableElement,
    sidebar::{Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem},
};
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyBinding,
    Menu, MenuItem, ParentElement, QuitMode, Render, Styled, Subscription, TestSupportExt, Window,
    div,
};

gpui_kit::actions!(jixue, [Quit, ShowToolbox, OpenAppClone, OpenSettings]);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Toolbox,
    AppClone,
}

pub(crate) struct AppShell {
    page: Page,
    account: Entity<settings::AccountView>,
    _account_subscription: Subscription,
    #[cfg(target_os = "macos")]
    clone_root: Option<PathBuf>,
    #[cfg(target_os = "macos")]
    clone_view: Option<Entity<app_clone::CloneView>>,
    error: Option<String>,
    focus_handle: FocusHandle,
    _focus_subscription: Subscription,
}

impl AppShell {
    pub(crate) fn new(
        clone_root: Option<PathBuf>,
        configuration: settings::RuntimeConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::windows::initialize(configuration, clone_root.clone(), cx);
        let account = cx.global::<crate::windows::Windows>().account.clone();
        let account_subscription = cx.observe(&account, |_, _, cx| cx.notify());
        let focus_handle = cx.focus_handle();
        let subscription = cx.on_focus_lost(window, |view, window, cx| {
            window
                .focus_lost_restore_target(cx)
                .unwrap_or_else(|| view.focus_handle.clone())
                .focus(window, cx);
        });
        focus_handle.focus(window, cx);
        #[cfg(not(target_os = "macos"))]
        drop(clone_root);
        Self {
            page: Page::Toolbox,
            account,
            _account_subscription: account_subscription,
            #[cfg(target_os = "macos")]
            clone_root,
            #[cfg(target_os = "macos")]
            clone_view: None,
            error: None,
            focus_handle,
            _focus_subscription: subscription,
        }
    }

    fn show_toolbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        if let Some(view) = &self.clone_view {
            view.update(cx, |view, _| view.deactivate());
        }
        self.page = Page::Toolbox;
        self.error = None;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_app_clone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        if self.clone_view.is_none() {
            match app_clone::create_view(self.clone_root.clone(), window, cx) {
                Ok(view) => self.clone_view = Some(view),
                Err(error) => {
                    self.error = Some(format!("无法打开应用分身，请检查管理目录：{error:#}"));
                    cx.notify();
                    return;
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        self.focus_handle.focus(window, cx);
        self.page = Page::AppClone;
        self.error = None;
        #[cfg(target_os = "macos")]
        if let Some(view) = &self.clone_view {
            view.update(cx, |view, cx| view.activate(window, cx));
        }
        cx.notify();
    }

    fn render_toolbox(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().id("toolbox-scroll").size_full().min_w_0().min_h_0().overflow_y_scrollbar()
            .child(ui::page_body()
                .child(ui::page_heading("工具箱", "选择一个工具，处理日常任务。", cx))
                .child(GroupBox::new().id("available-tools").title("可用工具").outline()
                    .child(div().flex().items_start().gap_4()
                        .child(Icon::new(IconName::Copy).size_5().text_color(cx.theme().muted_foreground))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap_2()
                            .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child("应用分身"))
                            .child(div().text_sm().text_color(cx.theme().muted_foreground).child("为另一个微信账号创建应用入口，集中启动和更新分身。"))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground)
                                .child(if cfg!(target_os = "macos") { "macOS 微信适配，实验阶段" } else { "仅支持 macOS，当前系统暂不可用" })))
                        .child(Button::new("open-app-clone").label(if cfg!(target_os = "macos") { "打开" } else { "支持情况" })
                            .on_click(cx.listener(|view, _, window, cx| view.open_app_clone(window, cx)))))
                    .footer("首次使用应用分身前，请备份重要聊天记录。")))
    }

    fn open_settings(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = crate::windows::open_settings(cx) {
            self.error = Some(format!("无法打开设置窗口：{error:#}"));
            cx.notify();
        }
    }

    fn render_navigation(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Sidebar::new("navigation")
            .collapsible(false)
            .header(SidebarHeader::new().child("积雪"))
            .child(
                SidebarGroup::new("工具").child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new("工具箱")
                                .icon(IconName::LayoutDashboard)
                                .active(self.page == Page::Toolbox)
                                .on_click(
                                    cx.listener(|view, _, window, cx| {
                                        view.show_toolbox(window, cx)
                                    }),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new("应用分身")
                                .icon(IconName::Copy)
                                .active(self.page == Page::AppClone)
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.open_app_clone(window, cx)
                                })),
                        ),
                ),
            )
            .footer(
                SidebarFooter::new().child(
                    Button::new("account-menu")
                        .label(
                            self.account
                                .read(cx)
                                .login()
                                .map(|login| format!("@{login}"))
                                .unwrap_or_else(|| "本地使用".into()),
                        )
                        .child(Avatar::new().small())
                        .tooltip("账号与设置")
                        .dropdown_menu(|menu, _, _| {
                            menu.menu("设置…", Box::new(OpenSettings))
                                .separator()
                                .menu("退出积雪", Box::new(Quit))
                        }),
                ),
            )
    }

    fn render_title_bar(&self) -> impl IntoElement + use<> {
        let title = match self.page {
            Page::Toolbox => "积雪",
            Page::AppClone => "积雪 / 应用分身",
        };
        ui::window_title_bar("window-toolbar", title)
    }

    fn render_app_clone(&self, cx: &mut Context<Self>) -> AnyElement {
        #[cfg(target_os = "macos")]
        if let Some(view) = &self.clone_view {
            return view.clone().into_any_element();
        }
        div()
            .id("clone-unavailable")
            .test_support()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Icon::new(IconName::Copy)
                    .size_6()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child("应用分身暂不可用"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "应用分身目前依赖 macOS 的应用包与签名机制，Windows 和 Linux 尚未适配。",
                    ),
            )
            .child(
                div().child(
                    Button::new("back-to-toolbox")
                        .label("返回工具箱")
                        .on_click(cx.listener(|view, _, window, cx| view.show_toolbox(window, cx))),
                ),
            )
            .into_any_element()
    }
}

impl Render for AppShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::AppClone => self.render_app_clone(cx),
            Page::Toolbox => self.render_toolbox(cx).into_any_element(),
        };
        div()
            .id("jixue-shell")
            .test_support()
            .track_focus(&self.focus_handle)
            .key_context("Jixue")
            .on_action(
                cx.listener(|view, _: &ShowToolbox, window, cx| view.show_toolbox(window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &OpenAppClone, window, cx| view.open_app_clone(window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &OpenSettings, window, cx| view.open_settings(window, cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar())
            .child(
                div()
                    .id("workspace")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_stretch()
                    .child(self.render_navigation(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .children(
                                self.error
                                    .as_ref()
                                    .map(|error| Alert::error("feature-error", error.clone())),
                            )
                            .child(content),
                    ),
            )
    }
}

fn init(cx: &mut App) {
    gpui_kit::component::set_locale("zh-CN");
    #[cfg(target_os = "macos")]
    app_clone::init(cx);
    let (quit, toolbox, app_clone) = if cfg!(target_os = "macos") {
        ("cmd-q", "cmd-1", "cmd-2")
    } else {
        ("ctrl-q", "ctrl-1", "ctrl-2")
    };
    cx.bind_keys([
        KeyBinding::new(quit, Quit, None),
        KeyBinding::new(toolbox, ShowToolbox, Some("Jixue")),
        KeyBinding::new(app_clone, OpenAppClone, Some("Jixue")),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    let close = if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    };
    cx.bind_keys([
        KeyBinding::new(
            close,
            crate::windows::CloseAuxiliaryWindow,
            Some("SettingsWindow"),
        ),
        KeyBinding::new(
            close,
            crate::windows::CloseAuxiliaryWindow,
            Some("WelcomeWindow"),
        ),
    ]);
    cx.bind_keys([KeyBinding::new(
        if cfg!(target_os = "macos") {
            "cmd-,"
        } else {
            "ctrl-,"
        },
        OpenSettings,
        None,
    )]);
    set_menus(cx);
}

fn set_menus(cx: &mut App) {
    cx.set_menus(vec![
        Menu {
            name: "积雪".into(),
            disabled: false,
            items: vec![
                MenuItem::action("设置…", OpenSettings),
                MenuItem::action("退出积雪", Quit),
            ],
        },
        Menu {
            name: "前往".into(),
            disabled: false,
            items: vec![
                MenuItem::action("工具箱", ShowToolbox),
                MenuItem::action("应用分身", OpenAppClone),
            ],
        },
    ]);
}

pub(crate) fn run(clone_root: Option<PathBuf>) -> Result<()> {
    let mut configuration = settings::RuntimeConfig::load()?;
    if let Some(client_id) = configuration
        .value("JIXUE_GITHUB_CLIENT_ID")
        .filter(|value| !value.trim().is_empty())
    {
        configuration =
            configuration.with_provider(Arc::new(auth_github::GitHubProvider::new(client_id)?));
    }
    let _instance_guard = crate::windows::acquire_instance_lock(&configuration)?;
    let failure = Arc::new(Mutex::new(None));
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run({
            let failure = failure.clone();
            move |cx| {
                gpui_kit::init(cx);
                init(cx);
                crate::windows::initialize(configuration, clone_root, cx);
                if let Err(error) = crate::windows::open_welcome(cx) {
                    match failure.lock() {
                        Ok(mut failure) => *failure = Some(error),
                        Err(error) => eprintln!("Failed to record window error: {error}"),
                    }
                    cx.quit();
                } else {
                    cx.activate(true);
                }
            }
        });
    let mut failure = failure
        .lock()
        .map_err(|error| anyhow::anyhow!("读取窗口结果失败：{error}"))?;
    match failure.take() {
        Some(error) => Err(error).context("无法打开积雪窗口"),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::{Theme, ThemeMode};
    use gpui_kit::{
        AppContext, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size,
        test::TestWindowExt,
    };

    #[cfg(not(target_os = "macos"))]
    #[gpui_kit::test]
    fn unsupported_feature_explains_platform_and_returns_to_toolbox(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, shell) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    AppShell::new(
                        None,
                        settings::RuntimeConfig::new(
                            directory.path().join("preferences.json"),
                            None,
                        ),
                        window,
                        cx,
                    )
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-2", cx);
            assert!(window.find("clone-unavailable").visible());
            assert!(shell.read(cx).page == Page::AppClone);
            window.click("back-to-toolbox", cx);
            assert!(window.find("open-app-clone").visible());
            assert!(shell.read(cx).page == Page::Toolbox);
        })
        .unwrap();
    }

    #[cfg(target_os = "macos")]
    #[gpui_kit::test]
    fn official_sidebar_and_commands_retain_feature_state(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, shell) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    AppShell::new(
                        Some(directory.path().join("clones")),
                        settings::RuntimeConfig::new(
                            directory.path().join("preferences.json"),
                            None,
                        ),
                        window,
                        cx,
                    )
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(shell.read(cx).page == Page::Toolbox);
            window.within("navigation").click("0-0-1", cx);
        })
        .unwrap();
        cx.run_until_parked();
        let feature_id = cx.update(|cx| {
            let shell = shell.read(cx);
            assert!(shell.page == Page::AppClone);
            shell.clone_view.as_ref().unwrap().entity_id()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("app-clone").visible());
            window.press("cmd-1", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(shell.read(cx).page == Page::Toolbox));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("cmd-2", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            let shell = shell.read(cx);
            assert!(shell.page == Page::AppClone);
            assert_eq!(shell.clone_view.as_ref().unwrap().entity_id(), feature_id);
        });
    }

    #[gpui_kit::test]
    fn toolbox_controls_remain_reachable_at_minimum_size_and_larger_font(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, shell) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        Default::default(),
                        size(px(900.), px(600.)),
                    ))),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        AppShell::new(
                            None,
                            settings::RuntimeConfig::new(
                                directory.path().join("preferences.json"),
                                None,
                            ),
                            window,
                            cx,
                        )
                    })
                },
            )
            .unwrap()
        });
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                Theme::update(cx, |theme| theme.font_size = px(18.));
            });
            cx.update_window(handle, |_, window, cx| {
                let focus_handle = shell.read(cx).focus_handle.clone();
                focus_handle.focus(window, cx);
                window.render_frame(cx);
                let shell_bounds = window.find("jixue-shell").bounds();
                let title_bar = window.find("title-bar").bounds();
                let workspace = window.find("workspace").bounds();
                assert_eq!(title_bar.size.width, shell_bounds.size.width);
                assert!(workspace.top() >= title_bar.bottom());
                let button = window.find("open-app-clone");
                assert!(button.visible());
                assert!(button.bounds().right() <= shell_bounds.right());
                assert!(button.bounds().bottom() <= shell_bounds.bottom());
                window.press("tab", cx);
                assert_eq!(window.find("account-menu").focused(), Some(true));
                window.press("tab", cx);
                assert_eq!(window.find("open-app-clone").focused(), Some(true));
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn settings_shortcut_opens_a_separate_singleton_window(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, shell) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    AppShell::new(
                        None,
                        settings::RuntimeConfig::new(
                            directory.path().join("preferences.json"),
                            None,
                        ),
                        window,
                        cx,
                    )
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("toggle-theme").is_none());
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-,"
                } else {
                    "ctrl-,"
                },
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        let settings_window = cx.update(|cx| {
            assert!(shell.read(cx).page == Page::Toolbox);
            let handle = cx.global::<crate::windows::Windows>().settings.unwrap();
            assert_ne!(
                handle.window_id(),
                cx.windows().first().unwrap().window_id()
            );
            assert_eq!(crate::windows::open_settings(cx).unwrap(), handle);
            handle
        });
        cx.update_window(settings_window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("application-settings").visible());
            window.within("appearance-options").click(2usize, cx);
        })
        .unwrap();
        cx.update(|cx| assert!(cx.theme().is_dark()));
        cx.update_window(settings_window, |_, window, cx| {
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-w"
                } else {
                    "ctrl-w"
                },
                cx,
            )
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("open-app-clone").visible());
        })
        .unwrap();
        cx.update(|cx| assert!(cx.global::<crate::windows::Windows>().settings.is_none()));
    }
    #[gpui_kit::test]
    fn avatar_menu_opens_the_same_settings_window(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, _) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    AppShell::new(
                        None,
                        settings::RuntimeConfig::new(
                            directory.path().join("preferences.json"),
                            None,
                        ),
                        window,
                        cx,
                    )
                })
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("account-menu", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.press("down", cx);
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(cx.global::<crate::windows::Windows>().settings.is_some()));
    }
}
