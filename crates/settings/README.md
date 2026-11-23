[简体中文](./README.md) | [English](./README.en.md)

# 设置

设置页使用官方 Settings → SettingPage → SettingGroup → SettingItem 组合，包含“外观”和“账号”。点击侧栏底部头像，选择“设置…”打开独立窗口，或使用 macOS 的 ⌘,／Windows、Linux 的 Ctrl+,。

## 环境与运行

本库没有独立程序，依赖与启动要求见[开发指南](../../docs/zh-CN/development.md)。在仓库根目录运行：

~~~sh
cargo run -p jixue --locked
~~~

“设置 → 外观”支持跟随系统、浅色和深色，选择后立即应用。外观仅保存到本机 preferences.json，appearance 值为 system、light 或 dark，不保存 OAuth 令牌。损坏的设置会显示错误并禁止覆盖原文件。

## 配置

复制根 .env.example 为 .env，填写 JIXUE_GITHUB_CLIENT_ID，并在自己的 GitHub OAuth App 设置中开启 Device Flow。运行时读取，不编译进二进制，不需要 Client Secret。Client ID 是公开配置；实际访问令牌不应写入此文件。

| 变量 | 用途 |
| --- | --- |
| JIXUE_GITHUB_CLIENT_ID | 公开 Client ID；不配置仍可使用本地工具和外观设置 |
| JIXUE_ENV_FILE | 指定 dotenv 路径；默认只读取当前工作目录的 .env |
| JIXUE_CONFIG_DIR | 可选外观配置目录覆盖；默认系统配置目录 |

环境变量优先于 dotenv 中的同名值，更改后重启。缺少 .env 不视为错误；文件格式错误会报告，不把内容写入日志。相对路径按进程工作目录解析；Finder 或快捷方式启动可通过绝对路径环境配置解决工作目录差异。

默认配置通常为 macOS 的 ~/Library/Application Support/Jixue/preferences.json、Windows 的 %APPDATA%\Jixue\config\preferences.json、Linux 的 $XDG_CONFIG_HOME/jixue/preferences.json（未设置时 ~/.config/jixue/preferences.json）。以 directories 对当前系统的解析为准，与应用分身业务配置独立。

## 授权提供方

设置页只依赖 auth::DeviceAuthProvider。当前应用入口注入 auth-github；后续提供方可实现同一能力契约，而不在设置中添加 GitHub 专有协议。PKCE 等底层能力见[auth](../auth/README.md)。本轮没有动态加载或插件 ABI。

### 当前 GitHub 适配

在“账号”选择“使用 GitHub 登录…”，出现设备码后，打开 GitHub 验证页面并由本人确认。页面等待结果，可取消；拒绝、过期或网络失败都会显示原因。“恢复本机登录”读取系统凭据并重新检查账号，“退出本机登录”删除本机凭据。

仅请求公开账号身份，不申请仓库、Gist 或同步权限。登录不上传设置；设置同步尚未实现。退出本机不等于撤销 GitHub 授权，可用“管理授权…”前往 GitHub 撤销。访问令牌过期需重新授权，本轮不自动刷新。

令牌只交给 macOS Keychain、Windows Credential Manager、Linux Secret Service。Linux 需运行且解锁 Secret Service；不可用时明确报错，不回退明文。启动不自动访问凭据库或网络，由账号页操作触发。

## 验证

~~~sh
cargo test -p settings --locked
~~~

测试使用临时目录，不读取真实凭据或请求 GitHub，覆盖持久化、非法文件保护、dotenv 解析、缺少配置时禁用登录、取消和放大字号布局。真实 OAuth 和系统凭据库需要实机验收。

## 欢迎窗口与共享账号

欢迎／登录窗口与设置的账号页复用同一个 AccountView，不重复实现授权流程。欢迎窗口可跳过，不启动网络或读取凭据；已保存的账号可在设置中手动恢复；欢迎页只保留继续登录和本地使用，不展示账号管理表单。登录／恢复成功在凭据保存与身份检查完成后发出事件，由外壳打开主窗口。关闭设置时取消尚在等待的设备授权；凭据正在提交时暂时不能关闭或跳过，避免误报取消后仍写入凭据。

设置窗口仍使用官方 Settings → SettingPage → SettingGroup → SettingItem。只是从主窗口页面移到独立窗口；主题变更作用于整个进程中的窗口。GitHub 授权不代表设置同步已实现，当前没有同步开关或上传行为。
