[中文](../zh-CN/contributing.md) | [English](./contributing.md)

# Contributing

Jixue is a personal everyday toolbox written in Rust. Reports of practical needs, reproducible bugs, and maintainable small tools are welcome. Original contributions use the [MIT License](../../LICENSE).

## Reporting issues

Include your operating system, CPU architecture, Jixue version, reproduction steps, expected behavior, and actual result. Remove account details, tokens, personal paths, and chat content from logs and screenshots. For app cloning, include the WeChat distribution channel and version. Do not upload real chat data.

## Getting started

See the [development guide](./development.md) for platform dependencies, builds, and packaging. The repository is a virtual Cargo workspace. `crates/jixue/` owns the application shell; feature crates live under `crates/`. App cloning currently supports macOS only. The shell must remain buildable on other platforms and explain unavailable capabilities.

Keep dependency versions and local paths in the root `Cargo.toml`; members inherit them with `{ workspace = true }`. Retain `Cargo.lock`. Introduce shared abstractions only for existing repeated needs.

## Code and interface conventions

- Prioritize correctness and clarity over unmeasured performance optimization. Keep changes focused.
- Use English for filenames, identifiers, comments, Rust API documentation, and internal logs. Product copy defaults to Chinese; localization test data may contain Chinese.
- Comments explain non-obvious reasons and constraints, rather than describing file organization or restating code.
- Propagate production errors without `unwrap()` or `expect()`. Never silently discard failures. Assertions are appropriate in tests.
- Compose official GPUI Kit components for title bars, sidebars, menus, forms, and dialogs. Read the [GPUI Kit skills](https://github.com/longbridge/gpui-kit/tree/main/skills) before UI changes. Do not describe a custom imitation as an official component.
- Verify keyboard access, focus restoration, empty and error states, light and dark themes, minimum window size, and larger text.

## Validation and pull requests

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Add behavior tests according to risk, using temporary directories and fictional data. Contributors should not need real WeChat accounts. Describe the problem, final behavior, validation, and platform limitations in your PR, and check the three-platform CI results. Include real window screenshots for UI changes; successful compilation is not design acceptance.

`README.md` is Chinese by default; `README.en.md` is the English entry point. Documentation lives in `docs/zh-CN/` and `docs/en/`. Update the relevant translations when usage, configuration, or limitations change. Code comments do not need parallel translations.

Report automated checks separately from manual acceptance. Never claim that an unrun command, untested platform, or real-account workflow has been verified.

## Agents and licensing

Agents read the single Chinese rule source in [`.rules`](../../.rules). An English rule copy is not required for contributions; this guide is the English-facing convention reference. Keep the rule entry points as symlinks.

Do not commit credentials, personal data, caches, or build output, and leave unrelated changes alone. Preserve attribution and licenses for third-party code and icons. Original contributions are provided under the project's MIT license.
