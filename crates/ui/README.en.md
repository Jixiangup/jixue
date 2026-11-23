[简体中文](./README.md) | [English](./README.en.md)

# Shared UI

Shared content width, headings, page headers, and title-bar composition for the toolbox, cloning, and settings. This crate owns no domain state, accounts, or disk configuration.

Uses GPUI Kit 0.9.1; see the [development guide](../../docs/en/development.md) for native requirements. Official Toolbar arranges page commands; TitleBar retains window semantics. Other controls remain official types without redundant wrappers.

No standalone entry point, configuration, or file output. Run cargo run -p jixue --locked to view consuming pages. Check with cargo clippy -p ui --all-targets --locked -- -D warnings.
