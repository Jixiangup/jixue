#![cfg(target_os = "macos")]

mod cli;
mod clone_manager;
mod clone_view;
mod create_clone_form;

use std::{ffi::OsString, path::PathBuf};

use anyhow::Result;
use gpui_kit::{App, AppContext, Entity, Window};

pub use clone_view::CloneView;

/// Create the feature view. The caller retains the entity; the feature owns domain state and tasks.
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

/// Run clone subcommands without initializing the shell window or navigation.
pub fn run_cli(arguments: Vec<OsString>) -> Result<()> {
    cli::run(arguments)
}

/// Register feature key bindings before the shell builds native menus.
pub fn init(cx: &mut App) {
    clone_view::init(cx);
}
