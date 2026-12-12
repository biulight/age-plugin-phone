---
title: "支持范围与前置条件"
sidebar_position: 2
---

# 支持范围与前置条件

安装前检查完整的电脑与手机组合。能够编译、有发布包和通过真机验收是不同的结论。

| 组件 | 可用路径 | 边界 |
| --- | --- | --- |
| Windows | Windows 11 或更新的 x64 客户端、TPM 2.0、Microsoft Platform Crypto Provider；测试签名 ZIP 或源码安装 | 有限技术测试版；不支持 Windows Server，也不回退到软件密钥 |
| macOS | 在已记录的 Apple Silicon 主机上源码安装，使用 Secure Enclave | 实验性；macOS 14 只是编译部署下限，不是验证过的最低版本；Intel/T2 和其他系统、硬件组合尚未验证 |
| Android | 已签名的 ARM64 APK；需要实际可用的 StrongBox P-256 和强生物识别 | 仅满足 Android 版本不能证明硬件兼容 |
| iOS | 已有 iOS 17+ 开发设备群组，使用 Secure Enclave 与 Face ID/Touch ID | 不提供外部 iOS 安装包或 TestFlight 分发；不支持 Developer USB |
| Linux 桌面 | 本 Beta 没有受支持的手机解密配置路径 | 可移植构建或测试不能证明桌面硬件密钥支持 |

## 如何检查硬件是否支持

- **Windows**：安装桌面 CLI 后运行 `age-plugin-phone status`，它会以只读方式检测 Windows 11 x64、TPM 2.0 和 Microsoft Platform Crypto Provider。
- **macOS**：安装桌面 CLI 后运行 `age-plugin-phone status` 查看本机信息；由于 `status` 不会创建密钥，Secure Enclave 的实际可用性会在配对时确认。
- **Android**：安装校验过的 APK 并打开应用。首次使用时点击 **Create StrongBox identity** 测试实际硬件密钥创建；如果右上角状态变为 **Ready**，说明设备具备可用的 StrongBox 硬件支持；如果显示 **Unavailable** 或 **Unsupported**，则该设备暂不能用于本 Beta。

## 常用测试设备

| 平台 | 项目使用的设备 |
| --- | --- |
| Android | 三星 SM-F9660（Android 16） |
| iOS | iPhone 15 Pro |
| Windows | Windows 11 x64 电脑，配备 TPM 2.0 |
| macOS | Apple Silicon MacBook Pro（MacBookPro18,3，已测 macOS 26.6.2） |

升级已有配对前，参见[版本与已知限制](reference/releases.md)。

## 工具与访问条件

- 默认 phone 示例可使用 age 1.3.1 或 1.4.0。使用原生 tag 地址时，请核对[加密端版本](guides/recipients.md)。
- 源码安装需要 Rust 1.88+，以及 Windows MSVC C++ Build Tools/Windows SDK 或 macOS Xcode Command Line Tools。
- Developer USB 需要 Android platform-tools（`adb`）、USB 调试和明确的 ADB 授权。获准使用 ADB 的电脑对手机拥有比本应用所需更广的访问能力。
- Wi-Fi 要求应用保持前台，并连接到可互通的本地 IPv4 网络；不支持后台唤醒。
- QR 要求两端摄像头及权限正常，仍属实验性。BLE 仅保留选项，尚未实现。

将独立恢复身份保存在插件状态之外，并用可丢弃的数据验证。不要用本 Beta 保护真实秘密。接下来阅读 [Windows 安装](installation/windows.md)或 [macOS 安装](installation/macos.md)。
