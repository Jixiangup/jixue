[简体中文](./README.md) | [English](./README.en.md)

# GitHub 授权提供方

GitHub 是授权能力的一个具体适配：端点配置、GitHub /user 响应的身份映射、GitHub 验证地址白名单与管理授权地址都在本 crate。PKCE／设备协议和凭据能力来自 [auth](../auth/README.md)，不复制一套协议。

由主程序读取 JIXUE_GITHUB_CLIENT_ID 并创建 GitHubProvider，注入设置和欢迎界面；Client ID 不写死，使用方法见[设置说明](../settings/README.md)。Device Flow 需要在自己的 OAuth App 中开启，当前不请求仓库或 Gist 权限。无独立运行入口；在仓库根目录运行 cargo run -p jixue --locked。

本适配是静态编译的 Rust crate，尚不是可动态加载的插件。等插件系统确定后可迁移到对应生命周期，不预建 ABI。授权核心不依赖 GitHub，设置界面也不依赖此 crate。

令牌交给 auth 的系统凭据库，不产生明文输出；旧 github-auth 凭据不自动迁移，需重新授权。设置同步尚未实现，界面也不把授权当作同步。

验证命令：cargo test --workspace --locked。OAuth 流程由 auth 的本地模拟测试覆盖，GitHub 真实 OAuth App、账号查询和各系统凭据库仍需实机验收。
