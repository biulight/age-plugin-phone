---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

这是实验性的源码安装路径。请先检查[已记录的硬件范围](../support.md)。若已有配对，请在安装前阅读[升级步骤](../guides/recovery.md)。

## 安装与检查

安装 Rust 1.88+，以及包含 macOS SDK 和 Swift 编译器的 Xcode Command Line Tools。然后在终端执行：

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo 将可执行文件安装到其常规 `bin` 目录。确保 age 使用的 `PATH` 包含该目录；图形应用可能继承不同的路径。桌面安装不需要 Android/iOS 开发工具或 Developer ID 证书。`status` 不会创建密钥或请求摄像头权限；实际配对仍需要可用的 Secure Enclave 操作。

## 准备 Android 和 age

从 [Beta 4](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) 下载已签名的 Android ARM64 APK。安装前查看 Android 签名验证记录，并将以下命令输出的哈希值与发布页提供的校验值比较。

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.4-android-arm64.apk
```

安装校验过的 APK。若已安装旧版，请覆盖安装。若 Android 提示签名冲突，请停止安装，不要卸载应用或清除数据。打开应用后，保留已有的 StrongBox 身份。仅在首次使用时点击 **Create StrongBox identity** 并完成原生流程。确认应用显示 StrongBox 身份可用。

安装 [age](https://github.com/FiloSottile/age#installation) 1.3+。以下步骤适用于快速入门中的 USB 连接。若已有配对使用 Wi-Fi 或 QR，升级后请沿用[原连接方式](../guides/transports.md)，跳过 USB 设置。

安装 Android SDK platform-tools，用 USB 连接手机并启用 USB 调试。只授权你信任的电脑，然后检查工具和设备状态。

```sh
age --version
adb version
adb devices -l
```

确认手机状态为 `device`。若显示 `unauthorized`，请在手机上确认授权后重新检查。不要公开设备序列号。

首次配对请继续阅读[快速入门](../quick-start.md)。若刚完成升级，请用原配对解密测试文件，再断开手机并用独立恢复身份打开同一文件。无需重新运行 `setup`。

在 macOS 上通过 USB 连接 Android 时，配对命令必须显式指定 `--transport adb`。`auto` 会先尝试 Wi-Fi 发现，找不到监听器时使用 QR。即使已授权 ADB，每次解密仍需在手机上验证。iPhone 暂不对外分发，也不支持 ADB。
