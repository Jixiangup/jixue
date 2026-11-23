[简体中文](./README.md) | [English](./README.en.md)

# Authorization capability

A UI- and provider-independent OAuth 2.0 public client built on oauth2 5.x. This is a compiled capability library, not a plugin runtime.

## Implemented

- Authorization Code with PKCE S256, random state/verifier, strict callback target/state/duplicate/age validation, and consumed-attempt code exchange.
- Device Authorization Grant (RFC 8628), JSON responses, default polling interval, and standard HTTP 400 pending/slow_down/denial/expiry handling. The caller owns scheduling and cancellation.
- Refresh-token requests and Bearer token validation.
- Native credentials partitioned by provider, authorization server, and Client ID.
- DeviceAuthProvider for the current device-authorization UI, plus neutral Identity and Session types.

OAuthConfig takes Client ID, authorization/token endpoints, optional device endpoint, and scopes. HTTPS is required except IP loopback HTTP. URL credentials/fragments and HTTP redirects are rejected. Connections and requests are bounded; no client secrets are accepted. Secret-bearing types do not implement Debug, and token/device values are not logged.

## Responsibilities and limitations

OAuth is authorization, not a standardized identity protocol. Providers must verify/map their identity responses. OpenID Connect discovery and ID-token signature/issuer/audience/nonce verification are not implemented. Ordinary OAuth responses are not verified OIDC identities.

PKCE APIs construct requests, validate callbacks, and exchange tokens. Callers open the system browser and receive callbacks. HTTPS and IP-loopback redirects are supported; loopback listeners and custom-scheme registration are not provided. Desktop UI still uses Device Flow. PKCE and refresh are usable core APIs, not universally integrated UI flows. Arbitrary identity services still need appropriate adaptation.

DeviceAuthProvider is a Rust capability contract for current needs. Dynamic loading, Wasm ABI, plugin discovery/permissions/lifecycle are undecided. The [GitHub adapter](../auth-github/README.en.md) is injected by the application; core auth never depends on it.

Old credential formats/namespaces are not migrated; sign in again. Local sign-out does not revoke remote authorization. Refresh does not automatically update stored sessions; the host owns identity and persistence policy.

## Usage and validation

No standalone program or installer. Use as a workspace dependency; see the [GitHub adapter](../auth-github/src/github.rs) for a real consumer and [Settings](../settings/README.en.md) for application/platform/configuration requirements. No plaintext file output; native credentials use platform stores.

~~~sh
cargo test -p auth --locked
cargo clippy -p auth --all-targets --locked -- -D warnings
~~~

Tests use fictional data and local HTTP fixtures: PKCE S256, state, exact targets, duplicates, expiration/binding, code exchange, device errors, refresh, and endpoint safeguards. No real accounts or system credentials. Real providers and native platforms require acceptance.

Standards: [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252), [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700), [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628).
