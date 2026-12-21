---
title: "支持范围与前置条件"
sidebar_position: 2
---

# 支持范围与前置条件

安装前先确认你的电脑和手机组合是否在支持范围内。本插件依赖双端专用安全硬件保管密钥，不会回退到软件密钥。

| 平台 | 当前状态 | 要求与限制 |
| --- | --- | --- |
| **Windows** | RC 1 | Windows 11（或更新版本）x64 系统，配备 TPM 2.0 与 Microsoft Platform Crypto Provider。提供 PowerShell 安装脚本、便携 ZIP 与源码安装方式。不支持 Windows Server，也不回退到软件密钥。 |
| **macOS** | RC 1 | 需要 macOS 14 或更高版本和 Secure Enclave。Apple Silicon Mac 可用[预编译包](installation/macos.md#install-plugin)或从源码安装。Intel Mac 必须配备 Apple T2 安全芯片，且只能[从源码安装](installation/macos.md#build-from-source)。 |
| **Android** | RC 1 | 已签名的 ARM64 APK。需要设备具备 StrongBox（P-256）安全硬件并开启强生物识别（指纹或安全面容解锁）。仅满足 Android 系统版本不代表一定具备 StrongBox。 |
| **iOS** | 暂未公开分发 | 仅限内部开发测试（iOS 17+，使用 Secure Enclave 与 Face ID/Touch ID）。暂无 App Store 或 TestFlight 安装包，不支持开发者 USB。 |
| **Linux 桌面** | 暂不支持 | RC 1 尚未提供受支持的桌面硬件密钥配置路径。 |

## 如何检查硬件是否支持

### 安装前快速自查

- **Windows**：确认使用 Windows 11 或更新版本的 x64 电脑，并已开启 TPM 2.0。
- **macOS**：打开「关于本机」，查看是 Apple M 系列芯片还是 Intel 处理器。Intel 用户请运行 `system_profiler SPiBridgeDataType`，确认输出中有 Apple T2 安全芯片（`Apple T2 Security Chip`）。
- **Android**：在系统设置中开启锁屏密码并录入强生物识别。首次使用时，在 Lumekey 中创建身份，确认 StrongBox 是否可用。

### 安装后检查

- **Windows**：按[在 Windows 上安装](installation/windows.md)完成后运行 `age-plugin-phone status`，它会以只读方式检测 Windows 11 x64、TPM 2.0 和 Microsoft Platform Crypto Provider。
- **macOS**：按[在 macOS 上安装](installation/macos.md)完成后运行 `age-plugin-phone status` 查看本机信息；由于 `status` 不会创建密钥，Secure Enclave 的实际可用性会在首次配对时确认。
- **Android**：首次安装 Lumekey 时，点**开始使用 → 创建身份**，等待显示**身份已创建**。已有身份时，在**设置 → 我的身份**中确认显示**身份可用**和 StrongBox。若身份显示不可用，请先查看[故障排查](troubleshooting.md)，不要卸载应用或清除数据。

## 项目实测设备

RC 1 使用下表中的三星手机验证了 Windows、Apple Silicon 和 Intel T2 三台电脑的原配对。三台电脑均通过前台 Wi-Fi 解密了全部三种格式（`phone`、`p256tag` 和 `p256tagv2`）的新旧文件，并在手机离线时独立恢复。Windows 和 Apple Silicon 还验证了开发者 USB 以及使用手机折叠外屏的二维码配对和解密。下表中的 iPhone 仅用于内部开发测试。

| 平台 | 测试设备 |
| --- | --- |
| Android | 三星 SM-F9660（Android 16） |
| iOS（仅内部开发，暂未公开） | iPhone 15 Pro |
| Windows | Windows 11 x64 电脑，配备 TPM 2.0 |
| macOS | Apple Silicon MacBook Pro（MacBookPro18,3，macOS 27.0.1，已安装 Xcode），使用 ARM64 预编译包 |
| macOS | 配备 T2 的 Intel MacBook Pro（MacBookPro15,2，macOS 15.7.7），从源码编译 x86_64 版本 |

升级已有配对前，参见[版本与已知限制](reference/releases.md)。

## 所需工具与网络说明

- **age 客户端**：安装 `age` 1.3 或更高版本（已在 1.3.1、1.3.2 和 1.4.0 上实测；默认 `phone` 示例均适用）。使用原生 `tag` 地址时，请核对[加密端版本](guides/recipients.md)。
- Intel Mac 需要**从源码编译**，Apple Silicon 和 Windows 用户可自行选择。需要 Rust 1.88+，macOS 还需要 Xcode Command Line Tools，Windows 还需要 MSVC C++ Build Tools 和 Windows SDK。
- **前台 Wi-Fi**：因为 Lumekey 不依赖云端推送服务器，所以使用时需保持应用在前台并连在可互通的本地 IPv4 网络中，不支持后台唤醒。
- **开发者 USB**：需要 Android Platform-Tools（`adb`）、USB 调试和明确的 ADB 授权。请注意，获准使用 ADB 的电脑对手机拥有比本应用所需更广的访问能力。
- **二维码与蓝牙**：二维码适合离线或跨网络场景，无需局域网或数据线，但要求两端摄像头及权限正常。蓝牙（BLE）在命令行中仅保留选项，尚未实现。

接下来继续阅读 [Windows 安装](installation/windows.md)或 [macOS 安装](installation/macos.md)。
