[简体中文](./README.md) | [English](./README.en.md)

# Jixue (积雪)

[![CI](https://github.com/Jixiangup/jixue/actions/workflows/ci.yml/badge.svg)](https://github.com/Jixiangup/jixue/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

A personal everyday toolbox written in Rust, collecting practical tools and automation workflows. The desktop interface uses **GPUI Kit 0.9.1** and targets Windows, macOS, and Linux.

This is an early-stage project. GitHub Actions is configured for three-platform builds and tests. Local validation currently runs on macOS; Windows and Linux build results and desktop behavior still require actual CI runs and native acceptance.

| Entry point | Purpose | Platform scope |
| --- | --- | --- |
| [Desktop shell](./crates/jixue/README.en.md) | Tool navigation, light/dark appearance, CLI dispatch | Windows, macOS, Linux |
| [App cloning](./crates/app-clone/README.en.md) | Create and launch WeChat clones; synchronize the official version | macOS only, experimental |

Real dual-account login, chat-history retention, and full compatibility across WeChat distribution channels have not been accepted. Read the feature documentation before use. Other systems can open the shell, whose cloning entry explains that the feature is unavailable.

## Run from source

Install Rust stable and the platform's native build dependencies described in the [development guide](./docs/en/development.md). From the repository root:

```sh
cargo run -p jixue --locked
cargo run -p jixue --locked -- --help
```

Startup shows a compact skippable login window. One desktop process manages multiple windows; the avatar menu opens an independent Settings window for appearance and account controls. GitHub login uses runtime dotenv configuration; see [Settings](./crates/settings/README.en.md). Settings sync is not implemented.

## Checks and distribution packages

Branch pushes and pull requests run formatting, Clippy, tests, builds, and CLI smoke checks on standard GitHub-hosted Windows, macOS, and Linux runners.

[Build distribution packages](https://github.com/Jixiangup/jixue/actions/workflows/build.yml) runs manually or on `v*` tag pushes. Download each platform's archive and SHA-256 checksum from the run's Artifacts section within seven days. Packages contain a Windows executable, a macOS `.app`, or a Linux executable and documentation. **Installers, Apple notarization, and Windows publisher signatures are not provided.** The workflow does not automatically publish a GitHub Release.

Standard hosted compute is free for public repositories; larger runners are billed, and artifact/cache storage is subject to allowances. See [GitHub's billing documentation](https://docs.github.com/en/billing/concepts/product-billing/github-actions).

See the [development guide](./docs/en/development.md) for building and packaging, or browse the [documentation index](./docs/README.md).

## Structure and collaboration

```text
Cargo.toml              Virtual Cargo workspace and shared dependencies
Cargo.lock              Shared dependency lockfile
crates/jixue/           Window, navigation, and executable entry point
crates/app-clone/       Cloning UI, commands, and macOS implementation
crates/ui/              Shared presentation using official components
crates/settings/        Appearance and account preferences
crates/auth/            Provider-neutral OAuth and native credentials
crates/auth-github/     GitHub provider adapter
.github/workflows/      Cross-platform checks and package builds
scripts/package.py      Native packaging script
```

Issues and pull requests are welcome. Read the [contribution guide](./docs/en/contributing.md), including the English code and bilingual documentation conventions. Agent rules have one Chinese source in [`.rules`](./.rules). `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, and the Copilot entry point are relative symlinks; editor configurations only direct agents to that source.

Personal configuration and private data may live in the ignored `.local/` directory. Never commit credentials, WeChat data, or generated output. A Wasm host and extension mechanism may be explored later, but neither is implemented and their scope is undecided.

## License

Original Jixue code is available under the [MIT License](./LICENSE). Dependencies and icons retain their own licenses.
