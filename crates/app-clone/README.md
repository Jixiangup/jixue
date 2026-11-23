[简体中文](./README.md) | [English](./README.en.md)

# 积雪 · 应用分身功能

积雪工具箱的首个功能 crate，使用 [GPUI Kit 0.9.1](https://gpui-kit.com/)。首个适配对象为微信，提供应用选择、分身创建与启动、桌面快捷方式、官方版本检查和手动同步更新，也提供同一套功能的命令行入口。

**微信适配目前是实验性的。** 自动测试使用虚构应用，验证管理与更新流程；尚未完成真实微信双账号登录、聊天记录保留和不同下载渠道的验收。固定应用标识、不清理数据是保留记录的必要条件，不能保证微信未来版本的数据迁移、登录状态或所有系统功能正常。重要记录应先用微信自带功能备份。

## 环境与启动

- macOS；此功能的实现与依赖只在 macOS 编译。Windows／Linux 可运行积雪外壳，但此功能暂未适配。
- Rust stable 和 Cargo。本项目在 Rust 1.99.1 上验证；GPUI 及其依赖较新，不再承诺 Rust 1.85 可构建。
- 安装 Xcode，并完成其首次启动配置；若系统只选择了 Command Line Tools，可在当前命令前指定 `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`。
- 格式与检查需要 `rustfmt`、`clippy`。首次编译会下载 GPUI 的依赖，耗时与占用空间较大。

在仓库根目录运行，无需另外安装：

```sh
cargo run -p jixue --locked
```

默认打开积雪工具箱，再从侧栏或工具入口打开“应用分身”。先确认官方微信的位置，再点击“创建分身…”。弹窗会预填名称、Bundle ID 和应用入口目录，均可自定义；同时展示来源应用、最终入口路径和版本存储目录。点击弹窗中的“创建分身”才会开始复制。失败时保留输入，可修改后重试；取消不会创建分身。创建不会自动登录或启动微信。

首版只接受包标识为 `com.tencent.xinWeChat` 的原版微信，并在创建/更新前检查腾讯开发者签名。默认检查 `/Applications/WeChat.app`、`/Applications/微信.app` 和当前用户的 `Applications/WeChat.app`，也可以在界面选择其他安装位置。官网版与 App Store 版的兼容性需要分别验收。

列表会显示每个分身的名称、编号、Bundle ID、应用入口和当前程序路径。“显示位置…”会在访达中选中该入口，“管理目录…”会打开配置和版本目录。可另行创建桌面快捷方式或将入口拖到 Dock。

分身页面支持 ⌘R 检查更新、⌘N 打开创建表单、⌘O 选择微信，Tab / Shift-Tab 遍历控件，Enter 或空格激活。切换回工具箱保留功能状态，并暂停不可见页面的定时检查。

## 更新与数据

界面打开时及之后每 30 秒检查一次本机官方微信。也可点击“检查更新”。检查同时比较 `CFBundleShortVersionString` 和 `CFBundleVersion`，不访问网络下载客户端。

1. 先通过微信官方渠道或 App Store 更新原版微信。
2. 完全退出需要更新的分身。
3. 在积雪中点击该分身的“更新”。

程序先把官方应用复制到新的版本目录，改写分身标识并重新签名。准备成功后，原子保存当前版本配置，再原子切换稳定的启动入口；如果两步之间进程中断，下次刷新会按已提交的配置修复入口。复制或签名失败时不会切换当前版本。分身运行时拒绝更新，也拒绝将分身降级到较旧的官方版本。

编号由积雪分配，供命令行定位分身。名称和 Bundle ID 在创建时提供默认值，例如 `微信分身 2` 和 `local.jixue.wechat.clone2`，用户可在提交前修改。创建完成后，当前版本不提供改名、改 ID 或迁移入口目录操作；更新会沿用创建时保存的名称、ID 和入口目录。旧配置缺少这些新增字段时继续使用原来的名称与 `WeChat-2.app` 等路径，不会重建或迁移旧分身。桌面快捷方式指向稳定入口，更新无需重新创建。旧版本应用包会保留；本工具不读取、复制或删除聊天数据库、钥匙串或微信用户数据，也不修改原版应用。

### 实际边界

- 首版采用本地临时签名（ad-hoc），不保留绑定腾讯开发者身份的权限，**不能声称副本具有原版的 App Sandbox 隔离**。独立 Bundle ID 也不能作为聊天数据一定隔离的证明，须针对微信版本实测。
- 原版签名、团队身份及系统集成无法由本地签名复现。通知、钥匙串、内置浏览器、小程序等功能可能异常。副本移除了共享等扩展及 URL/文件类型注册，避免抢占原版入口。
- 不会关闭 SIP、Gatekeeper 或清除 quarantine。若系统拒绝启动，界面会展示命令错误；本工具不自动绕过系统安全策略。
- 微信自行更新副本可能破坏分身标识或签名。如果文件版本与配置不一致，会报告异常。首版不提供绕过微信校验、进程注入或二进制补丁。
- “已请求启动”表示 macOS 接受了启动命令，不代表微信成功登录或会持续运行。
- 不自动替换正在使用的分身；不提供聊天数据回滚。微信升级后的数据格式可能不兼容旧版，保留旧应用包不等同于安全降级。

## 命令行与配置

```sh
cargo run -p jixue -- clone --help
cargo run -p jixue -- clone status
cargo run -p jixue -- clone create --source /Applications/WeChat.app
cargo run -p jixue -- clone create --name "工作微信" --bundle-id local.jixue.wechat.work --entry-dir "$HOME/Applications"
cargo run -p jixue -- clone launch 2
cargo run -p jixue -- clone shortcut 2
cargo run -p jixue -- clone update 2
```

自定义入口目录必须已存在；示例中的 `$HOME/Applications` 如不存在，应先自行创建或改为已有目录。名称不含 `.app` 后缀，不能包含 `/`、`:` 或控制字符；ID 使用点分隔的英文、数字或连字符，不能与原版或已有分身重复。创建还检查 Spotlight 可发现的同 ID 应用及同 ID 容器目录，遇到已有身份时拒绝复用。

编号以创建结果为准。命令均在 `clone` 子命令下：`status`（默认）、`create`、`update <编号>`、`launch <编号>`、`shortcut <编号>`。失败返回非零退出码。

| 选项 | 用途 | 默认值 |
| --- | --- | --- |
| `--data-dir <路径>` | 分身配置、版本和入口的管理目录 | `~/Library/Application Support/Jixue/` |
| `--source <路径>` | 选择并记住官方微信位置 | 自动检查常见安装位置 |
| `--name <名称>` | 创建时自定义显示名称和入口文件名 | `微信分身 <编号>` |
| `--bundle-id <ID>` | 创建时自定义固定 Bundle ID | `local.jixue.wechat.clone<编号>` |
| `--entry-dir <路径>` | 创建时选择已有的 `.app` 入口目录，可使用 `~/` | 管理目录下的 `apps/` |
| `--shortcut-dir <路径>` | `shortcut` 命令的输出目录，必须已存在 | `~/Desktop/` |
| `--version` | 显示程序及 GPUI Kit 版本 | — |

使用不同的 `--data-dir` 会建立独立管理配置，但不能作为同一 macOS 用户下的额外隔离机制：默认 Bundle ID 仍按编号生成，自定义 ID 也需要在该用户环境中保持唯一。请固定使用同一个管理目录，不要删除配置后重新创建同编号或同 ID 分身。

默认管理目录内容：

```text
settings.json                 官方来源、固定分身标识及当前版本
manager.lock                  跨进程操作锁
apps/微信分身 2.app             新分身默认的稳定入口（符号链接）
versions/build-*/微信分身 2.app  每次创建或更新生成的完整应用包
```

使用 `--entry-dir` 或表单选择其他目录时，仅把可双击的 `.app` 入口放在那里；实际应用版本仍保存在管理目录的 `versions/`，不是把整份程序直接复制到入口目录。需要改变整个管理及版本存储位置时，可在启动界面或命令行时设置 `--data-dir`；当前不提供已有分身的目录迁移。

聊天数据不属于上述应用包，实际位置由微信及 macOS 决定，首版不探测个人数据。每次更新会保留完整应用副本，因此会增加磁盘占用；当前未提供自动清理和删除功能。不要手动删除当前版本、`settings.json` 或管理目录。快捷方式已被其他文件占用时会报错，不会覆盖。

构建产物默认位于仓库 `target/`；调试时可使用已忽略的 `.local/` 管理目录，例如：

```sh
cargo run -p jixue -- clone --data-dir .local/clone-dev status
```

## 验证

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

自动测试在临时目录中使用虚构应用，覆盖固定身份、多分身编号、构建号比较、更新失败保护、运行中拒绝更新、降级阻止、切换中断后的入口修复、配置损坏与路径校验、快捷方式冲突和跨进程锁。另覆盖自定义名称/ID/入口目录的持久化、同名分身运行状态区分、旧配置更新兼容和本地化名称。界面集成测试覆盖默认值预览、取消、非法输入纠正、失败后保留输入和真实控件提交。测试不会登录微信或操作真实聊天数据。

已在本机 App Store 版微信 4.1.15（构建号 270115）上验证真实应用包的复制、分身标识改写、本地重新签名及 `codesign --verify --deep --strict` 校验。测试副本位于临时目录，完成后已清理；原版应用未改动，副本未启动或登录。这项检查不等同于聊天与登录兼容性验收。

真实微信验收至少需要：两个账号同时登录，确认各自数据位置；退出并重启分身，确认记录；原版更新后同步分身，检查记录及登录状态；分别检查所需的通知、小程序和文件传输等功能。在完成这些步骤前，请把它视为基础项目和实验性适配。

公开边界为 [app_clone.rs](./src/app_clone.rs)，界面与业务分别位于 [clone_view.rs](./src/clone_view.rs)、[clone_manager.rs](./src/clone_manager.rs)，创建表单位于 [create_clone_form.rs](./src/create_clone_form.rs)，命令行入口位于 [cli.rs](./src/cli.rs)。它们不依赖应用外壳。GPUI Kit 使用方式参考[官方入门文档](https://gpui-kit.com/docs/)。
