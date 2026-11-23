[简体中文](./README.md) | [English](./README.en.md)

# App cloning

Jixue's first feature crate uses [GPUI Kit 0.9.1](https://gpui-kit.com/). Its initial adapter supports choosing an official WeChat installation, creating and launching clones, desktop shortcuts, checking the local official version, and manually synchronizing updates. The CLI exposes the same capabilities.

**The WeChat adapter is experimental.** Automated tests use fictional applications. Real dual-account login, chat-history retention, and distribution-channel compatibility have not been accepted. Stable identities and leaving data untouched are necessary precautions, not guarantees of future migration, persistent login, or full functionality. Back up important history using WeChat's own backup tools first.

## Requirements and startup

- macOS. This feature and its dependencies compile only on macOS. Windows and Linux can run the Jixue shell, but cloning is unavailable.
- Rust stable and Cargo. Local validation uses Rust 1.99.1; compatibility with Rust 1.85 is not promised.
- Full Xcode with initial setup completed. If only Command Line Tools are selected, prefix build commands with `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`.
- `rustfmt` and `clippy` for checks. Initial GPUI compilation can take substantial time and disk space.

Run from the repository root:

```sh
cargo run -p jixue --locked
```

Open “应用分身” from the sidebar or toolbox. Confirm the official installation, then choose “创建分身…”. The dialog supplies editable defaults for name, Bundle ID, and entry directory, and previews the source, final entry path, and version directory. Copying starts only after the dialog's create action. Failures preserve input for correction and retry; cancellation creates nothing. Creation neither launches WeChat nor logs in.

The adapter accepts only the official `com.tencent.xinWeChat` bundle and verifies Tencent's developer signature before creating or updating. It checks `/Applications/WeChat.app`, `/Applications/微信.app`, and the current user's `Applications/WeChat.app`; another location can be selected. Official-site and App Store distributions require separate acceptance.

Each clone shows its name, numeric slot, Bundle ID, entry path, and current bundle path. “显示位置…” reveals the entry in Finder; “管理目录…” opens the settings/version directory. You can create desktop shortcuts separately or drag an entry to the Dock.

Keyboard commands: Command+R checks versions, Command+N opens creation, Command+O chooses WeChat. Tab/Shift+Tab traverse controls; Return or Space activates them. Returning to the toolbox retains state and pauses polling while hidden.

## Updates and data

The view checks the local official installation when opened and every 30 seconds while visible. “检查更新” also triggers a check. Both `CFBundleShortVersionString` and `CFBundleVersion` are compared; no client is downloaded from the network.

1. Update the original app through WeChat's official channel or the App Store.
2. Fully quit the clone to update.
3. Choose that clone's update action in Jixue.

Jixue copies the source into a new version directory, rewrites clone identity, and signs it locally. After preparation succeeds, it atomically commits settings and switches the stable entry. If interrupted between these operations, the next refresh repairs the entry from committed settings. Copy/signing failures leave the current version selected. Running clones cannot be updated, and downgrades to older official versions are refused.

Slots identify clones in the CLI. Creation defaults include `微信分身 2` and `local.jixue.wechat.clone2`; both are editable before submission. Renaming, changing identity, and migrating existing entries are not implemented. Updates retain the saved name, identity, and entry directory. Older settings without these fields keep their previous names and paths such as `WeChat-2.app`; no migration or rebuilding occurs. Shortcuts point to stable entries and survive updates. Old bundles remain on disk. The tool does not read, copy, or delete chat databases, keychains, or WeChat user data, and does not modify the official app.

### Limitations

- Ad-hoc signing cannot preserve entitlements tied to Tencent's developer identity. **Do not assume clones retain the original App Sandbox isolation.** A separate Bundle ID is not proof of chat-data isolation; test the specific WeChat version.
- Local signing cannot reproduce the original signature, team identity, or integrations. Notifications, keychain access, the embedded browser, and mini programs may fail. Copied extensions and URL/file associations are removed to avoid taking over original app entry points.
- Jixue does not disable SIP or Gatekeeper, or clear quarantine. Launch failures are shown; system security policies are not bypassed.
- WeChat updating its own copy may break identity or signing. File/settings version mismatches are reported. Verification bypasses, process injection, and binary patches are not implemented.
- A launch-request acknowledgment means macOS accepted the command, not that WeChat logged in or continues running.
- Running clones are never replaced automatically. Chat-data rollback is not supported. Newer data formats may be incompatible with older binaries; retained bundles do not make downgrades safe.

## CLI and configuration

```sh
cargo run -p jixue -- clone --help
cargo run -p jixue -- clone status
cargo run -p jixue -- clone create --source /Applications/WeChat.app
cargo run -p jixue -- clone create --name "Work WeChat" --bundle-id local.jixue.wechat.work --entry-dir "$HOME/Applications"
cargo run -p jixue -- clone launch 2
cargo run -p jixue -- clone shortcut 2
cargo run -p jixue -- clone update 2
```

Custom entry directories must already exist. Create `$HOME/Applications` first if needed, or choose another existing directory. Names omit `.app` and cannot contain `/`, `:`, or control characters. Bundle IDs use dot-separated ASCII letters, digits, or hyphens and must differ from the official app and existing clones. Creation also rejects identities already found through Spotlight or existing container directories.

Use the slot returned by creation. Commands are under `clone`: `status` (default), `create`, `update <slot>`, `launch <slot>`, and `shortcut <slot>`. Failures return nonzero exit codes.

| Option | Purpose | Default |
| --- | --- | --- |
| `--data-dir <path>` | Settings, versions, and default entry directory | `~/Library/Application Support/Jixue/` |
| `--source <path>` | Choose and remember the official installation | Common installation locations |
| `--name <name>` | Creation display name and entry filename | `微信分身 <slot>` |
| `--bundle-id <ID>` | Fixed identity selected at creation | `local.jixue.wechat.clone<slot>` |
| `--entry-dir <path>` | Existing entry directory; accepts `~/` | `apps/` under the management directory |
| `--shortcut-dir <path>` | Existing destination for `shortcut` | `~/Desktop/` |
| `--version` | Application and GPUI Kit versions | — |

Different data directories maintain separate settings, not additional isolation within one macOS user account. Default IDs still derive from slots, and custom IDs must remain unique across that user's environment. Keep using the same directory; do not delete settings and recreate the same slot or identity.

Default contents:

```text
settings.json                 Source, fixed clone identities, and selected versions
manager.lock                  Cross-process operation lock
apps/微信分身 2.app             Stable symlink for a new clone
versions/build-*/微信分身 2.app  Full bundle produced by each create/update
```

`--entry-dir` changes only the double-clickable entry location. Full application versions remain under `versions/` in the management directory. To choose a different management/version root at startup, use `--data-dir`; migration of existing clones is not implemented.

Chat-data locations are controlled by WeChat and macOS and are not probed. Every update retains a full application copy, increasing disk usage. Automatic cleanup and deletion are not implemented. Do not manually delete the current bundle, settings, or management directory. Existing shortcut destinations are never overwritten.

Build output normally lives in `target/`. For development, use an ignored local directory:

```sh
cargo run -p jixue -- clone --data-dir .local/clone-dev status
```

## Validation

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Tests use fictional apps in temporary directories. They cover stable identities, slot allocation, build comparisons, update-failure protection, running-clone and downgrade refusal, interrupted-switch repair, invalid settings and paths, shortcut conflicts, and process locks. Additional coverage includes custom names/IDs/directories, same-name process distinction, legacy settings, and localized names. UI integration tests cover default previews, cancellation, correcting invalid input, retaining input after failure, and real-control submission. Tests do not log in or touch real chat data.

A prior local check with App Store WeChat 4.1.15 (build 270115) verified copying, identity rewriting, ad-hoc signing, and `codesign --verify --deep --strict`. The temporary copy was cleaned up; the original was unchanged and the copy was never launched or logged in. That check is not login/chat compatibility acceptance.

Real acceptance requires two simultaneous accounts with distinct data locations, retained history after quitting/restarting, history and login checks after synchronizing an official update, and required integrations such as notifications, mini programs, and file transfer. Until then, treat this as an experimental adapter.

The public boundary is [app_clone.rs](./src/app_clone.rs). [clone_view.rs](./src/clone_view.rs) owns the UI; [clone_manager.rs](./src/clone_manager.rs) owns domain logic; [create_clone_form.rs](./src/create_clone_form.rs) owns creation; [cli.rs](./src/cli.rs) exposes commands. None depend on the shell. See the [official GPUI Kit documentation](https://gpui-kit.com/docs/).
