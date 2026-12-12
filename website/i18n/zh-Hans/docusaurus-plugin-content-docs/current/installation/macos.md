---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

这是实验性的源码安装路径。请先检查[已记录的硬件范围](../support.md)。

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md)再安装。保留现有电脑状态和手机应用数据，升级后无需重新运行 `setup`。
:::

## 安装与检查

安装 Rust 1.88+，以及包含 macOS SDK 和 Swift 编译器的 Xcode Command Line Tools。然后在终端执行：

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo 会将可执行文件安装到 `~/.cargo/bin`。请确保 `age` 使用的 `PATH` 包含该目录；图形应用可能继承不同的路径。桌面安装不需要 Android/iOS 开发工具或 Developer ID 证书。

### 核对 `status` 输出

在 Apple Silicon Mac 上，`age-plugin-phone status` 会输出类似如下的平台检查行：

```text
desktop_os: macos
desktop_arch: aarch64
macos_support: experimental_acceptance_incomplete
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note `status` 中的 `alpha` 与 `unverified` 属正常现象
因为 `status` 严格只读，不会创建 Secure Enclave 密钥或打开摄像头，所以在 macOS 上看到 `unverified_no_key_operation_performed` 与 `experimental_acceptance_incomplete` 都是正常输出；同时 `status: common-transport-adb-alpha` 以及手机应用顶部的 `AGE IDENTITY · ALPHA` 也属于保留字段名。Secure Enclave 的实际可用性会在 `setup` 配对时检验，版本请以 `age-plugin-phone --version` 输出的 `0.1.0-beta.4` 为准。
:::

## 准备 Android 和 age

从 [Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)下载已签名的 Android ARM64 APK（`age-plugin-phone-0.1.0-beta.4-android-arm64.apk`）、Android 校验文件和签名验证记录。安装前查看签名记录，并将以下命令输出的哈希值与校验文件比较：

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.4-android-arm64.apk
```

安装 [age](https://github.com/FiloSottile/age#installation) 1.3+ 和 [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools)（`adb`），例如通过 Homebrew（`age` 与 `android-platform-tools`）或官方下载包安装。如果你打算使用 Wi-Fi 或 QR 而非 USB 配对，可跳过以下 USB 步骤，直接参考[选择连接方式](../guides/transports.md)。

在 Android 手机上开启**开发者选项**和 **USB 调试**，用 USB 连接手机并仅授权这台 Mac，随后检查工具和设备状态：

```sh
age --version
adb version
adb devices -l
```

确认手机状态为 `device`。若显示 `unauthorized`，请在手机上确认授权后重新运行 `adb devices -l`。不要公开设备序列号。

将校验过的 APK 安装到手机（可传到手机本地安装，或直接运行 `adb install -r age-plugin-phone-0.1.0-beta.4-android-arm64.apk`）。若已有旧版，请直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开手机应用（应用界面目前为英文）。首次使用时点击 **Create StrongBox identity** 并完成系统生物识别/PIN 流程，确认右上角状态变为 **Ready**。

继续阅读[第一次加密与解密](../quick-start.md)。

在 macOS 上通过 USB 连接 Android 时，配对命令必须显式指定 `--transport adb`。`auto` 会先尝试 Wi-Fi 发现，找不到监听器时使用 QR。即使已授权 ADB，每次解密仍需在手机上验证。iPhone 暂不对外分发，也不支持 ADB。
