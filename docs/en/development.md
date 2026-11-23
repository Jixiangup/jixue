[中文](../zh-CN/development.md) | [English](./development.md)

# Development and distribution

## Native build environment

Use Rust stable, Cargo, `rustfmt`, and `clippy`. Local macOS validation currently uses Rust 1.99.1; CI uses stable at run time. No earlier minimum supported Rust version is promised. Keep dependencies locked in `Cargo.lock` and use `--locked`.

```sh
rustup toolchain install stable --profile minimal --component rustfmt --component clippy
```

- **macOS:** install full Xcode and complete its initial setup. If Command Line Tools are selected, set `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` for build commands.
- **Windows:** use the MSVC Rust toolchain and Visual Studio 2022 Build Tools with Desktop development with C++ and the Windows SDK. Release builds need the SDK's `fxc.exe`, which GPUI discovers automatically or through `GPUI_FXC_PATH`.
- **Linux:** CI targets Ubuntu 24.04 with X11 and Wayland backends. Install the following packages, or their equivalents on another distribution:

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

Linux desktop use requires an X11 or Wayland session and a working Vulkan driver. Headless servers can run `--help` and `--version`. Headless UI tests do not establish graphics-driver or window-system compatibility.

```sh
cargo run -p jixue --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p jixue --release --locked
```

Cargo defaults to `target/`; `CARGO_TARGET_DIR` can override it. The shell targets all three systems. App-clone dependencies and implementation compile only on macOS. On Windows and Linux, its UI explains platform support; `clone` and `--data-dir` fail with a visible message and a nonzero exit code.

## GitHub Actions

- [ci.yml](../../.github/workflows/ci.yml) runs formatting, Clippy, tests, builds, and help/version smoke checks on Ubuntu 24.04, Windows Server 2022, and macOS 15 for branch pushes, PRs, and manual runs.
- [build.yml](../../.github/workflows/build.yml) tests, builds a native release, and packages it on manual runs or `v*` tag pushes. Archive names include the package version, OS, and actual CPU architecture. These are native builds, not universal binaries.
- Both use the shared [environment setup](../../.github/actions/setup-rust/action.yml). Only Cargo downloads are cached; build directories are not. Artifacts are retained for seven days.

Workflows request read-only repository access and no publishing credentials. External PRs run through `pull_request`, not privileged `pull_request_target`. Packages remain in the workflow run's Artifacts section; no public GitHub Release is created automatically.

Standard GitHub-hosted compute is free for public repositories. Larger runners and storage above applicable allowances may be billed; see [GitHub's billing documentation](https://docs.github.com/en/billing/concepts/product-billing/github-actions). Check the first actual run on each platform. Local success does not replace CI or desktop acceptance elsewhere.

## Local packaging

The packaging script uses Python 3.9 or newer, its standard library, and Cargo metadata. It respects `CARGO_TARGET_DIR`.

```sh
cargo build -p jixue --release --locked
python3 scripts/package.py
```

On Windows, use `python scripts/package.py`. Output goes to the ignored `dist/` directory. `--output <directory>` changes the destination; `--binary <file>` selects an existing native executable. Existing archives or checksum files are not overwritten. Errors return a nonzero exit code.

| System | Archive | Launch |
| --- | --- | --- |
| macOS | `.zip` containing an ad-hoc-signed `积雪.app` | Open the extracted app; CLI: `积雪.app/Contents/MacOS/jixue --help` |
| Windows | `.zip` containing `jixue.exe` | Extract and run `jixue.exe` |
| Linux | `.tar.gz` containing executable `jixue` | Extract and run `./jixue` |

Each archive has a `.sha256` file and includes the MIT license and bilingual documentation. macOS ad-hoc signing is not Apple developer signing or notarization. Windows packages have no publisher signature. The OS may show trust warnings; Jixue does not alter security policies.

Linux binaries link system libraries and are not portable static packages for every distribution. Prefer Ubuntu 24.04 or a compatible environment. DMG, MSI, AppImage, and automatic update channels are not implemented.

## Settings and GitHub sign-in

Shared UI, settings, and authentication live in crates/ui, crates/settings, crates/auth, and crates/auth-github. See [Settings](../../crates/settings/README.en.md) for configuration, preferences paths, and login. Local .env is Git-ignored; packages include only a blank .env.example, never the local dotenv.

Use JIXUE_ENV_FILE for an explicit dotenv path and JIXUE_CONFIG_DIR for isolated preferences. Tests and previews should use temporary configuration rather than personal preferences. Client IDs are not compiled into binaries; distribution users configure them at runtime. Settings sync is not implemented.

## Desktop window development

Welcome, main, and Settings windows share one process. Startup shows a compact skippable login. The avatar menu and Command+, / Control+, open the singleton Settings window using official Settings components. The GUI lock is desktop.lock in the config directory; use distinct JIXUE_CONFIG_DIR values for isolated previews. A second launch reports an existing instance without IPC activation forwarding.
