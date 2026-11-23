[简体中文](./README.md) | [English](./README.en.md)

# 共用界面

此库为积雪的工具箱、应用分身和设置页提供共用页面宽度、标题、页头与窗口标题栏组合，不包含业务状态、账号或磁盘配置。

- 依赖 GPUI Kit 0.9.1，环境要求见[开发指南](../../docs/zh-CN/development.md)。
- 页面操作使用官方 Toolbar；TitleBar 保留窗口行为。控件继续直接使用官方类型，不逐个重新包装。
- 库无独立运行入口、配置或文件输出。在仓库根目录运行 cargo run -p jixue --locked 查看实际页面。
- 检查：cargo clippy -p ui --all-targets --locked -- -D warnings。
