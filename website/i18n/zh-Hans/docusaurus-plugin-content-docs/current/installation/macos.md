---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

这是适用于 Apple Silicon Mac 的实验性源码安装路径（暂不提供 macOS 预编译包或安装脚本）。请先检查[支持范围与前置条件](../support.md)。

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。保留现有电脑状态和手机应用数据，升级后无需重新运行 `setup`。
:::

## 安装与检查

安装 Rust 1.88+，以及包含 macOS SDK 和 Swift 编译器的 Xcode Command Line Tools。然后在终端执行：

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.7' --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo 会将可执行文件安装到 `~/.cargo/bin`。请确保 `age` 使用的 `PATH` 包含该目录；图形应用可能继承不同的路径。桌面安装不需要 Android/iOS 开发工具或 Developer ID 证书。

### 核对 `status` 输出

在 Apple Silicon Mac 上，`age-plugin-phone status` 会输出类似如下的行：

```text
status: common-transport-adb-alpha
...
desktop_os: macos
desktop_arch: aarch64
macos_support: experimental_acceptance_incomplete
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note 核对桌面插件版本
`status` 中的 `alpha` 字段值（`common-transport-adb-alpha`）为历史沿用名称。这项只读检查不会创建密钥或打开摄像头，因此出现 `unverified_no_key_operation_performed` 和 `experimental_acceptance_incomplete` 属于正常情况，Secure Enclave 会在 `setup` 配对时实际验证。请运行 `age-plugin-phone --version`，确认输出包含 `0.1.0-beta.7`。
:::

## 准备 Android 和 age

从 [Beta 7 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)下载 [`age-plugin-phone-0.1.0-beta.7-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/age-plugin-phone-0.1.0-beta.7-android-arm64.apk)（已签名的 Android ARM64 APK，构建号 `1003`）。

<details>
<summary>可选：核对 APK 校验和与签名记录</summary>

从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/android-signature-verification.txt)，比对两个文件的 SHA-256：

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.7-android-arm64.apk android-signature-verification.txt
```

确认 `android-signature-verification.txt` 中的 `release_version` 为 `0.1.0-beta.7`、`version_code` 为 `1003`、`signature_verification` 为 `passed`。升级时也可以将 `certificate_sha256` 与上一版本的可信记录比对，若不同请停止。

</details>

安装 [age](https://github.com/FiloSottile/age#installation) 1.3 或更高版本，运行 `age --version` 确认版本。使用 Wi-Fi 或二维码时，将 APK 传到手机即可，跳过下方 USB 步骤。参见[选择连接方式](../guides/transports.md)。

### 仅开发者 USB 需要的步骤

安装 [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) 以使用 `adb`。

在 Android 手机上开启**开发者选项**和 **USB 调试**，用 USB 连接手机并仅授权这台 Mac，随后检查工具和设备状态：

```sh
adb version
adb devices -l
```

确认手机状态为 `device`。若显示 `unauthorized`，请在手机上确认授权后重新运行 `adb devices -l`。不要公开设备序列号。

### 在 Android 上安装 Lumekey

将 APK 安装到手机：

- **不用 USB**：把 APK 传到手机本地打开安装。Android 可能会提示为文件管理器或浏览器开启「安装未知应用」权限。
- **通过 USB（`adb`）**：直接运行 `adb install -r age-plugin-phone-0.1.0-beta.7-android-arm64.apk`。

若已有旧版，请直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-beta.7`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md#upgrade-in-place)验证原配对。

:::note macOS 连接提示
在 macOS 上通过 USB 连接 Android 时，配对命令必须显式指定 `--transport adb`——默认 `auto` 策略在找不到 Wi-Fi 监听器时会回退到二维码而非 ADB。即使已授权 ADB，每次解密仍需在手机上验证。iPhone 暂不对外分发，也不支持 ADB。
:::

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
