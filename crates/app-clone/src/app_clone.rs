#![cfg(target_os = "macos")]

mod cli;
mod clone_manager;
mod clone_view;
mod create_clone_form;

use std::{ffi::OsString, path::PathBuf};

use anyhow::Result;
use gpui_kit::{App, AppContext, Entity, Window};

pub use clone_view::CloneView;

/// 创建应用分身功能视图。调用方持有实体，功能内部持有业务状态与后台任务。
pub fn create_view(
    root: Option<PathBuf>,
    window: &mut Window,
    cx: &mut App,
) -> Result<Entity<CloneView>> {
    let root = match root {
        Some(root) => root,
        None => clone_manager::CloneManager::default_root()?,
    };
    let manager = clone_manager::CloneManager::new(root)?;
    Ok(cx.new(|cx| CloneView::new(manager, window, cx)))
}

/// 执行应用分身子命令；不负责工具箱窗口或导航。
pub fn run_cli(arguments: Vec<OsString>) -> Result<()> {
    cli::run(arguments)
}

/// 注册应用分身的键盘命令，由应用外壳在构建原生菜单前调用。
pub fn init(cx: &mut App) {
    clone_view::init(cx);
}
