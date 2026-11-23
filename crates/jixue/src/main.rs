mod app;
mod windows;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("错误：{error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    use anyhow::{Context, bail, ensure};
    use std::path::PathBuf;

    let mut arguments = std::env::args_os().skip(1).peekable();
    if arguments.peek().is_some_and(|argument| argument == "clone") {
        arguments.next();
        #[cfg(target_os = "macos")]
        return app_clone::run_cli(arguments.collect());
        #[cfg(not(target_os = "macos"))]
        bail!("应用分身目前仅支持 macOS；直接运行 jixue 可打开工具箱。");
    }
    let mut clone_root = None;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("gui") => {}
            Some("--data-dir") => {
                ensure!(
                    cfg!(target_os = "macos"),
                    "--data-dir 仅用于 macOS 应用分身功能"
                );
                ensure!(clone_root.is_none(), "--data-dir 只能指定一次");
                clone_root = Some(PathBuf::from(
                    arguments.next().context("--data-dir 缺少路径")?,
                ));
            }
            Some("--help" | "-h") => {
                println!(
                    "积雪 · 个人工具箱\n\n用法：\n  jixue                      打开欢迎界面\n  jixue gui                  打开欢迎界面\n  jixue clone --help         查看应用分身命令（仅 macOS）\n\n选项：\n  --data-dir <路径>    指定应用分身管理目录（仅 macOS）\n  --version           显示版本\n  --help, -h          显示帮助\n\n源码运行：cargo run -p jixue --locked -- --help\n\n界面快捷键：macOS 使用 ⌘1／⌘2 切换工具箱／应用分身，⌘, 打开设置，⌘Q 退出；Windows 和 Linux 使用 Ctrl+1／Ctrl+2、Ctrl+,、Ctrl+Q。\n\n启动界面可跳过登录，主窗口通过头像菜单打开独立设置窗口。\n\n工具箱面向 Windows、macOS 和 Linux；应用分身目前仅支持 macOS，微信适配处于实验阶段。"
                );
                return Ok(());
            }
            Some("--version") => {
                println!("积雪 jixue {} · GPUI Kit 0.9.1", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ => bail!(
                "未知参数：{}；使用 --help 查看用法",
                argument.to_string_lossy()
            ),
        }
    }
    app::run(clone_root)
}
