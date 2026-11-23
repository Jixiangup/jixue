[简体中文](./README.md) | [English](./README.en.md)

# GitHub authorization provider

A concrete adapter containing GitHub endpoints, /user identity mapping, verification-URL restrictions, and account-management URL. Protocol and credential capabilities come from [auth](../auth/README.en.md), without a second implementation.

The application reads JIXUE_GITHUB_CLIENT_ID, creates GitHubProvider, and injects it into Settings/welcome. IDs are not hardcoded. See [Settings](../settings/README.en.md); enable Device Flow in your OAuth App. No repository/Gist scopes are requested. No standalone entry point: run cargo run -p jixue --locked from the root.

A statically compiled Rust adapter, not a dynamically loadable plugin. Plugin ABI and lifecycle remain undecided. Core auth and settings do not depend on this crate.

Tokens use auth's native credentials, with no plaintext output. Old github-auth credentials are not migrated; sign in again. Settings sync remains unimplemented and is not implied by authorization.

Validate with cargo test --workspace --locked. Local protocol tests live in auth; real GitHub OAuth/profile and native credentials require acceptance.
