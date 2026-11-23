use std::path::PathBuf;

use gpui_kit::component::{
    ActiveTheme, Disableable,
    alert::Alert,
    button::{Button, ButtonVariants},
    dialog::DialogFooter,
    form::{Field, Form},
    input::{Input, InputEvent, InputState},
};
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, Role, StatefulInteractiveElement, Styled, Subscription, Task,
    TestSupportExt, Window, div, prelude::FluentBuilder,
};

use crate::clone_manager::{CreateDefaults, CreateOptions, validate_bundle_id, validate_name};

pub(crate) enum CreateFormEvent {
    Submit(CreateOptions),
    Cancel,
}

pub(crate) struct CreateCloneForm {
    name: Entity<InputState>,
    bundle_id: Entity<InputState>,
    entry_directory: Entity<InputState>,
    source: PathBuf,
    versions_directory: PathBuf,
    name_error: Option<String>,
    id_error: Option<String>,
    directory_error: Option<String>,
    operation_error: Option<String>,
    busy: bool,
    picking: bool,
    _subscriptions: Vec<Subscription>,
    _picker_task: Option<Task<()>>,
}

impl EventEmitter<CreateFormEvent> for CreateCloneForm {}

impl CreateCloneForm {
    pub(crate) fn new(
        defaults: CreateDefaults,
        source: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(defaults.name));
        let bundle_id = cx.new(|cx| InputState::new(window, cx).default_value(defaults.bundle_id));
        let entry_directory = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(defaults.entry_directory.display().to_string())
        });
        let subscriptions =
            [&name, &bundle_id, &entry_directory]
                .into_iter()
                .map(|input| {
                    cx.subscribe_in(input, window, |form: &mut Self, _, event, window, cx| {
                        match event {
                            InputEvent::Change => {
                                form.name_error = None;
                                form.id_error = None;
                                form.directory_error = None;
                                form.operation_error = None;
                                cx.notify();
                            }
                            InputEvent::PressEnter {
                                secondary: false,
                                shift: false,
                            } => form.submit(window, cx),
                            _ => {}
                        }
                    })
                })
                .collect();
        Self {
            name,
            bundle_id,
            entry_directory,
            source,
            versions_directory: defaults.versions_directory,
            name_error: None,
            id_error: None,
            directory_error: None,
            operation_error: None,
            busy: false,
            picking: false,
            _subscriptions: subscriptions,
            _picker_task: None,
        }
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.busy || self.picking
    }

    pub(crate) fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        if busy {
            self.operation_error = None;
        }
        cx.notify();
    }

    pub(crate) fn set_error(&mut self, error: String, cx: &mut Context<Self>) {
        self.busy = false;
        self.operation_error = Some(error);
        cx.notify();
    }

    pub(crate) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let name = self.name.read(cx).value().trim().to_owned();
        let identifier = self.bundle_id.read(cx).value().trim().to_owned();
        let directory = self.entry_directory.read(cx).value();
        self.name_error = validate_name(&name).err().map(|error| error.to_string());
        self.id_error = validate_bundle_id(&identifier)
            .err()
            .map(|error| error.to_string());
        self.directory_error = directory
            .trim()
            .is_empty()
            .then(|| "请选择应用入口目录".to_owned());
        if self.directory_error.is_none()
            && !std::path::Path::new(directory.as_str()).is_absolute()
            && std::path::Path::new(directory.as_str())
                .strip_prefix("~")
                .is_err()
        {
            self.directory_error = Some("请填写绝对路径，或使用 ~/ 表示用户目录".into());
        }
        let invalid = if self.name_error.is_some() {
            Some(self.name.clone())
        } else if self.id_error.is_some() {
            Some(self.bundle_id.clone())
        } else if self.directory_error.is_some() {
            Some(self.entry_directory.clone())
        } else {
            None
        };
        if let Some(input) = invalid {
            input.update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
            return;
        }
        self.operation_error = None;
        self.busy = true;
        cx.notify();
        cx.emit(CreateFormEvent::Submit(CreateOptions {
            name: Some(name),
            bundle_id: Some(identifier),
            entry_directory: Some(PathBuf::from(directory.as_str())),
        }));
    }

    fn choose_directory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let previous_focus = window.focused(cx);
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择分身入口目录".into()),
        });
        self.picking = true;
        self._picker_task = Some(cx.spawn_in(window, async move |form, cx| {
            let result = receiver.await;
            if let Err(error) = form.update_in(cx, |form, window, cx| {
                form.picking = false;
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            form.entry_directory.update(cx, |input, cx| {
                                input.set_value(path.display().to_string(), window, cx)
                            });
                            form.directory_error = None;
                            form.operation_error = None;
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(error)) => {
                        form.operation_error = Some(format!("无法选择目录：{error:#}"))
                    }
                    Err(error) => {
                        form.operation_error = Some(format!("无法接收目录选择结果：{error}"))
                    }
                }
                if let Some(focus) = previous_focus {
                    focus.focus(window, cx);
                }
                cx.notify();
            }) {
                eprintln!("The window closed before directory selection completed: {error:#}");
            }
        }));
        cx.notify();
    }
}

impl Render for CreateCloneForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = PathBuf::from(self.entry_directory.read(cx).value().as_str())
            .join(format!("{}.app", self.name.read(cx).value().trim()));
        div()
            .id("create-clone-form")
            .test_support()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("来源应用：{}", self.source.display())),
            )
            .child(
                Form::new()
                    .child(
                        Field::new()
                            .label("分身名称")
                            .required(true)
                            .child(
                                Input::new(&self.name)
                                    .id("clone-name")
                                    .aria_label("分身名称")
                                    .disabled(self.is_busy()),
                            )
                            .when_some(self.name_error.clone(), |field, error| {
                                field.child(
                                    div()
                                        .id("clone-name-error")
                                        .test_support()
                                        .role(Role::Alert)
                                        .aria_label(error.clone())
                                        .text_sm()
                                        .text_color(cx.theme().danger)
                                        .child(error),
                                )
                            }),
                    )
                    .child(
                        Field::new()
                            .label("分身 ID（Bundle ID）")
                            .required(true)
                            .description("macOS 用此 ID 识别分身；创建后固定，更新继续沿用。")
                            .child(
                                Input::new(&self.bundle_id)
                                    .id("clone-bundle-id")
                                    .aria_label("分身 ID")
                                    .disabled(self.is_busy()),
                            )
                            .when_some(self.id_error.clone(), |field, error| {
                                field.child(
                                    div()
                                        .id("clone-id-error")
                                        .test_support()
                                        .role(Role::Alert)
                                        .aria_label(error.clone())
                                        .text_sm()
                                        .text_color(cx.theme().danger)
                                        .child(error),
                                )
                            }),
                    )
                    .child(
                        Field::new()
                            .label("应用入口目录")
                            .required(true)
                            .description("选择已有文件夹，在其中放置可双击的 .app 入口。")
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Input::new(&self.entry_directory)
                                            .id("clone-entry-directory")
                                            .aria_label("应用入口目录")
                                            .disabled(self.is_busy())
                                            .flex_1()
                                            .min_w_0(),
                                    )
                                    .child(
                                        Button::new("choose-entry-directory")
                                            .label("选择目录…")
                                            .disabled(self.is_busy())
                                            .on_click(cx.listener(|form, _, window, cx| {
                                                form.choose_directory(window, cx)
                                            })),
                                    ),
                            )
                            .when_some(self.directory_error.clone(), |field, error| {
                                field.child(
                                    div()
                                        .id("clone-directory-error")
                                        .test_support()
                                        .role(Role::Alert)
                                        .aria_label(error.clone())
                                        .text_sm()
                                        .text_color(cx.theme().danger)
                                        .child(error),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .id("create-entry-preview")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(entry.display().to_string())
                            .child(format!("应用入口：{}", entry.display())),
                    )
                    .child(format!(
                        "版本存储目录：{}",
                        self.versions_directory.display()
                    ))
                    .child("以上是程序位置，聊天数据的位置由微信与 macOS 管理。"),
            )
            .when_some(self.operation_error.clone(), |element, error| {
                element.child(
                    div()
                        .id("create-operation-error")
                        .test_support()
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .child(Alert::error("create-error", error)),
                )
            })
            .child(
                DialogFooter::new()
                    .child(
                        Button::new("cancel-create")
                            .label("取消")
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(CreateFormEvent::Cancel))),
                    )
                    .child(
                        Button::new("submit-create")
                            .primary()
                            .label("创建分身")
                            .loading(self.busy)
                            .disabled(self.is_busy())
                            .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                    ),
            )
    }
}
