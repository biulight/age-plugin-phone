---
title: "版本与已知限制"
sidebar_position: 2
---

# 版本与已知限制

只使用可丢弃或合成的测试数据。先在[官方发布页](https://github.com/biulight/age-plugin-phone/releases)确认准确版本。Beta 7 的说明仅在配套文件发布后适用。

## Beta 7 · Windows 和 Android {#beta-7}

- 选择[未签名的 Windows ZIP 或固定版本的 PowerShell 安装脚本](../installation/windows.md#beta-7)。用 `SHA256SUMS.txt` 核对 ZIP、解压出的 EXE、安装脚本、签名 APK、签名记录和 `release-evidence.json`。Android 沿用原签名身份。
- [从 Beta 6 升级](../guides/recovery.md#beta-7-upgrade)时先更新桌面插件，再用 Android 构建 `1003` 覆盖安装 `1002`。保留原密钥、存根和配对。
- Lumekey 会区分验证倒计时和响应发送倒计时。请在电脑端确认结果。[Shine 2.14.2](../guides/applications.md) 可能省略重试提示。macOS 仍需从源码安装。

2026 年 12 月 16 日发布的 [Beta 6 安装包](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)按平台分别提供校验文件和签名记录。也可从 crates.io 安装 [Beta 6 CLI](https://crates.io/crates/age-plugin-phone/0.1.0-beta.6)。

## Beta 6 与 Lumekey {#lumekey}

Beta 6 沿用 Lumekey 的应用名称与包名标识、电脑端命令 `age-plugin-phone` 和协议 v2。手机版本在**设置 → 关于 Lumekey**中查看，电脑端运行 `age-plugin-phone --version`。在**设置**中，**语言**可选简体中文或英语，**外观**可选浅色或深色，两项都支持跟随系统。

- 首次使用请先[配对电脑并测试恢复](../quick-start.md)。加密新文件时，使用[电脑端导出的配对地址](../guides/recipients.md)。
- 使用[前台 Wi-Fi](../guides/transports.md) 时，**等待验证请求**表示手机能接收新请求。取消、超时或连接中断后，等首页恢复这一状态，再在电脑上重新发起解密。**上次请求**显示前一次的结果。
- 用小屏幕扫码时，可以开启[电脑取景框](../guides/transports.md#qr-viewfinder)；若手机上的响应码倒计时到期自动关闭，请在电脑上重新发起解密并扫描新请求。

## 升级到 Beta 6

更新任一设备前，请先[验证独立恢复](../guides/recovery.md)。

| 当前版本 | 升级到 Beta 6 |
| --- | --- |
| Beta 5 | 先更新桌面插件，再将校验过的 Beta 6 APK 直接覆盖安装到 Beta 5 上（构建号由 `1001` 升至 `1002`），保留原身份和配对。 |
| Beta 4 | 先更新桌面插件，再原地覆盖安装 APK。保留配对、密钥和公开存根，旧文件无需重新加密。 |
| Beta 3 | 两端都要升级才能打开 `p256tagv2` 文件。保留原 tag 地址和配对。 |
| Beta 1、Beta 2 或更早 | 升级前先核对所涉及版本的发布说明。从已发布的 Beta 2 APK 原地升级仍未验证。 |

## 当前已知限制

- 每次解密都需要新的手机原生验证，没有缓存授权或无人值守模式。
- Beta 6 的 Windows ZIP 使用私有测试根证书，切勿将它加入系统信任库。Beta 7 的 Windows 程序未签名，请保持 SmartScreen 开启。
- macOS 支持仍为实验性，仅在项目实测的 Apple Silicon 硬件上验证；Intel/T2 Mac、其他系统版本和图形调用程序尚未验证。
- Wi-Fi 仅支持前台且仍属实验性。蓝牙（BLE）不可用。二维码/tag 与多手机场景的真机覆盖仍不完整。
- 验证期间若断网或重启 Lumekey，旧请求不会自动重新弹出，重试时务必从电脑发起新的解密请求（重启后对已处理旧请求的重放拦截尚未在该签名 APK 上完成真机复测）。
- Windows 和 macOS 不保证检测到旧的有效电脑重放快照被恢复，切勿通过恢复重放备份来修复故障。
- 更换手机或电脑需要独立恢复与重新加密：新配对无法打开旧 `phone` v2 密文。若原手机身份仍在，可通过新确认的配对访问旧 `tag` 密文，但丢失的硬件密钥无法恢复。

## 早期测试版历史

<details>
<summary>Beta 5、Beta 4、Beta 3、Beta 2 与协议冻结前兼容性说明</summary>

### Beta 5

[Beta 5](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5) 将手机应用更名为 Lumekey，保留原应用标识和配对。首页分别显示 Wi-Fi 监听状态和上一次请求结果。

### Beta 4

[Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)（对应桌面端见 [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4)）在保留旧 `p256tag` 支持的同时，新增对 `age` 1.4.0 和 `rage` 0.13.0 所写 `p256tagv2` 格式的支持。两端原地升级可保留原配对、公开身份存根、P-256 密钥和 tag 地址，无需重新加密。默认收件人仍为 `phone`；暂不支持混合后量子 tag 地址（`age1tagpq1…`）。

### Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3)（2026 年 12 月 9 日）是首个采用冻结版协议 v2（套件 1）的版本。对 tag 地址仅支持旧的 `p256tag` 格式——若任一端仍运行 Beta 3，用 `age` 1.4.0 或 `rage` 0.13.0 加密新文件时请选择默认的 `phone` 收件人（参见[收件人选择](../guides/recipients.md)）。原地升级至 Beta 3 仅使用本地构建的 Beta 2 APK 测试过，从正式发布的 Beta 2 APK 原地升级仍未验证。

### Beta 2 与协议冻结前兼容性

[Beta 2](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2) 修复了标准 `age` 多身份配置中遇到不匹配但有效的 v2 phone 身份后无法继续的问题，从 Beta 1 升级无需重新配对。Beta 2 在手机重新连网后可能无法自动发现。

协议冻结前的预发布版本不承诺跨版本兼容、自动状态迁移或降级支持；协议号相同也不代表旧手机应用支持所有功能。协议报文格式（wire format）的兼容基线自提交 `41dd48d` 开始（从 Alpha 5 过渡时先更新电脑再原地更新手机可保留配对，但 Alpha 5 手机应用会拒绝新的 `p256tag` 请求）。升级旧版本前请先阅读[恢复指南](../guides/recovery.md)。

</details>
