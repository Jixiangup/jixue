[简体中文](./README.md) | [English](./README.en.md)

# 授权能力

此库提供与界面、GitHub 无关的 OAuth 2.0 公共客户端能力，基于 oauth2 5.x。它是可编译、可测试的能力库，不是插件运行时。

## 已实现

- Authorization Code + PKCE S256：生成随机 state 和 verifier；回调严格验证目标、state、重复参数及请求有效期，消费请求后交换令牌。
- Device Authorization Grant（RFC 8628）：设备码请求、标准 JSON 响应、默认轮询间隔、HTTP 400 的 pending/slow_down/拒绝/过期解析。调度与取消由调用方持有。
- Refresh Token 请求接口；Bearer 令牌校验。
- 按提供方、授权服务和 Client ID 分区的系统凭据库。
- DeviceAuthProvider：供当前桌面设备授权界面调用的静态提供方契约；Identity 与 Session 不依赖某个平台。

OAuthConfig 接收 Client ID、授权地址、令牌地址、可选设备地址及 scopes。端点要求 HTTPS，本机 IP 回环 HTTP 除外，禁止 URL 凭据与片段。客户端不跟随重定向，有连接与请求超时，不接收客户端密钥。敏感类型不实现 Debug，不把令牌或设备码写日志。

## 责任与限制

OAuth 2.0 是授权协议，不自动提供标准化用户身份。提供方需要实现身份查询和可信映射；OpenID Connect 的 discovery、ID Token 签名／issuer／audience／nonce 验证尚未实现，不能把普通 OAuth 响应当成已验证 OIDC 登录。

PKCE 客户端负责构造授权 URL、验证回调和交换令牌；调用方负责打开系统浏览器及接收回调。当前支持 HTTPS 或本机 IP 回环回调，不提供 loopback HTTP 监听器或自定义 scheme 注册。当前桌面 UI 仍走 Device Flow；PKCE 与 refresh 是底层可用 API，尚未接入所有界面。不保证任意身份服务无需适配即可使用。

DeviceAuthProvider 只是当前需要的 Rust 能力契约。动态加载、Wasm ABI、插件发现、权限和生命周期协议尚未设计。GitHub 适配在 [auth-github](../auth-github/README.md)，由主程序注入；本库不依赖它。

旧实现的凭据格式与命名空间不会自动迁移，请重新授权。退出仅删除本机凭据，远端撤销属于提供方能力。核心 refresh 接口不会自动更新已存会话，需要调用方完成身份／存储策略。

## 使用与验证

无独立程序，不单独安装。在 workspace 中作为依赖使用；示例与真实调用见 [GitHub 适配](../auth-github/src/github.rs)。正常运行入口、平台要求及环境配置见[设置说明](../settings/README.md)。本库无明文文件输出；凭据使用各系统钥匙串。

~~~sh
cargo test -p auth --locked
cargo clippy -p auth --all-targets --locked -- -D warnings
~~~

测试使用虚构参数、本地 HTTP 模拟服务，覆盖 PKCE S256、state、回调目标、重复参数、过期／错配、授权码交换、设备授权的标准错误状态、刷新及不安全端点保护。不访问真实账号或系统凭据。真实提供方、系统凭据库与平台行为需分别验收。

协议依据：[RFC 8252](https://www.rfc-editor.org/rfc/rfc8252)、[RFC 9700](https://www.rfc-editor.org/rfc/rfc9700)、[RFC 8628](https://www.rfc-editor.org/rfc/rfc8628)。
