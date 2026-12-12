---
title: "版本与已知限制"
sidebar_position: 2
---

# 版本与已知限制

本手册适用于 2026 年 12 月 12 日发布的 **0.1.0-beta.4**（有限技术测试版，仅限使用合成或可丢弃的数据测试）。

## 升级速查表

| 当前升级路径 | 能否保留已有配对 | 建议操作 |
| --- | --- | --- |
| Beta 3 → Beta 4 | 可以 | 先验证独立恢复，再先更新桌面插件、后原地覆盖安装 Android APK；无需重新加密 |
| Beta 1 或 Beta 2 → Beta 4 | 需核对发布说明 | 先验证独立恢复；从正式发布的 Beta 2 APK 原地升级到 Beta 3+ 尚未验证 |
| Alpha 5 → Beta 4 | 基线过渡时可保留 | 先更新桌面端，再原地更新手机端；如另建配对，请用恢复密钥打开旧 `phone` 文件并重新加密 |

## Beta 4

[Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)提供已签名的 Android ARM64 APK、内含测试签名程序的 Windows x64 ZIP、校验文件和签名验证记录。也可从 [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4) 安装同版本桌面插件。

要通过手机打开 age 1.4.0 或 rage 0.13.0 生成的 `p256tagv2` 文件，请先[验证独立恢复，再升级电脑和手机](../guides/recovery.md)。保留原配对、公开身份存根、P-256 密钥和 tag 地址。旧的 `p256tag` 文件无需重新加密。默认收件人仍为 `phone`。暂不支持混合后量子 tag 地址（`age1tagpq1…`）。

## Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3) 于 2026 年 12 月 9 日发布，是首个采用冻结版协议 v2、套件 1 的版本。该版本提供已签名的 Android ARM64 APK、使用私有测试根证书签名的 Windows x64 安装包和校验记录，桌面 CLI 也已发布到 crates.io。

原地升级至 Beta 3 的验证使用了本地构建的 Beta 2 APK。从正式发布的 Beta 2 APK 原地升级至 Beta 3 仍未验证。

对于 tag 地址，Beta 3 仅支持旧的 `p256tag` 格式。若仍在使用 Beta 3，用 age 1.4.0 或 rage 0.13.0 加密新文件时请选择默认的 `phone` 收件人。参见[收件人选择](../guides/recipients.md)。

## 协议冻结前的兼容性

Beta 1 和 Beta 2 均使用协议 v2，仍定位为有限技术测试版。协议冻结前的预发布版本不承诺跨版本兼容、自动状态迁移或降级支持。明确告知的破坏性更新可能要求同时更新电脑和手机、重新配对，以及通过独立恢复身份解密后重新加密。升级前阅读发布说明中的受影响版本、更新顺序和对保留文件的影响，并遵循[恢复指南](../guides/recovery.md)。协议号相同不代表旧手机应用支持所有功能。

线上协议的兼容承诺从 `41dd48d` 开始。从 Alpha 5 过渡到该基线时，先更新桌面端，再原地更新手机端，可以保留已有配对。Alpha 5 手机应用无法处理新的 `p256tag` 请求。如果另建配对，需要用独立恢复身份打开旧 phone 格式文件，再为新配对加密。

## Beta 2

[GitHub 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2)提供已签名的 Android ARM64 APK、测试签名的 Windows x64 ZIP、校验文件和签名验证记录。Windows 与 macOS 在满足各自构建条件后，可以从 crates.io 安装固定版本 CLI。不提供外部 iOS 分发。

Beta 2 修复了标准 age 多身份配置中遇到不匹配但有效的 v2 phone 身份后无法继续的问题。协议 v2、收件人编码、密钥保管和配对格式均未改变；从 Beta 1 升级本身不需要重新配对。损坏状态和格式错误的受支持密文段仍是致命错误；选中配对后失败不会切换配对。

Beta 2 在手机恢复网络连接后可能无法自动发现。

## 保留的限制

- 每次解密都需要新的手机原生验证，没有缓存授权或无人值守模式。
- Windows ZIP 使用私有测试根证书，不是公开可信签名。不要将该根证书加入系统信任库。
- macOS 验收限于已记录的硬件。其他系统版本、Intel/T2、图形调用程序和更广的生命周期、设备组合尚未验证。
- Wi-Fi 仅支持前台，仍属实验性。BLE 不可用。QR/tag 真机覆盖和更广的多手机覆盖仍不完整。
- Windows/macOS 不保证检测到旧的有效电脑重放快照被恢复。不要通过恢复重放状态来修复故障。
- 更换手机或电脑需要独立恢复与重新加密；新配对不能恢复旧 phone v2 密文。若原手机身份仍在，可通过新确认的配对访问旧 tag 密文，但这不能恢复丢失的密钥。
