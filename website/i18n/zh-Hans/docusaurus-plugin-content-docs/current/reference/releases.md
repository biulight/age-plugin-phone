---
title: "版本与已知限制"
sidebar_position: 2
---

# 版本与已知限制

## RC 1 {#rc-1}

[0.1.0-rc.1](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1) 于 2026 年 12 月 21 日发布。[桌面插件](https://crates.io/crates/age-plugin-phone/0.1.0-rc.1)也可通过 Cargo 安装。本项目为个人维护的免费开源软件，按现状提供，尚未经过第三方安全审计。加密时请始终加入独立恢复收件人，并在手机离线时验证恢复。

- **已有配对**。先[原地升级桌面插件，再覆盖安装手机应用](../guides/recovery.md#upgrade-in-place)。保留原身份、配对和存根，继续读取 `phone`、`p256tag` 和 `p256tagv2` 文件。
- **新配对**。Wi-Fi 和开发者 USB 使用原生确认对话框，二维码配对使用全屏确认页。两端全部 64 位指纹一致后才能确认。参见[连接方式](../guides/transports.md)。
- **删除手机身份**。确认前请核对公开收件人和受影响的配对数。密文会保留，但删除密钥后可能再也无法解密。
- **二维码排障**。相机权限不足时请检查系统设置。扫码超时或响应无效时，请从电脑发起新请求。参见[故障排查](../troubleshooting.md)。

## 当前已知限制 {#limits}

- 每次借助手机解密都要重新完成原生验证。无法缓存授权或无人值守解密。
- Windows 可执行文件未签名，请保持 SmartScreen 开启。Apple Silicon 预编译包采用 Ad-hoc 签名，没有 Developer ID 签名，也未经过 Apple 公证。请保持 Gatekeeper 开启并保留隔离标记。配备 T2 的 Intel Mac 需[从源码安装](../installation/macos.md#build-from-source)。
- Wi-Fi 仅在前台可用。开发者 USB 需要 Android USB 调试授权。二维码仍处于实验阶段，电脑取景框默认关闭。暂不支持蓝牙（BLE），也没有公开的 iOS 安装包。
- 验证时若断网或重启 Lumekey，请等手机恢复监听后在电脑重新发起请求。Shine 2.14.2 关闭进度显示时，其文件组和 Hybrid 模式可能缺少重试提示。请查看电脑端结果和手机上的**上次请求**。参见[应用接入](../guides/applications.md)。
- Windows 和 macOS 无法保证识别所有旧的有效重放状态快照。切勿用备份覆盖本地重放状态。
- 新配对无法打开旧配对的 `phone` v2 文件。更换设备前请先[验证独立恢复](../guides/recovery.md)。若原手机身份仍在，通过新配对仍有机会读取旧 `tag` 文件。丢失的硬件密钥无法恢复。

## 早期测试版历史

<details>
<summary>Beta 8 至 Beta 2 及协议冻结前的兼容性记录</summary>

### Beta 8 {#beta-8}

[Beta 8](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8) 于 2026 年 12 月 19 日发布，新增 Apple Silicon 预编译包和 `install.sh`，并统一了各平台的校验清单。

### Beta 7 {#beta-7}

[Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) 新增 Windows PowerShell 安装脚本，区分验证和发送响应的倒计时，并加强了 USB 设备及反向端口映射检查。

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
