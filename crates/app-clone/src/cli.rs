pub(crate) fn run(arguments: Vec<std::ffi::OsString>) -> anyhow::Result<()> {
    use crate::clone_manager::{CloneManager, CreateOptions, home_directory};
    use anyhow::{Context, bail, ensure};
    use std::{ffi::OsString, path::PathBuf};

    let mut arguments = arguments.into_iter();
    let mut root = None;
    let mut source = None;
    let mut shortcut_directory = None;
    let mut create_options = CreateOptions::default();
    let mut positional: Vec<OsString> = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--help" | "-h") => {
                println!(
                    "积雪 · 应用分身（微信实验性适配）\n\n用法：cargo run -p jixue -- clone [选项] [命令] [编号]\n\n命令：\n  status             检查官方版本和已有分身\n  create             创建一个新分身，不自动启动\n  update <编号>      更新已退出的分身，保留旧应用包，不清理用户数据\n  launch <编号>      请求启动指定分身\n  shortcut <编号>    创建桌面快捷方式，不覆盖其他文件\n\n选项：\n  --data-dir <路径>      自定义分身管理目录\n  --source <路径>        选择官方 WeChat.app 并记住位置\n  --shortcut-dir <路径>  指定快捷方式目录（默认桌面）\n  --name <名称>          自定义分身名称\n  --bundle-id <ID>       自定义分身 ID，创建后保持固定\n  --entry-dir <路径>     自定义 .app 入口目录，必须已存在\n  --help, -h            显示帮助\n  --version             显示版本\n\n示例：\n  cargo run -p jixue\n  cargo run -p jixue -- clone status\n  cargo run -p jixue -- clone create --source /Applications/WeChat.app\n  cargo run -p jixue -- clone update 2\n\n分身需本地重新签名，部分系统功能可能不可用。真实微信双账号及聊天记录保留仍需实测。"
                );
                return Ok(());
            }
            Some("--version") => {
                println!("jixue {} · GPUI Kit 0.9.1", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some("--data-dir") => {
                root = Some(PathBuf::from(
                    arguments.next().context("--data-dir 缺少路径")?,
                ))
            }
            Some("--source") => {
                source = Some(PathBuf::from(
                    arguments.next().context("--source 缺少路径")?,
                ))
            }
            Some("--shortcut-dir") => {
                shortcut_directory = Some(PathBuf::from(
                    arguments.next().context("--shortcut-dir 缺少路径")?,
                ))
            }
            Some("--name") => {
                create_options.name = Some(
                    arguments
                        .next()
                        .context("--name 缺少名称")?
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("分身名称必须是有效文本"))?,
                )
            }
            Some("--bundle-id") => {
                create_options.bundle_id = Some(
                    arguments
                        .next()
                        .context("--bundle-id 缺少 ID")?
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("分身 ID 必须是有效文本"))?,
                )
            }
            Some("--entry-dir") => {
                create_options.entry_directory = Some(PathBuf::from(
                    arguments.next().context("--entry-dir 缺少路径")?,
                ))
            }
            Some(value) if value.starts_with('-') => {
                bail!("未知选项：{value}；使用 --help 查看用法")
            }
            _ => positional.push(argument),
        }
    }
    let command = positional
        .first()
        .map(|value| value.to_str().context("命令必须是有效文本"))
        .transpose()?
        .unwrap_or("status");
    let expects_slot = matches!(command, "update" | "launch" | "shortcut");
    ensure!(
        matches!(
            command,
            "status" | "create" | "update" | "launch" | "shortcut"
        ),
        "未知命令：{command}；使用 --help 查看用法"
    );
    ensure!(
        positional.len() <= if expects_slot { 2 } else { 1 },
        "命令参数过多"
    );
    let slot = if expects_slot {
        let value = positional
            .get(1)
            .and_then(|value| value.to_str())
            .context("缺少有效的分身编号，例如 update 2")?
            .parse::<u32>()
            .context("分身编号必须是大于等于 2 的整数")?;
        ensure!(value >= 2, "分身编号从 2 开始，原微信不由本工具管理");
        Some(value)
    } else {
        None
    };
    ensure!(
        shortcut_directory.is_none() || command == "shortcut",
        "--shortcut-dir 仅用于 shortcut 命令"
    );
    ensure!(
        command == "create"
            || (create_options.name.is_none()
                && create_options.bundle_id.is_none()
                && create_options.entry_directory.is_none()),
        "--name、--bundle-id 和 --entry-dir 仅用于 create 命令"
    );
    let root = match root {
        Some(path) => path,
        None => CloneManager::default_root()?,
    };
    let manager = CloneManager::new(root)?;
    if let Some(path) = source {
        manager.select_source(path)?;
    }
    match command {
        "status" => {
            let snapshot = manager.snapshot()?;
            println!("管理目录：{}", snapshot.management_directory.display());
            if let Some(source) = snapshot.source {
                println!(
                    "官方微信：{} · {}",
                    source.version.display(),
                    source.path.display()
                );
            }
            if let Some(problem) = snapshot.source_problem {
                println!("官方微信：{problem}");
            }
            for status in snapshot.clones {
                println!(
                    "编号 {} · ID：{}",
                    status.record.slot, status.record.bundle_id
                );
                println!(
                    "{} · {} · {}{}",
                    status.record.name(),
                    status.record.version.display(),
                    if status.running {
                        "运行中"
                    } else {
                        "未运行"
                    },
                    if status.update_available {
                        " · 可更新"
                    } else {
                        ""
                    }
                );
                println!(
                    "  应用入口：{}\n  当前程序：{}",
                    status.entry_path.display(),
                    status.application_path.display()
                );
                if let Some(problem) = status.problem {
                    println!("  需处理：{problem}");
                }
            }
        }
        "create" => {
            let record = manager.create(create_options)?;
            println!(
                "已创建{}，尚未启动。\n编号：{}\nID：{}\n应用入口：{}\n管理目录：{}",
                record.name(),
                record.slot,
                record.bundle_id,
                manager.entry_path(&record).display(),
                manager.management_directory().display()
            );
        }
        "update" => {
            manager.update(slot.context("缺少分身编号")?)?;
            println!("更新完成；旧应用包已保留，未清理用户数据。");
        }
        "launch" => {
            manager.launch(slot.context("缺少分身编号")?)?;
            println!("已请求启动，请确认微信窗口正常出现。");
        }
        "shortcut" => {
            let directory = match shortcut_directory {
                Some(path) => path,
                None => home_directory()?.join("Desktop"),
            };
            println!(
                "快捷方式：{}",
                manager
                    .shortcut(slot.context("缺少分身编号")?, &directory)?
                    .display()
            );
        }
        _ => bail!("不支持的命令"),
    }
    Ok(())
}
