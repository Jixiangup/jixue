[简体中文](./README.md) | [English](./README.en.md)

# Jixue application shell

This crate owns the executable entry point, window, menus, appearance, and navigation for the Jixue toolbox. The current feature, [app cloning](../app-clone/README.en.md), owns its own business state in the `app-clone` crate.

## Requirements and usage

The shell targets Windows, macOS, and Linux. See the [development guide](../../docs/en/development.md) for platform dependencies. Local validation uses macOS and Rust 1.99.1; other platforms still need actual GitHub Actions results and desktop acceptance. GPUI Kit is pinned to 0.9.1, with dependency versions and local crate paths inherited from the workspace.

From the repository root:

```sh
cargo run -p jixue --locked
cargo run -p jixue --locked -- --help
```

Startup opens a compact 440 × 500 welcome/login window. Authorize GitHub or choose local use; successful authorization or skipping opens the 1080 × 720 main window and closes welcome. Local tools do not require an account. Settings sync is not implemented. Use the sidebar or a tool entry to open a feature. macOS shortcuts: Command+1 for the toolbox, Command+2 for app cloning, Command+Q to quit. Windows/Linux use Control+1, Control+2, and Control+Q. Appearance is under Settings / Appearance, with System, Light, and Dark choices persisted locally. Use the sidebar avatar menu / Settings or Command+, / Control+, to open the separate 800 × 620 Settings window. Reopening activates its existing instance. Command+W / Control+W closes Settings without closing the main window. The title bar contains no theme toggle.

The shell composes official `TitleBar`, `Sidebar`, `SidebarHeader`, `SidebarMenu`, SidebarGroup, SidebarMenuItem, and SidebarFooter components. Toolbar arranges title-bar and page commands. Window options start with `TitleBar::window_options()` so its dragging, double-clicking, and platform controls use the library contract. Content groups use `GroupBox`. In GPUI Kit 0.9.1, sidebar menu rows are not Tab stops; use the navigation shortcuts or macOS Go menu. Page buttons support Tab. One process manages all windows and a shared account entity. Each window has its own Root; feature entities remain retained inside the main window. The account trigger uses official Avatar and DropdownMenu; Settings uses official Settings components.

App cloning is available only on macOS. Elsewhere, the UI explains support without initializing cloning directories or running macOS commands. Its CLI has a dedicated command namespace:

```sh
cargo run -p jixue -- clone --help
cargo run -p jixue -- clone status
```

For isolated macOS UI development:

```sh
cargo run -p jixue -- --data-dir .local/clone-dev
```

See [Settings](../settings/README.en.md) for runtime configuration, local preferences, and credential storage. Cargo normally builds into `target/`. See the cloning documentation for feature configuration and data locations.

## Boundaries and validation

`jixue` owns the shell and CLI dispatch; `app-clone` owns its view, commands, state, and macOS adapter. Shared layout lives in ui, settings owns appearance/account, and auth provides OAuth capabilities and auth-github handles device authorization and native credentials. These are compile-time boundaries. Dynamic extensions, a Wasm host, extension manifests, and permission protocols are not implemented.

Read the official [GPUI Kit skills](https://github.com/longbridge/gpui-kit/tree/main/skills) before UI development and the [contribution guide](../../docs/en/contributing.md) for project conventions.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

UI integration tests exercise real controls and keyboard paths for navigation, state retention, unavailable states, error recovery, themes, larger text, and geometry. Native window observations are separate evidence; real WeChat login and chat-history retention still require acceptance.

Original code uses the root [MIT License](../../LICENSE). Packaging is documented in the [development guide](../../docs/en/development.md).

## Process and window lifecycle

Windows do not create child processes. Closing the main window quits the desktop app; closing Settings alone does not. Welcome appears at each startup; use Restore local sign-in for saved credentials. Skipping cancels a pending device authorization without deleting existing credentials.

A desktop.lock in the configuration directory prevents concurrent GUI instances for that configuration. A second launch reports the existing instance. IPC forwarding and activation of the first instance are not implemented. Separate JIXUE_CONFIG_DIR values support isolated development instances. CLI help and clone commands do not acquire the GUI lock.
