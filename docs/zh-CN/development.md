[中文](./development.md) | [English](../en/development.md)

# 开发与分发

## 本机构建环境

使用 Rust stable、Cargo、`rustfmt` 和 `clippy`。当前 macOS 本地验证使用 Rust 1.99.1，CI 使用运行时的 stable，不承诺更早的最低 Rust 版本。依赖固定在 `Cargo.lock`，命令使用 `--locked`。

```sh
rustup toolchain install stable --profile minimal --component rustfmt --component clippy
```

- **macOS**：安装完整 Xcode，并完成首次启动配置。若默认选中了 Command Line Tools，可为构建命令设置 `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`。
- **Windows**：使用 Rust MSVC 工具链，安装 Visual Studio 2022 Build Tools 的“使用 C++ 的桌面开发”以及 Windows SDK。发行构建需要 SDK 自带的 `fxc.exe`；GPUI 会自动查找，也可通过 `GPUI_FXC_PATH` 指定。
- **Linux**：当前 CI 基线是 Ubuntu 24.04，构建包含 X11 与 Wayland 后端。安装以下依赖，其他发行版使用等价软件包：

```sh
sudo apt-get update
sudo apt-get install -y \
  build-essential clang cmake pkg-config \
  libasound2-dev libfontconfig1-dev libfreetype6-dev \
  libwayland-dev libx11-dev libx11-xcb-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libxrandr-dev \
  libxi-dev libxcursor-dev libxinerama-dev libgl1-mesa-dev \
  libvulkan-dev
```

Linux 桌面运行需要有效的 X11／Wayland 会话与可用的 Vulkan 图形驱动。无图形会话的服务器可以运行 `--help`、`--version`；CI 的无头界面测试不证明图形驱动或窗口系统兼容性。

```sh
cargo run -p jixue --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p jixue --release --locked
```

Cargo 默认输出在 `target/`，也可以通过标准 `CARGO_TARGET_DIR` 配置。工具箱外壳可在三平台构建；应用分身依赖及实现只在 macOS 编译。Windows／Linux 中的分身入口展示支持情况，`clone` 命令和 `--data-dir` 返回中文错误与非零退出码。

## GitHub Actions

- [ci.yml](../../.github/workflows/ci.yml)：分支推送、PR、手动运行时，在 Ubuntu 24.04、Windows Server 2022、macOS 15 执行格式检查、Clippy、测试、桌面构建和帮助／版本命令。
- [build.yml](../../.github/workflows/build.yml)：手动运行或推送 `v*` 标签时，测试后构建本机发行版本并打包。产物名包含版本、系统和实际 CPU 架构，不交叉编译，也不默认生成通用二进制。
- 两套工作流共用[环境准备](../../.github/actions/setup-rust/action.yml)，只缓存 Cargo 依赖下载，不缓存体积较大的构建目录。产物保留 7 天。

工作流只请求读取仓库内容的权限，不使用发布凭据。PR 使用 `pull_request` 触发，避免以 `pull_request_target` 执行外部贡献代码。分发包保存在对应运行记录的 Artifacts 中，不自动创建公开 Release。

公开仓库的标准托管 runner 计算免费；大规格 runner 与超出免费配额的存储可能计费，见 [GitHub 官方说明](https://docs.github.com/en/billing/concepts/product-billing/github-actions)。首次在 GitHub 运行后检查三平台结果；本地通过不能替代其他平台的构建与实机验证。

## 本机打包

打包使用 Python 3.9 或更新版本的标准库，以及 Cargo 元数据。默认读取 Cargo 的目标目录，因此兼容 `CARGO_TARGET_DIR`。

```sh
cargo build -p jixue --release --locked
python3 scripts/package.py
```

Windows 可使用 `python scripts/package.py`。输出在被 Git 忽略的 `dist/`；通过 `--output <目录>` 改变输出目录，通过 `--binary <文件>` 指定已构建的本机可执行文件。脚本拒绝覆盖同名分发包及校验文件，失败返回非零退出码。

| 系统 | 分发包 | 启动方式 |
| --- | --- | --- |
| macOS | `.zip`，包含 `积雪.app`，使用本地临时签名 | 解压后打开 `.app`；命令行为 `积雪.app/Contents/MacOS/jixue --help` |
| Windows | `.zip`，包含 `jixue.exe` | 解压后运行 `jixue.exe` |
| Linux | `.tar.gz`，包含 `jixue`，保留执行权限 | 解压后运行 `./jixue` |

压缩包旁会生成 `.sha256` 文件；包内附 MIT 协议、项目和功能说明。macOS 临时签名不是 Apple 开发者签名或公证，Windows 也没有发布者签名，下载后可能收到系统信任提示。本项目不会自动修改系统安全策略。

Linux 产物链接系统库，不是可用于任意发行版的静态包；优先在 Ubuntu 24.04 或兼容环境使用。本轮未制作 DMG、MSI、AppImage 或自动更新渠道。

## 设置与 GitHub 登录

共用布局、设置页面与账号授权分别位于 crates/ui、crates/settings、crates/auth 和 crates/auth-github。运行时配置、外观输出和登录步骤见[设置说明](../../crates/settings/README.md)。根 .env 只用于本地配置，已被 Git 忽略；分发包只携带空的 .env.example，不包含本机 .env。

使用 JIXUE_ENV_FILE 指定其他位置的 dotenv，JIXUE_CONFIG_DIR 指定外观配置目录。测试和界面预览应指定临时配置，避免改动个人偏好。GitHub Client ID 不编译进二进制；发行包运行时仍需配置。设置同步尚未实现。

## 桌面窗口调试

启动、主窗口与设置窗口由同一进程管理。默认先显示可跳过的紧凑登录界面；主窗口的头像菜单和 ⌘,／Ctrl+, 打开单实例设置窗口，内容使用官方 Settings。GUI 单实例锁位于配置目录 desktop.lock；测试使用不同 JIXUE_CONFIG_DIR。第二次启动当前只报告已有实例，不向原进程转发激活请求。
