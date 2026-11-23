[简体中文](./README.md) | [English](./README.en.md)

# 积雪（jixue）

[![持续集成](https://github.com/Jixiangup/jixue/actions/workflows/ci.yml/badge.svg)](https://github.com/Jixiangup/jixue/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

一个用 Rust 编写的个人日常工具箱，逐步积累顺手的小工具和自动化流程。桌面界面使用 **GPUI Kit 0.9.1**，面向 Windows、macOS 和 Linux。

项目处于早期阶段。三平台构建与测试已配置 GitHub Actions；当前本地验证环境是 macOS，Windows、Linux 的实际构建及桌面运行情况需结合 Actions 和实机验收确认。

| 入口 | 用途 | 平台范围 |
| --- | --- | --- |
| [积雪桌面端](./crates/jixue/README.md) | 工具导航、浅色／深色外观、命令行分发 | Windows、macOS、Linux |
| [应用分身](./crates/app-clone/README.md) | 创建、启动微信分身，同步官方版本 | 仅 macOS，实验阶段 |

应用分身尚未完成真实微信双账号登录、聊天记录保留和不同下载渠道的完整验收，使用前请阅读功能说明。其他平台可以打开工具箱，分身入口会说明暂未适配。

## 从源码运行

安装 Rust stable 和对应平台的原生构建依赖，详见[开发指南](./docs/zh-CN/development.md)。在仓库根目录运行：

```sh
cargo run -p jixue --locked
cargo run -p jixue --locked -- --help
```

默认先显示可跳过的紧凑登录窗口，进入后使用本地工具。桌面程序采用单进程多窗口；头像菜单打开独立的“设置”窗口，外观与账号集中在其中。GitHub 登录通过运行时 .env 配置；见[设置说明](./crates/settings/README.md)。设置同步尚未实现。

## 自动检查与分发包

每次分支推送和 Pull Request 都会在 GitHub 官方的 Windows、macOS、Linux runner 上执行格式检查、Clippy、测试、构建和命令行冒烟验证。

[构建分发包](https://github.com/Jixiangup/jixue/actions/workflows/build.yml)支持手动运行，推送 `v*` 标签也会触发。完成后从运行记录的 Artifacts 下载对应系统压缩包与 SHA-256 校验文件，保留 7 天。分发包包含 Windows 可执行文件、macOS `.app` 或 Linux 可执行文件及说明，**目前没有安装器、Apple 公证或 Windows 发布者签名**。工作流不会自动发布 GitHub Release。

公开仓库使用标准 GitHub 托管 runner 的计算免费；大规格 runner 收费，产物与缓存还需遵守存储配额。以 [GitHub 官方计费说明](https://docs.github.com/en/billing/concepts/product-billing/github-actions)为准。

使用与打包方式见[开发指南](./docs/zh-CN/development.md)。

完整使用与贡献文档见[文档目录](./docs/README.md)。

## 项目结构与协作

```text
Cargo.toml              虚拟 Cargo workspace 与统一依赖
Cargo.lock              统一依赖锁文件
crates/jixue/           桌面窗口、导航与程序入口
crates/app-clone/       应用分身视图、命令和 macOS 实现
crates/ui/              官方组件组合与共用页面布局
crates/settings/        外观偏好与账号设置
crates/auth/            通用 OAuth 2.0 协议与凭据能力
crates/auth-github/     GitHub 提供方适配
.github/workflows/      跨平台检查与分发包构建
scripts/package.py      本机分发包打包脚本
```

欢迎通过 Issue 反馈问题或提交 Pull Request，参与前请阅读[贡献说明](./docs/zh-CN/contributing.md)。项目级智能体规则统一维护在 [`.rules`](./.rules)，`AGENTS.md`、`CLAUDE.md`、`GEMINI.md` 和 Copilot 入口通过相对符号链接引用，编辑器配置仅负责引导读取。

个人配置和私有数据可放在已忽略的 `.local/`，不要提交凭据、微信数据或本地生成产物。未来可能探索 Wasm host 与扩展机制，目前尚未实现，也未确定扩展粒度。

## 开源协议

积雪的原创代码采用 [MIT License](./LICENSE)。第三方依赖与图标仍遵循各自许可证。
