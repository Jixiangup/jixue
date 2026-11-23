[简体中文](./README.md) | [English](./README.en.md)

# Settings

Composes official Settings, SettingPage, SettingGroup, and SettingItem for Appearance and Account. Open the separate Settings window from the sidebar avatar menu or press Command+, on macOS / Control+, elsewhere.

## Requirements and usage

No standalone executable. See the [development guide](../../docs/en/development.md). Run from the repository root:

~~~sh
cargo run -p jixue --locked
~~~

Appearance offers System, Light, and Dark. Changes apply immediately and persist in preferences.json, with appearance set to system, light, or dark. OAuth tokens never enter this file. Invalid preferences show an error and are not overwritten.

## Runtime configuration

Copy .env.example to .env, set JIXUE_GITHUB_CLIENT_ID, and enable Device Flow in your OAuth App. Configuration is read at runtime, not compiled into binaries. No Client Secret is needed. The Client ID is public; never put access tokens in dotenv.

| Variable | Purpose |
| --- | --- |
| JIXUE_GITHUB_CLIENT_ID | Public Client ID; optional for local tools and appearance |
| JIXUE_ENV_FILE | Explicit dotenv path; defaults to .env in the current working directory only |
| JIXUE_CONFIG_DIR | Optional appearance configuration directory override |

Environment values override dotenv values. Restart after changes. Missing dotenv files are allowed; malformed files report errors without logging values. Relative paths use the working directory. Finder/shortcut launches may need explicit absolute paths in the launch environment.

Typical preferences paths: ~/Library/Application Support/Jixue/preferences.json on macOS, %APPDATA%\Jixue\config\preferences.json on Windows, $XDG_CONFIG_HOME/jixue/preferences.json on Linux (or ~/.config/jixue/preferences.json). The directories crate determines the actual path. Cloning business settings are separate.

## Authorization providers

Settings depends only on auth::DeviceAuthProvider. The application currently injects auth-github; future adapters implement the capability without GitHub protocol logic in Settings. See [auth](../auth/README.en.md) for PKCE APIs. No dynamic loading or plugin ABI is implemented.

### Current GitHub adapter

Choose Sign in with GitHub, wait for the code, open GitHub verification, and authorize it yourself. Pending login is cancellable. Denial, expiry, and network failures are visible. Restore local sign-in reads the native credential and verifies the profile; local sign-out removes that credential.

Only public identity is requested, with no repository, Gist, or sync permissions. Sign-in never uploads settings. Sync is not implemented. Local sign-out does not revoke remote authorization; use Manage authorization. Expired tokens require signing in again; automatic refresh is not implemented.

Tokens live only in macOS Keychain, Windows Credential Manager, or Linux Secret Service. Linux requires an available, unlocked Secret Service. Errors remain visible, with no plaintext fallback. Startup performs no automatic credential or network access; account actions initiate it.

## Validation

~~~sh
cargo test -p settings --locked
~~~

Tests use temporary preferences and no real credentials or GitHub requests: persistence, malformed-file protection, dotenv parsing, disabled unconfigured login, cancellation, and larger-text layout. Real OAuth and native credential stores require acceptance.

## Welcome and shared account state

Welcome and Settings share one AccountView and authorization flow. Skipping welcome performs no network or credential read; saved sign-in can be restored in Settings. Welcome shows only continue and local-use choices, not account management. Authorization/restoration emits completion only after credential persistence and identity checks succeed, then the shell opens the main window. Closing Settings cancels pending device authorization. While native credentials commit, closing/skipping is temporarily blocked to avoid reporting cancellation after a write.

The independent window still uses the official Settings / SettingPage / SettingGroup / SettingItem hierarchy. Theme changes affect all process windows. GitHub authorization is not settings sync: no sync switch or settings upload is implemented.
