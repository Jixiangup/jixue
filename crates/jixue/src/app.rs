use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use anyhow::{Context as _, Result};
use gpui_kit::component::{
    ActiveTheme, Theme, ThemeMode,
    alert::Alert,
    button::Button,
    scroll::ScrollableElement,
    sidebar::{Sidebar, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuItem},
};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyBinding, Menu, MenuItem, ParentElement, QuitMode, Render, Styled, Subscription,
    TestSupportExt, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};

gpui_kit::actions!(
    jixue,
    [Quit, ShowToolbox, OpenAppClone, UseLightTheme, UseDarkTheme]
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Toolbox,
    AppClone,
}

struct AppShell {
    page: Page,
    clone_root: Option<PathBuf>,
    clone_view: Option<Entity<app_clone::CloneView>>,
    error: Option<String>,
    focus_handle: FocusHandle,
    _focus_subscription: Subscription,
}

impl AppShell {
    fn new(clone_root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let subscription = cx.on_focus_lost(window, |view, window, cx| {
            window
                .focus_lost_restore_target(cx)
                .unwrap_or_else(|| view.focus_handle.clone())
                .focus(window, cx);
        });
        focus_handle.focus(window, cx);
        Self {
            page: Page::Toolbox,
            clone_root,
            clone_view: None,
            error: None,
            focus_handle,
            _focus_subscription: subscription,
        }
    }

    fn show_toolbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = &self.clone_view {
            view.update(cx, |view, _| view.deactivate());
        }
        self.page = Page::Toolbox;
        self.error = None;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_app_clone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        self.page = Page::AppClone;
        self.error = None;
        if let Some(view) = &self.clone_view {
            view.update(cx, |view, cx| view.activate(window, cx));
        }
        cx.notify();
    }

    fn render_toolbox(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().id("toolbox-scroll").size_full().min_w_0().min_h_0().overflow_y_scrollbar()
            .child(div().p_6().flex().flex_col().gap_6()
                .child(div().flex().flex_col().gap_2()
                    .child(div().text_xl().font_weight(gpui_kit::FontWeight::SEMIBOLD).child("工具箱"))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child("积雪，收集日常用得上的小工具。")))
                .child(div().p_4().rounded(cx.theme().radius).border_1().border_color(cx.theme().border).flex().items_center().gap_4()
                    .child(div().flex_1().min_w_0().flex().flex_col().gap_2()
                        .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child("应用分身"))
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child("为不同账号创建应用入口，检查并同步官方版本。微信适配处于实验阶段。")))
                    .child(Button::new("open-app-clone").label("打开应用分身")
                        .on_click(cx.listener(|view, _, window, cx| view.open_app_clone(window, cx))))))
    }
}

impl Render for AppShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match (self.page, &self.clone_view) {
            (Page::AppClone, Some(view)) => view.clone().into_any_element(),
            _ => self.render_toolbox(cx).into_any_element(),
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
            .size_full()
            .flex()
            .items_stretch()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                Sidebar::new("navigation")
                    .collapsible(false)
                    .header(
                        SidebarHeader::new().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .child("积雪"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("个人工具箱"),
                                ),
                        ),
                    )
                    .child(
                        SidebarMenu::new()
                            .child(
                                SidebarMenuItem::new("工具箱")
                                    .active(self.page == Page::Toolbox)
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.show_toolbox(window, cx)
                                    })),
                            )
                            .child(
                                SidebarMenuItem::new("应用分身")
                                    .active(self.page == Page::AppClone)
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.open_app_clone(window, cx)
                                    })),
                            ),
                    )
                    .footer(
                        SidebarFooter::new().child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("本地运行 · macOS"),
                        ),
                    ),
            )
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
            )
    }
}

fn init(cx: &mut App) {
    app_clone::init(cx);
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-1", ShowToolbox, Some("Jixue")),
        KeyBinding::new("cmd-2", OpenAppClone, Some("Jixue")),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &UseLightTheme, cx| {
        Theme::change(ThemeMode::Light, None, cx);
        set_menus(cx);
    });
    cx.on_action(|_: &UseDarkTheme, cx| {
        Theme::change(ThemeMode::Dark, None, cx);
        set_menus(cx);
    });
    set_menus(cx);
}

fn set_menus(cx: &mut App) {
    let dark = cx.theme().is_dark();
    cx.set_menus(vec![
        Menu {
            name: "积雪".into(),
            disabled: false,
            items: vec![MenuItem::action("退出积雪", Quit)],
        },
        Menu {
            name: "前往".into(),
            disabled: false,
            items: vec![
                MenuItem::action("工具箱", ShowToolbox),
                MenuItem::action("应用分身", OpenAppClone),
            ],
        },
        Menu {
            name: "外观".into(),
            disabled: false,
            items: vec![
                MenuItem::action("浅色", UseLightTheme).checked(!dark),
                MenuItem::action("深色", UseDarkTheme).checked(dark),
            ],
        },
    ]);
}

pub(crate) fn run(clone_root: Option<PathBuf>) -> Result<()> {
    let failure = Arc::new(Mutex::new(None));
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run({
            let failure = failure.clone();
            move |cx| {
                gpui_kit::init(cx);
                init(cx);
                // 初始及最小窗口尺寸是 macOS 窗口边界；窗口内部布局全部使用 rem 比例。
                let options = WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("积雪 · 个人工具箱".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(1080.), px(720.)),
                        cx,
                    ))),
                    window_min_size: Some(size(px(900.), px(600.))),
                    ..Default::default()
                };
                if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
                    cx.new(|cx| AppShell::new(clone_root, window, cx))
                }) {
                    match failure.lock() {
                        Ok(mut failure) => *failure = Some(error),
                        Err(error) => eprintln!("无法记录窗口错误：{error}"),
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
    use gpui_kit::{TestAppContext, test::TestWindowExt};

    #[gpui_kit::test]
    fn official_sidebar_and_commands_retain_feature_state(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, shell) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| AppShell::new(Some(directory.path().join("clones")), window, cx))
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(shell.read(cx).page == Page::Toolbox);
            window.within("navigation").click("0-1", cx);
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
                |window, cx| cx.new(|cx| AppShell::new(None, window, cx)),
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
                let button = window.find("open-app-clone");
                assert!(button.visible());
                assert!(button.bounds().right() <= shell_bounds.right());
                assert!(button.bounds().bottom() <= shell_bounds.bottom());
                window.press("tab", cx);
                assert_eq!(window.find("open-app-clone").focused(), Some(true));
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn native_theme_commands_reach_the_application_handler(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, _) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| AppShell::new(None, window, cx))
            })
            .unwrap()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.dispatch_action(Box::new(UseDarkTheme), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(cx.theme().is_dark()));
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_action(Box::new(UseLightTheme), cx)
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(!cx.theme().is_dark()));
    }
}
