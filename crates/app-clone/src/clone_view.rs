use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, Sizable, WindowExt,
    alert::Alert,
    button::Button,
    group_box::{GroupBox, GroupBoxVariants},
    scroll::ScrollableElement,
    spinner::Spinner,
    toolbar::Toolbar,
};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, PathPromptOptions, Render, Role, StatefulInteractiveElement, Styled,
    Subscription, Task, TestSupportExt, Window, div, prelude::FluentBuilder,
};

use crate::clone_manager::{
    CloneManager, CloneStatus, CreateOptions, Snapshot, home_directory, open_directory,
};
use crate::create_clone_form::{CreateCloneForm, CreateFormEvent};

gpui_kit::actions!(app_clone, [Refresh, CreateClone, ChooseSource]);

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-r", Refresh, Some("AppClone")),
        KeyBinding::new("cmd-n", CreateClone, Some("AppClone")),
        KeyBinding::new("cmd-o", ChooseSource, Some("AppClone")),
    ]);
}

enum Operation {
    Refresh,
    Poll,
    SelectSource(PathBuf),
    Create(CreateOptions),
    Update(u32),
    Launch(u32),
    Shortcut(u32),
    OpenFolder,
    Reveal(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperationState {
    Idle,
    Checking,
    Choosing,
    Working,
    Failed,
}

/// Retained feature view; the shell switches and retains it without accessing domain state.
pub struct CloneView {
    manager: CloneManager,
    snapshot: Option<Arc<Snapshot>>,
    state: OperationState,
    message: String,
    active: bool,
    focus_handle: FocusHandle,
    create_form: Option<Entity<CreateCloneForm>>,
    _create_subscription: Option<Subscription>,
    _operation_task: Option<Task<()>>,
    _picker_task: Option<Task<()>>,
    _poll_task: Option<Task<()>>,
}

impl CloneView {
    pub(crate) fn new(manager: CloneManager, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            manager,
            snapshot: None,
            state: OperationState::Idle,
            message: String::new(),
            active: true,
            focus_handle: cx.focus_handle(),
            create_form: None,
            _create_subscription: None,
            _operation_task: None,
            _picker_task: None,
            _poll_task: None,
        };
        view.execute(Operation::Refresh, window, cx);
        view._poll_task = Some(cx.spawn_in(window, async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                if view.upgrade().is_none() {
                    break;
                }
                if let Err(error) = view.update_in(cx, |view, window, cx| {
                    if view.active && !view.is_busy() && view.create_form.is_none() {
                        view.execute(Operation::Poll, window, cx);
                    }
                }) {
                    eprintln!("Clone polling stopped: {error:#}");
                    break;
                }
            }
        }));
        view
    }

    /// Restore the command focus path while preserving existing state and results.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = true;
        self.focus_handle.focus(window, cx);
    }

    /// Keep state and in-flight operations, but pause polling while the feature is hidden.
    pub fn deactivate(&mut self) {
        self.active = false;
    }

    fn is_busy(&self) -> bool {
        matches!(
            self.state,
            OperationState::Checking | OperationState::Choosing | OperationState::Working
        )
    }

    fn execute(&mut self, operation: Operation, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let silent = matches!(operation, Operation::Poll);
        let creating = matches!(operation, Operation::Create(_));
        if creating && let Some(form) = &self.create_form {
            form.update(cx, |form, cx| form.set_busy(true, cx));
        }
        let preserve_error = silent && self.state == OperationState::Failed;
        self.state = if matches!(operation, Operation::Refresh | Operation::Poll) {
            OperationState::Checking
        } else {
            OperationState::Working
        };
        if !silent {
            self.message.clear();
        }
        let background = cx.background_executor().spawn({
            let manager = self.manager.clone();
            async move {
                let message = match operation {
                    Operation::Refresh | Operation::Poll => String::new(),
                    Operation::SelectSource(path) => {
                        manager.select_source(path)?;
                        "已选择官方微信。".into()
                    }
                    Operation::Create(options) => {
                        let record = manager.create(options)?;
                        format!(
                            "已创建{}。应用入口：{}",
                            record.name(),
                            manager.entry_path(&record).display()
                        )
                    }
                    Operation::Update(slot) => {
                        manager.update(slot)?;
                        "已切换到新版应用，旧版应用包已保留，未清理用户数据。".into()
                    }
                    Operation::Launch(slot) => {
                        manager.launch(slot)?;
                        "已向 macOS 请求启动，请确认微信窗口正常出现。".into()
                    }
                    Operation::Shortcut(slot) => {
                        let path = manager.shortcut(slot, &home_directory()?.join("Desktop"))?;
                        format!("已创建桌面快捷方式：{}", path.display())
                    }
                    Operation::OpenFolder => {
                        open_directory(manager.management_directory())?;
                        String::new()
                    }
                    Operation::Reveal(slot) => {
                        manager.reveal(slot)?;
                        String::new()
                    }
                };
                Ok::<_, anyhow::Error>((Arc::new(manager.snapshot()?), message))
            }
        });
        self._operation_task = Some(cx.spawn_in(window, async move |view, cx| {
            let result = background.await;
            if let Err(error) = view.update_in(cx, |view, window, cx| {
                match result {
                    Ok((snapshot, message)) => {
                        view.snapshot = Some(snapshot);
                        view.state = if preserve_error {
                            OperationState::Failed
                        } else {
                            OperationState::Idle
                        };
                        if !silent {
                            view.message = message;
                        }
                        if creating {
                            view.create_form = None;
                            view._create_subscription = None;
                            window.close_dialog(cx);
                        }
                    }
                    Err(error) => {
                        view.state = OperationState::Failed;
                        view.message = format!("{error:#}");
                        if creating && let Some(form) = &view.create_form {
                            form.update(cx, |form, cx| form.set_error(view.message.clone(), cx));
                        }
                    }
                }
                cx.notify();
            }) {
                eprintln!("Clone operation completed after its view closed: {error:#}");
            }
        }));
        cx.notify();
    }

    fn open_create_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.create_form.is_some() {
            return;
        }
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let Some(source) = &snapshot.source else {
            return;
        };
        let form = cx.new(|cx| {
            CreateCloneForm::new(snapshot.defaults.clone(), source.path.clone(), window, cx)
        });
        self._create_subscription =
            Some(
                cx.subscribe_in(&form, window, |view, _, event, window, cx| match event {
                    CreateFormEvent::Submit(options) => {
                        view.execute(Operation::Create(options.clone()), window, cx)
                    }
                    CreateFormEvent::Cancel if !view.is_busy() => {
                        view.create_form = None;
                        view._create_subscription = None;
                        window.close_dialog(cx);
                        cx.notify();
                    }
                    _ => {}
                }),
            );
        self.create_form = Some(form.clone());
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, window, _| {
            let confirm = form.clone();
            let cancel = form.clone();
            let owner = owner.clone();
            let form_id = form.entity_id();
            dialog
                .title("创建微信分身")
                .width(window.rem_size() * 40.)
                .overlay_closable(false)
                .close_button(false)
                .child(form.clone())
                .on_ok(move |_, window, cx| {
                    confirm.update(cx, |form, cx| form.submit(window, cx));
                    false
                })
                .on_cancel(move |_, _, cx| !cancel.read(cx).is_busy())
                .on_close(move |_, _, cx| {
                    let owner = owner.clone();
                    cx.defer(move |cx| {
                        if let Err(error) = owner.update(cx, |view, cx| {
                            if view
                                .create_form
                                .as_ref()
                                .is_some_and(|form| form.entity_id() == form_id)
                            {
                                view.create_form = None;
                                view._create_subscription = None;
                                cx.notify();
                            }
                        }) {
                            eprintln!("The create form owner has closed: {error:#}");
                        }
                    });
                })
        });
        cx.notify();
    }

    fn choose_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let previous_focus = window.focused(cx);
        let previous_state = self.state;
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some("选择官方微信应用".into()),
        });
        self.state = OperationState::Choosing;
        self._picker_task = Some(cx.spawn_in(window, async move |view, cx| {
            let result = receiver.await;
            if let Err(error) = view.update_in(cx, |view, window, cx| {
                view.state = OperationState::Idle;
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            view.execute(Operation::SelectSource(path), window, cx);
                        }
                    }
                    Ok(Ok(None)) => view.state = previous_state,
                    Ok(Err(error)) => {
                        view.state = OperationState::Failed;
                        view.message = format!("无法选择微信，请重试：{error:#}");
                    }
                    Err(error) => {
                        view.state = OperationState::Failed;
                        view.message = format!("无法接收选择结果，请重试：{error}");
                    }
                }
                previous_focus
                    .unwrap_or_else(|| view.focus_handle.clone())
                    .focus(window, cx);
                cx.notify();
            }) {
                eprintln!("The window closed before source selection completed: {error:#}");
            }
        }));
        cx.notify();
    }

    fn render_clone(
        &self,
        status: &CloneStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let slot = status.record.slot;
        let subtitle = match &status.problem {
            Some(problem) => format!("文件异常：{problem}"),
            None if status.running && status.update_available => {
                format!("{} · 运行中，退出后可更新", status.record.version.display())
            }
            None if status.running => format!("{} · 运行中", status.record.version.display()),
            None if status.update_available => {
                format!("{} · 可更新", status.record.version.display())
            }
            None => format!("{} · 已是当前版本", status.record.version.display()),
        };
        div()
            .id(("clone", slot))
            .flex()
            .flex_col()
            .gap_3()
            .py_4()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .child(status.record.name()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        Button::new(("reveal", slot))
                            .small()
                            .label("显示位置…")
                            .disabled(self.is_busy())
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.execute(Operation::Reveal(slot), window, cx)
                            })),
                    )
                    .child(
                        Button::new(("shortcut", slot))
                            .small()
                            .label("创建快捷方式")
                            .disabled(self.is_busy() || status.problem.is_some())
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.execute(Operation::Shortcut(slot), window, cx)
                            })),
                    )
                    .when(status.update_available, |element| {
                        element.child(
                            Button::new(("update", slot))
                                .small()
                                .label("更新")
                                .disabled(self.is_busy() || status.running)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.execute(Operation::Update(slot), window, cx)
                                })),
                        )
                    })
                    .child(
                        Button::new(("launch", slot))
                            .small()
                            .label("启动")
                            .disabled(self.is_busy() || status.running || status.problem.is_some())
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.execute(Operation::Launch(slot), window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(div().child(format!(
                        "编号 {slot} / Bundle ID：{}",
                        status.record.bundle_id
                    )))
                    .child(div().child(format!("应用入口：{}", status.entry_path.display())))
                    .child(div().child(format!("当前程序：{}", status.application_path.display()))),
            )
    }

    fn render_source(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let source = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.source.as_ref());
        let version = source
            .map(|source| format!("官方版本 {}", source.version.display()))
            .unwrap_or_else(|| "尚未选择官方微信".into());
        let path = source.map(|source| source.path.display().to_string());
        let problem = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.source_problem.clone());
        GroupBox::new()
            .id("source-application")
            .title("来源应用")
            .fill()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Icon::new(IconName::Copy)
                            .size_6()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .child("官方微信"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(version),
                            ),
                    )
                    .child(
                        Button::new("choose-source")
                            .label("选择微信…")
                            .disabled(self.is_busy())
                            .on_click(
                                cx.listener(|view, _, window, cx| view.choose_source(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("create")
                            .label("创建分身…")
                            .disabled(self.is_busy() || source.is_none())
                            .on_click(
                                cx.listener(|view, _, window, cx| {
                                    view.open_create_form(window, cx)
                                }),
                            ),
                    ),
            )
            .when_some(path, |element, path| {
                element.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(path),
                )
            })
            .when_some(problem, |element, problem| {
                element.child(Alert::error("source-error", problem))
            })
    }
}

impl Render for CloneView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.snapshot.clone();
        let clones = snapshot
            .as_ref()
            .map(|snapshot| snapshot.clones.as_slice())
            .unwrap_or_default();
        div().id("app-clone").test_support().track_focus(&self.focus_handle).key_context("AppClone")
            .on_action(cx.listener(|view, _: &Refresh, window, cx| view.execute(Operation::Refresh, window, cx)))
            .on_action(cx.listener(|view, _: &CreateClone, window, cx| {
                if view.snapshot.as_ref().is_some_and(|snapshot| snapshot.source.is_some()) { view.open_create_form(window, cx); }
            }))
            .on_action(cx.listener(|view, _: &ChooseSource, window, cx| view.choose_source(window, cx)))
            .size_full().min_w_0().min_h_0().flex().flex_col()
            .child(ui::page_header(
                ui::page_heading("应用分身", "创建另一个应用入口，登录不同账号", cx),
                Toolbar::new("clone-toolbar")
                    .child(Button::new("refresh").label("检查更新").loading(self.state == OperationState::Checking).disabled(self.is_busy())
                        .on_click(cx.listener(|view, _, window, cx| view.execute(Operation::Refresh, window, cx)))), cx))
            .child(div().id("clone-scroll").flex_1().min_h_0().min_w_0().overflow_y_scrollbar()
                .child(ui::page_body()
                    .child(self.render_source(cx))
                    .child(div().flex().flex_col().gap_2()
                        .child(div().flex().items_center().justify_between()
                            .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child(format!("我的分身（{}）", clones.len())))
                            .child(Button::new("open-folder").small().label("管理目录…").disabled(self.is_busy())
                                .on_click(cx.listener(|view, _, window, cx| view.execute(Operation::OpenFolder, window, cx)))))
                        .when(clones.is_empty(), |element| element.child(div().py_6().flex().flex_col().gap_2()
                            .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child("创建第一个分身"))
                            .child(div().text_sm().text_color(cx.theme().muted_foreground)
                                .child("先选择官方微信，再点击“创建分身…”，为另一个账号准备应用入口。"))))
                        .children(clones.iter().map(|status| self.render_clone(status, cx))))
                    .child(div().pt_4().border_t_1().border_color(cx.theme().border).flex().flex_col().gap_2().text_sm().text_color(cx.theme().muted_foreground)
                        .child("微信适配处于实验阶段。首次使用请验证双账号登录和数据位置，重要聊天记录请先备份。")
                        .child("更新只切换应用包，沿用分身标识，不清理用户数据。微信部分功能可能受本地签名影响。"))
                    .when_some(snapshot.as_ref().map(|snapshot| snapshot.management_directory.display().to_string()), |element, directory| element.child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("管理目录：{directory}"))))
                    .when(self.state == OperationState::Working, |element| element.child(div().flex().items_center().gap_2()
                        .child(Spinner::new().small()).child("正在处理，复制与签名可能需要一些时间")))
                    .when(!self.message.is_empty() && self.state == OperationState::Failed, |element| element.child(div().id("operation-feedback").test_support().role(Role::Alert).aria_label(self.message.clone()).child(Alert::error("operation-error", self.message.clone()))))
                    .when(!self.message.is_empty() && self.state != OperationState::Failed, |element| element.child(div().id("operation-status").role(Role::Status).aria_label(self.message.clone()).text_sm().child(self.message.clone())))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        AppContext, TestAppContext, WindowOptions,
        test::{TestAppContextExt, TestWindowExt},
    };

    #[gpui_kit::test]
    async fn missing_source_disables_creation_for_pointer_and_keyboard(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("manager");
        let manager = CloneManager::new(root.clone()).unwrap();
        std::fs::write(
            root.join("settings.json"),
            serde_json::to_vec(&serde_json::json!({
                "schema_version": 1, "source": directory.path().join("missing.app"), "clones": []
            }))
            .unwrap(),
        )
        .unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, view) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let view = cx.new(|cx| CloneView::new(manager, window, cx));
                view.update(cx, |view, cx| view.activate(window, cx));
                view
            })
            .unwrap()
        });
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Idle
        })
        .await;
        cx.update_window(handle, |_, window, cx| {
            assert_eq!(window.find("create").disabled(), Some(true));
            window.click("create", cx);
            window.press("cmd-n", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            let view = view.read(cx);
            assert!(view.state == OperationState::Idle);
            assert!(view.snapshot.as_ref().unwrap().clones.is_empty());
        });
        assert_eq!(std::fs::read_dir(root.join("versions")).unwrap().count(), 0);
    }

    fn open_fixture(
        manager: CloneManager,
        cx: &mut TestAppContext,
    ) -> (gpui_kit::AnyWindowHandle, Entity<CloneView>) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let view = cx.new(|cx| CloneView::new(manager, window, cx));
                view.update(cx, |view, cx| view.activate(window, cx));
                view
            })
            .unwrap()
        })
    }

    #[gpui_kit::test]
    async fn source_actions_fit_a_small_window_with_larger_text(cx: &mut TestAppContext) {
        use gpui_kit::component::{Theme, ThemeMode};
        use gpui_kit::{Bounds, WindowBounds, px, size};

        let fixture = crate::clone_manager::tests::Fixture::new();
        let manager = fixture.manager();
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let (handle, view) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        Default::default(),
                        size(px(644.), px(600.)),
                    ))),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let view = cx.new(|cx| CloneView::new(manager, window, cx));
                    view.update(cx, |view, cx| view.activate(window, cx));
                    view
                },
            )
            .unwrap()
        });
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Idle
        })
        .await;
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                Theme::update(cx, |theme| theme.font_size = px(18.));
            });
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let viewport = window.find("app-clone").bounds();
                for name in ["refresh", "choose-source", "create", "open-folder"] {
                    let control = window.find(name);
                    assert!(control.visible(), "{name} should remain visible");
                    assert!(control.bounds().left() >= viewport.left(), "{name}");
                    assert!(control.bounds().right() <= viewport.right(), "{name}");
                    assert!(control.bounds().bottom() <= viewport.bottom(), "{name}");
                }
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    async fn defaults_can_be_reviewed_and_cancelled_without_creating_an_app(
        cx: &mut TestAppContext,
    ) {
        let fixture = crate::clone_manager::tests::Fixture::new();
        let manager = fixture.manager();
        let defaults = manager.snapshot().unwrap().defaults;
        let (handle, view) = open_fixture(manager.clone(), cx);
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Idle
        })
        .await;
        cx.update_window(handle, |_, window, cx| {
            window.click("create", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            assert_eq!(window.find("clone-name").value(), Some("微信分身 2"));
            assert_eq!(
                window.find("clone-bundle-id").value(),
                Some("local.jixue.wechat.clone2")
            );
            assert_eq!(
                window.find("clone-entry-directory").value(),
                Some(defaults.entry_directory.to_str().unwrap())
            );
            assert!(
                window
                    .find("create-entry-preview")
                    .label()
                    .unwrap()
                    .ends_with("微信分身 2.app")
            );
            window.click("cancel-create", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(view.read(cx).create_form.is_none()));
        assert!(manager.snapshot().unwrap().clones.is_empty());
    }

    #[gpui_kit::test]
    async fn custom_values_are_submitted_and_visible_in_the_created_clone(cx: &mut TestAppContext) {
        let fixture = crate::clone_manager::tests::Fixture::new();
        let manager = fixture.manager();
        let (handle, view) = open_fixture(manager.clone(), cx);
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Idle
        })
        .await;
        cx.update_window(handle, |_, window, cx| {
            window.press("cmd-n", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.click("clone-name", cx);
            window.press("cmd-a", cx);
            window.input("工作微信", cx);
            window.click("clone-bundle-id", cx);
            window.press("cmd-a", cx);
            window.input("local.jixue.wechat.work", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.press("enter", cx);
        })
        .unwrap();
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx)
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.clones.len() == 1)
        })
        .await;
        cx.update(|cx| {
            let view = view.read(cx);
            assert!(view.create_form.is_none());
            let clone = &view.snapshot.as_ref().unwrap().clones[0];
            assert_eq!(clone.record.name(), "工作微信");
            assert_eq!(clone.record.bundle_id, "local.jixue.wechat.work");
            assert!(clone.entry_path.ends_with("工作微信.app"));
            assert!(clone.entry_path.is_symlink());
        });
        assert_eq!(manager.snapshot().unwrap().clones.len(), 1);
    }

    #[gpui_kit::test]
    async fn invalid_values_and_backend_failure_keep_the_form_editable(cx: &mut TestAppContext) {
        let fixture = crate::clone_manager::tests::Fixture::new();
        fixture.fail_preparation();
        let manager = fixture.manager();
        let (handle, view) = open_fixture(manager.clone(), cx);
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Idle
        })
        .await;
        cx.update_window(handle, |_, window, cx| {
            window.click("create", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.click("clone-name", cx);
            window.press("cmd-a", cx);
            window.input("工作微信", cx);
            window.click("clone-bundle-id", cx);
            window.press("cmd-a", cx);
            window.input("invalid id", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.click("submit-create", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            assert!(
                window
                    .find("clone-id-error")
                    .label()
                    .unwrap()
                    .contains("点分隔")
            );
            assert_eq!(window.find("clone-name").value(), Some("工作微信"));
            window.click("clone-bundle-id", cx);
            window.press("cmd-a", cx);
            window.input("local.jixue.wechat.work", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.click("submit-create", cx);
        })
        .unwrap();
        cx.wait_for(handle, Duration::from_secs(2), |_, cx| {
            view.read(cx).state == OperationState::Failed
        })
        .await;
        cx.update_window(handle, |_, window, _| {
            assert!(
                window
                    .find("create-operation-error")
                    .label()
                    .unwrap()
                    .contains("模拟签名失败")
            );
            assert_eq!(window.find("clone-name").value(), Some("工作微信"));
            assert_eq!(
                window.find("clone-bundle-id").value(),
                Some("local.jixue.wechat.work")
            );
            assert_ne!(window.find("submit-create").disabled(), Some(true));
        })
        .unwrap();
        assert!(manager.snapshot().unwrap().clones.is_empty());
    }
}
