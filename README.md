# 积雪（jixue）· 个人工具箱

用于积累个人日常使用的脚本、小工具和自动化流程。项目说明、工具帮助和智能体协作默认使用简体中文。

项目使用 Rust 和 Cargo workspace 管理工具，桌面界面使用 **GPUI Kit 0.9.1**，目前适配 macOS。主程序 [`crates/jixue`](./crates/jixue/) 负责窗口、菜单和功能导航。

当前功能为 [`crates/app-clone`](./crates/app-clone/) 中的应用分身，微信适配处于实验阶段，真实双账号登录与聊天记录保留尚需验收。运行方式见[主程序说明](./crates/jixue/README.md)，功能细节见[应用分身说明](./crates/app-clone/README.md)。未来可能探索 Wasm host 与扩展机制，目前尚未实现或确定扩展粒度。

## Rust workspace

环境要求：macOS、Rust stable、Xcode，检查时需有 `rustfmt` 和 `clippy` 组件。当前在 Rust 1.99.1 上验证，具体要求见主程序说明。

根目录是虚拟 workspace，仅负责管理成员，不定义包，也不放置 `src/`。`Cargo.toml` 通过 `members = ["crates/jixue", "crates/app-clone"]` 显式列出成员；`default-members` 指定在根目录执行 Cargo 命令时默认操作的包，目前为 `jixue`。所有依赖版本和本地路径集中维护在根 `[workspace.dependencies]`，成员通过 `{ workspace = true }` 继承。各成员共用根目录的 `Cargo.lock` 和构建目录（默认为 `target/`），其中 `Cargo.lock` 应纳入版本控制，`target/` 已被忽略。

```text
Cargo.toml              workspace 配置
Cargo.lock              统一依赖锁文件
crates/
├── jixue/              应用外壳
│   ├── Cargo.toml
│   ├── README.md
│   └── src/main.rs
└── app-clone/          应用分身功能
    ├── Cargo.toml
    ├── README.md
    └── src/app_clone.rs
```

在仓库根目录打开工具箱：

```sh
cargo run -p jixue
```

检查整个 workspace：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

后续添加独立 Rust 命令行工具时，可在仓库根目录执行以下命令（`file-organizer` 是待创建的示例名称）：

```sh
cargo new --bin --vcs none crates/file-organizer
cargo run -p file-organizer
```

`cargo new` 会自动将新包路径追加到根 `Cargo.toml` 的 `workspace.members`；手动创建或移入的包需要自行登记。成员逐个列出，例如 `members = ["crates/jixue", "crates/file-organizer"]`。新建工具仍需实现自己的中文帮助，并在工具目录提供中文说明。

## 统一规则

**所有项目级智能体规则只维护在 [`.rules`](./.rules) 中。** 修改沟通语言、开发习惯、目录约定、验证方式等通用要求时，只修改这个文件。

其他规则文件只承担适配和引用作用：

| 智能体或编辑器 | 规则入口 | 引用方式 |
| --- | --- | --- |
| 读取 AGENTS.md 的智能体 | [AGENTS.md](./AGENTS.md) | 符号链接 → `.rules` |
| Claude Code | [CLAUDE.md](./CLAUDE.md) | 符号链接 → `.rules` |
| Gemini CLI | [GEMINI.md](./GEMINI.md) | 符号链接 → `.rules` |
| Cursor | [.cursor/rules/project.mdc](./.cursor/rules/project.mdc) | 常驻规则，通过 `@.rules` 提示读取 |
| GitHub Copilot | [.github/copilot-instructions.md](./.github/copilot-instructions.md) | 符号链接 → `../.rules` |
| Windsurf | [.windsurf/rules/project.md](./.windsurf/rules/project.md) | 常驻规则，要求先读取 `.rules` |

普通 Markdown 入口使用真正的相对符号链接，读取时直接得到 `.rules` 的完整内容，无需 `@` 导入，也无需让智能体再读取一次引用文件。链接不是内容写着 `.rules` 的普通文本文件；Git 将其记录为符号链接，GitHub 会显示相应的链接图标。相对目标使链接在仓库移动或克隆后仍能使用。

```text
AGENTS.md                       → .rules
CLAUDE.md                       → .rules
GEMINI.md                       → .rules
.github/copilot-instructions.md → ../.rules
```

请直接修改 `.rules`；通过上述任一链接编辑内容，也会修改同一份规则。不要将链接覆盖为普通文件。

Cursor 和 Windsurf 的入口保留各自的触发配置及一句读取指令。Cursor 规则中的 `@文件` 是文件引用，不会自动展开内容，因此仍明确要求先读取。

使用符号链接需要本地文件系统和客户端支持。这里已检查链接类型、相对目标和读取内容一致性，尚未在各客户端逐一运行验证。新会话中可以要求智能体先说明已读取的规则文件，确认加载情况。

如果所用工具没有识别入口，可以直接发送：

```text
请先完整读取仓库根目录的 .rules，并按其中的中文项目约定完成接下来的任务。
```

## 添加工具

Rust 包统一放在 `crates/`；其他目录按实际需求创建：

```text
crates/<包英文名称>/    Rust 包及其中文说明（已有 crates/jixue）
tools/<工具英文名称>/   其他独立工具的代码、配置样例和中文说明
scripts/               仓库级开发与维护脚本
docs/                  跨工具的中文说明
tests/                 按需添加的跨工具测试
examples/              可以公开的示例
```

每个工具的中文说明至少包含：用途、环境要求、安装方式、可复制的运行示例、配置项和输出位置。工具优先使用 Rust，简单脚本可按需选择更合适的语言；有实际需要时再引入依赖和共享模块。

可以直接向智能体描述需求，例如：

```text
请按 .rules 为我添加一个批量整理本地文件的 Rust 工具，放在 crates/file-organizer/。
请提供中文帮助、预览模式、配置示例和使用说明，并验证基本行为。
```

## 基础文件

- [`.editorconfig`](./.editorconfig)：统一 UTF-8、LF 换行和基础缩进约定。
- [`.gitignore`](./.gitignore)：忽略本地配置、常见缓存、依赖和临时产物，保留配置样例。
- `.local/`：可按需创建，用来存放个人数据和私有配置，已被 Git 忽略。

后续新增工具时，在本说明中补充真实的工具入口和运行方式。
