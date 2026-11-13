#[cfg(target_os = "macos")]
mod app;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("错误：{error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn run() -> anyhow::Result<()> {
    anyhow::bail!("积雪桌面端目前仅适配 macOS。");
}

#[cfg(target_os = "macos")]
fn run() -> anyhow::Result<()> {
    use anyhow::{Context, bail, ensure};
    use std::path::PathBuf;

    let mut arguments = std::env::args_os().skip(1).peekable();
    if arguments.peek().is_some_and(|argument| argument == "clone") {
        arguments.next();
        return app_clone::run_cli(arguments.collect());
    }
    let mut clone_root = None;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("gui") => {}
            Some("--data-dir") => {
                ensure!(clone_root.is_none(), "--data-dir 只能指定一次");
                clone_root = Some(PathBuf::from(
                    arguments.next().context("--data-dir 缺少路径")?,
                ));
            }
            Some("--help" | "-h") => {
                println!(
                    "积雪 · 个人工具箱\n\n用法：\n  cargo run -p jixue                      打开工具箱\n  cargo run -p jixue -- gui               打开工具箱\n  cargo run -p jixue -- clone --help      查看应用分身命令\n  cargo run -p jixue -- clone status      检查分身版本\n\n选项：\n  --data-dir <路径>    为界面中的分身功能指定管理目录\n  --version           显示版本\n  --help, -h          显示帮助\n\n界面快捷键：⌘1 工具箱，⌘2 应用分身，⌘Q 退出。分身页面支持 ⌘R 检查更新、⌘N 创建、⌘O 选择微信。\n\n应用分身是工具箱中的实验性功能；当前未实现动态扩展或 Wasm 运行时。"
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
