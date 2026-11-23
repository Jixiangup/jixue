[简体中文](./README.md) | [English](./README.en.md)

# 积雪 · 应用外壳

积雪（`jixue`）是个人日常工具箱。这个 crate 负责程序入口、原生窗口、菜单和功能导航。共用布局位于 ui，外观与账号位于 settings，GitHub 授权位于 auth-github，通用 OAuth 能力位于 auth。当前唯一功能是 [应用分身](../app-clone/README.md)，其业务状态和实现独立放在 `app-clone` crate 中。

## 环境与运行

桌面外壳面向 Windows、macOS 和 Linux，平台构建依赖见[开发指南](../../docs/zh-CN/development.md)。当前本地验证环境为 macOS、Rust 1.99.1，其他系统的构建结果需由 GitHub Actions 确认。GPUI Kit 版本固定为 0.9.1。依赖版本与本地 crate 路径统一维护在根 `[workspace.dependencies]`，本 crate 使用 `{ workspace = true }` 继承。

无需单独安装，在仓库根目录运行：

```sh
cargo run -p jixue --locked
cargo run -p jixue -- --help
```

默认先打开 440 × 500 的欢迎／登录窗口。可以授权 GitHub，或点击“先在本地使用”；授权成功／跳过后打开 1080 × 720 主窗口并关闭欢迎窗口。本地工具不要求登录，设置同步尚未实现。进入后使用侧栏或工具入口打开功能。快捷键：⌘1 工具箱、⌘2 应用分身、⌘Q 退出。Windows／Linux 使用 Ctrl+1、Ctrl+2、Ctrl+Q。主题选择位于“设置 → 外观”，支持跟随系统、浅色与深色，选择后保存在本机。点击侧栏底部头像打开账号菜单，选择“设置…”；⌘,／Ctrl+, 同样打开独立设置窗口（默认 800 × 620）。重复打开将置前已有窗口。⌘W／Ctrl+W 关闭设置，主窗口继续使用。标题栏不放置主题切换。同一进程统一管理各窗口，每个窗口各有 Root；主窗口内的功能实体与状态保留，不重复初始化 GPUI。

外壳直接组合官方 TitleBar、Toolbar、Sidebar、SidebarHeader、SidebarGroup、SidebarMenu、SidebarMenuItem 和 SidebarFooter。头像与菜单使用官方 Avatar、DropdownMenu，设置窗口使用官方 Settings 系列。窗口选项以 `TitleBar::window_options()` 为基础，保留拖动、双击与平台窗口按钮行为；内容分组使用官方 `GroupBox`。侧栏沿用默认菜单几何与 `.active(...)` 选中状态。当前 GPUI Kit 0.9.1 的菜单项不参与 Tab 遍历，键盘导航使用 ⌘1／⌘2 或原生“前往”菜单；页面内按钮仍支持 Tab。

应用分身仅在 macOS 可用；其他平台显示支持情况，不初始化分身目录或运行 macOS 命令。分身命令位于单独的命令空间，例如：

```sh
cargo run -p jixue -- clone --help
cargo run -p jixue -- clone status
```

界面调试可用 `--data-dir <路径>` 指定分身管理目录：

```sh
cargo run -p jixue -- --data-dir .local/clone-dev
```

外观配置与 GitHub 登录的环境变量、凭据存储及输出位置见[设置说明](../settings/README.md)。构建产物默认在根 target/。应用分身的配置、数据位置与已知限制见该功能说明。

## 当前边界

```text
jixue                     窗口、菜单、导航、CLI 分发
├── app-clone              分身视图、命令、状态、macOS 适配
├── settings               外观偏好与提供方无关的账号页面
│   └── auth               OAuth 2.0 协议与凭据能力
├── auth-github            GitHub 具体适配，由外壳注入
└── ui                     共用页面布局与官方组件组合
```

这些 crate 是编译期的功能边界，尚未实现动态扩展、Wasm runtime host、扩展清单或权限协议。未来是否让“应用分身”整体成为扩展，或只让微信等应用适配成为扩展，尚未决定；当前不为这个选择增加接口或运行时依赖。

开发前读取官方 `gpui-kit` 与 `gpui-kit-design-guides` skills，来源为 [GPUI Kit skills](https://github.com/longbridge/gpui-kit/tree/main/skills)。通用项目约定统一见根 [`.rules`](../../.rules)。

验证命令：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

界面集成测试使用官方 `gpui-kit` 的 `test-support`，通过真实控件的点击与按键验证导航、状态保留、不可用状态和错误恢复，并检查较大字号及浅色／深色下的控件边界。已另行打开原生窗口核对工具箱与分身页面；真实微信登录和聊天记录保留仍需用户验收。

原创代码使用根目录的 [MIT License](../../LICENSE)，分发包构建见[开发指南](../../docs/zh-CN/development.md)。

## 进程与窗口生命周期

多个窗口共用同一个桌面进程与账号实体，不创建窗口子进程。关闭主窗口退出整个桌面应用；单独关闭设置不退出。默认每次启动显示欢迎窗口，保存过凭据时可点击“恢复本机登录”；跳过只取消当前等待中的设备授权，不删除已有本机凭据。

配置目录中的 desktop.lock 用于 GUI 单实例保护；相同配置目录的第二次启动会提示已有实例，不会再开进程运行界面。当前尚未实现把第二次启动请求通过 IPC 转发并激活原窗口。不同 JIXUE_CONFIG_DIR 可用于隔离测试实例。CLI 帮助和分身命令不取得桌面锁。
