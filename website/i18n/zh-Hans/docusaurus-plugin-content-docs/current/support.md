---
title: "支持范围与前置条件"
sidebar_position: 2
---

# 支持范围与前置条件

安装前先确认你的电脑和手机组合是否在支持范围内。本插件依赖双端专用安全硬件保管密钥，不会回退到软件密钥。

| 平台 | 当前状态 | 要求与限制 |
| --- | --- | --- |
| **Windows** | Beta 测试 | Windows 11（或更新版本）x64 系统，配备 TPM 2.0 与 Microsoft Platform Crypto Provider。Beta 6 使用测试签名 ZIP。Beta 7 使用未签名 ZIP，可选 PowerShell 安装脚本。两个版本都支持源码安装。不支持 Windows Server，也不回退到软件密钥。 |
| **macOS** | 实验性 | 配备 Secure Enclave 的 Apple Silicon Mac，需从源码安装。最低部署目标为 macOS 14，实测配置见下表。Intel/T2 Mac 尚未验证。 |
| **Android** | Beta 测试 | 已签名的 ARM64 APK。需要设备具备 StrongBox（P-256）安全硬件并开启强生物识别（指纹或安全面容解锁）。仅满足 Android 系统版本不代表一定具备 StrongBox。 |
| **iOS** | 暂未公开分发 | 仅限内部开发测试（iOS 17+，使用 Secure Enclave 与 Face ID/Touch ID）。暂无 App Store 或 TestFlight 安装包，不支持开发者 USB。 |
| **Linux 桌面** | 暂不支持 | 当前 Beta 尚未提供受支持的桌面硬件密钥配置路径。 |

## 如何检查硬件是否支持

### 安装前快速自查

- **Windows**：确认使用 Windows 11 或更新版本的 x64 电脑，并已开启 TPM 2.0。
- **macOS**：确认是 Apple Silicon（M 系列芯片）Mac，具备 Secure Enclave。
- **Android**：在系统设置中开启锁屏密码并录入强生物识别。首次使用时，在 Lumekey 中创建身份，确认 StrongBox 是否可用。

### 安装后检查

- **Windows**：按[在 Windows 上安装](installation/windows.md)完成后运行 `age-plugin-phone status`，它会以只读方式检测 Windows 11 x64、TPM 2.0 和 Microsoft Platform Crypto Provider。
- **macOS**：按[在 macOS 上安装](installation/macos.md)完成后运行 `age-plugin-phone status` 查看本机信息；由于 `status` 不会创建密钥，Secure Enclave 的实际可用性会在首次配对时确认。
- **Android**：首次安装 Lumekey 时，点**开始使用 → 创建身份**，等待显示**身份已创建**。已有身份时，在**设置 → 我的身份**中确认显示**身份可用**和 StrongBox。若身份显示不可用，请先查看[故障排查](troubleshooting.md)，不要卸载应用或清除数据。

## 项目实测设备

Beta 6 发布包已在下表的 Windows 电脑和三星折叠屏手机上联合验证，覆盖 Shine 通过前台 Wi-Fi 和开发者 USB 解密，以及 `age` 在手机折叠外屏上的扫码解密。Mac 和 iPhone 是项目平时使用的其他测试设备（iPhone 测试使用开发版）。 这些结果仅适用于 Beta 6。选用其他版本前请查看[版本说明](reference/releases.md#beta-7)。

| 平台 | 测试设备 |
| --- | --- |
| Android | 三星 SM-F9660（Android 16） |
| iOS | iPhone 15 Pro |
| Windows | Windows 11 x64 电脑，配备 TPM 2.0 |
| macOS | Apple Silicon MacBook Pro（MacBookPro18,3，macOS 26.6.2） |

升级已有配对前，参见[版本与已知限制](reference/releases.md)。

## 所需工具与网络说明

- **age 客户端**：安装 `age` 1.3.1 或 1.4.0（默认 `phone` 示例均适用）。使用原生 `tag` 地址时，请核对[加密端版本](guides/recipients.md)。
- **从源码编译**（Windows 可选、macOS 必需）：需要 Rust 1.88+，以及 Windows MSVC C++ Build Tools / Windows SDK 或 macOS Xcode Command Line Tools。
- **前台 Wi-Fi**：因为 Lumekey 不依赖云端推送服务器，所以使用时需保持应用在前台并连在可互通的本地 IPv4 网络中，不支持后台唤醒。
- **开发者 USB**：需要 Android Platform-Tools（`adb`）、USB 调试和明确的 ADB 授权。请注意，获准使用 ADB 的电脑对手机拥有比本应用所需更广的访问能力。
- **二维码与蓝牙**：二维码方式要求两端摄像头及权限正常，仍属实验性。蓝牙（BLE）在命令行中仅保留选项，尚未实现。

接下来继续阅读 [Windows 安装](installation/windows.md)或 [macOS 安装](installation/macos.md)。
