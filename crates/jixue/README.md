# 积雪 · 应用外壳

积雪（`jixue`）是个人日常工具箱。这个 crate 只负责程序入口、原生窗口、菜单、外观和功能导航。当前唯一功能是 [应用分身](../app-clone/README.md)，其业务状态和实现独立放在 `app-clone` crate 中。

## 环境与运行

目前桌面端只适配 macOS，需要 Rust stable、Cargo 和 Xcode；已在 Rust 1.99.1 上验证。GPUI Kit 版本固定为 0.9.1。依赖版本与本地 crate 路径统一维护在根 `[workspace.dependencies]`，本 crate 使用 `{ workspace = true }` 继承。

无需单独安装，在仓库根目录运行：

```sh
cargo run -p jixue --locked
cargo run -p jixue -- --help
```

界面默认进入工具箱；使用原生侧栏或工具入口打开功能。快捷键：⌘1 工具箱、⌘2 应用分身、⌘Q 退出。原生“外观”菜单支持浅色与深色。功能页面使用同一窗口 Root，保留各自实体和状态，不重复初始化 GPUI。

侧栏直接组合官方 `Sidebar`、`SidebarHeader`、`SidebarMenu`、`SidebarMenuItem` 和 `SidebarFooter`，沿用默认菜单几何与 `.active(...)` 选中状态。当前 GPUI Kit 0.9.1 的菜单项不参与 Tab 遍历，键盘导航使用 ⌘1／⌘2 或原生“前往”菜单；页面内按钮仍支持 Tab。

分身命令位于单独的命令空间，例如：

```sh
cargo run -p jixue -- clone --help
cargo run -p jixue -- clone status
```

界面调试可用 `--data-dir <路径>` 指定分身管理目录：

```sh
cargo run -p jixue -- --data-dir .local/clone-dev
```

外壳没有业务文件输出，构建产物默认在根 `target/`。应用分身的配置、数据位置与已知限制见该功能说明。

## 当前边界

```text
jixue                     窗口、菜单、导航、CLI 分发
└── app-clone              分身视图、命令、状态、macOS 适配
```

这两个 crate 是编译期的功能边界，尚未实现动态扩展、Wasm runtime host、扩展清单或权限协议。未来是否让“应用分身”整体成为扩展，或只让微信等应用适配成为扩展，尚未决定；当前不为这个选择增加接口或运行时依赖。

开发前读取官方 `gpui-kit` 与 `gpui-kit-design-guides` skills，来源为 [GPUI Kit skills](https://github.com/longbridge/gpui-kit/tree/main/skills)。通用项目约定统一见根 [`.rules`](../../.rules)。

验证命令：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

界面集成测试使用官方 `gpui-kit` 的 `test-support`，通过真实控件的点击与按键验证导航、状态保留、不可用状态和错误恢复，并检查较大字号及浅色／深色下的控件边界。已另行打开原生窗口核对工具箱与分身页面；真实微信登录和聊天记录保留仍需用户验收。
