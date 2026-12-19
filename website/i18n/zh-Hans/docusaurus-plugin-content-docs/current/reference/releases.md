---
title: "版本与已知限制"
sidebar_position: 2
---

# 版本与已知限制

只使用可丢弃或合成的测试数据。前往[官方发布页](https://github.com/biulight/age-plugin-phone/releases)获取最新安装包。

## Beta 8 {#beta-8}

[Beta 8](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8) 于 2026 年 12 月 19 日发布，同版[桌面插件已上架 crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.8)。从 Beta 3–7 均可原地升级，原有配对和三种密文格式（`phone`、`p256tag` 和 `p256tagv2`）均可继续使用。

- **macOS 安装** — Apple Silicon Mac 可通过 `install.sh` 或手动安装 [ARM64 预编译插件](../installation/macos.md#install-plugin)。脚本会在替换前核对压缩包、可执行文件摘要和签名，并与 Cargo 管理的安装目录保持隔离。配备 T2 的 Intel Mac 需[从源码安装](../installation/macos.md#build-from-source)。
- **统一发布校验清单**：提供单一 `SHA256SUMS.txt`，覆盖 macOS 压缩包、Windows ZIP、两端安装脚本、两端可执行文件及已签名 Android APK。
- **从 Beta 3–7 原地升级**：[先升级桌面插件](../guides/recovery.md#upgrade-in-place)，再用 Beta 8 Android APK 覆盖安装，无需重新配对。此前通过 Cargo 安装旧测试版的 Apple Silicon 用户若改用 `install.sh`，请检查 `PATH` 优先级或卸载旧版 Cargo 副本。

## Beta 7 {#beta-7}

[Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) 兼容 Beta 3–6 的配对与现有密文格式。手机版本可在**设置 → 关于 Lumekey**查看，电脑端运行 `age-plugin-phone --version`。

- **更简洁的 Windows 安装方式**：新增 [PowerShell 安装脚本](../installation/windows.md#powershell-installer)与便携 ZIP，整个发布提供统一的 `SHA256SUMS.txt` 校验清单。Beta 7 的 macOS 版本需从源码安装。
- **更清晰的超时与重试提示**：Lumekey 区分验证倒计时和响应发送倒计时，强制执行签名请求过期时间，并为 Wi-Fi、开发者 USB 和二维码提供更明确的重试引导。
- **更严格的 USB 检查**：在接受结果前核对目标 Android 设备和反向端口映射，并在无法确认清理状态时明确提示。
- **支持原地升级**：从 Beta 3–6 升级时先更新桌面插件，再用 Beta 7 Android APK 覆盖安装即可——原密钥、配对以及已有的 `phone`、`p256tag`、`p256tagv2` 文件均保持可用。（从 Beta 1 或 Beta 2 原地升级仍未验证。）

## 当前已知限制

- 每次解密都需要新的手机原生验证，没有缓存授权或无人值守模式。
- Windows 测试版程序暂未购买商业代码签名证书，请保持 SmartScreen 开启。
- macOS [实测](../support.md)覆盖了 Apple Silicon 预编译包和配备 T2 的 Intel Mac 源码构建。尚未验证无开发工具的 macOS 14 全新安装、浏览器下载后 Gatekeeper 的首次运行行为及图形应用调用。
- Wi-Fi 仅支持前台。蓝牙（BLE）不可用。二维码/tag 与多手机场景的真机覆盖仍不完整。
- 验证期间若断网或重启 Lumekey，旧请求不会自动重新弹出，重试时务必从电脑发起新的解密请求。
- Windows 和 macOS 不保证检测到旧的有效电脑重放快照被恢复，切勿通过恢复重放备份来修复故障。
- 更换手机或电脑需要独立恢复与重新加密：新配对无法打开旧 `phone` v2 密文。若原手机身份仍在，可通过新确认的配对访问旧 `tag` 密文，但丢失的硬件密钥无法恢复。

## 早期测试版历史

<details>
<summary>Beta 6、Beta 5、Beta 4、Beta 3、Beta 2 与协议冻结前兼容性说明</summary>

### Beta 6

2026 年 12 月 16 日发布的 [Beta 6](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)（对应桌面端见 [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.6)）新增了[电脑扫码取景框](../guides/transports.md#qr-viewfinder)，优化了小屏二维码识别，支持响应码超时自动关闭，并改进了 Android 遇到持续网络错误后的前台 Wi-Fi 发现恢复。该版本的 Windows ZIP 使用私有测试根证书（切勿加入 Windows 受信任根证书存储）及按平台分开的校验文件。

### Beta 5

[Beta 5](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5) 将手机应用更名为 Lumekey，保留原应用标识和配对。首页分别显示 Wi-Fi 监听状态和上一次请求结果，并在设置中新增语言（简体中文 / 英语）与外观（浅色 / 深色）选项。

### Beta 4

[Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)（对应桌面端见 [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4)）在保留旧 `p256tag` 支持的同时，新增对 `age` 1.4.0 和 `rage` 0.13.0 所写 `p256tagv2` 格式的支持。两端原地升级可保留原配对、公开身份存根、P-256 密钥和 tag 地址，无需重新加密。默认收件人仍为 `phone`；暂不支持混合后量子 tag 地址（`age1tagpq1…`）。

### Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3)（2026 年 12 月 9 日）是首个采用冻结版协议 v2（套件 1）的版本。对 tag 地址仅支持旧的 `p256tag` 格式——若任一端仍运行 Beta 3，用 `age` 1.4.0 或 `rage` 0.13.0 加密新文件时请选择默认的 `phone` 收件人（参见[收件人选择](../guides/recipients.md)）。原地升级至 Beta 3 仅使用本地构建的 Beta 2 APK 测试过，从正式发布的 Beta 2 APK 原地升级仍未验证。

### Beta 2 与协议冻结前兼容性

[Beta 2](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2) 修复了标准 `age` 多身份配置中遇到不匹配但有效的 v2 phone 身份后无法继续的问题，从 Beta 1 升级无需重新配对。Beta 2 在手机重新连网后可能无法自动发现。

协议冻结前的预发布版本不承诺跨版本兼容、自动状态迁移或降级支持；协议号相同也不代表旧手机应用支持所有功能。协议报文格式（wire format）的兼容基线自提交 `41dd48d` 开始（从 Alpha 5 过渡时先更新电脑再原地更新手机可保留配对，但 Alpha 5 手机应用会拒绝新的 `p256tag` 请求）。升级旧版本前请先阅读[恢复指南](../guides/recovery.md)。

</details>
