---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

需要配备 Secure Enclave 的 Apple Silicon Mac 和 macOS 14 或更高版本。详见[实验性支持范围](../support.md)。

:::note Beta 8 安装包
请先确认[官方发布页](https://github.com/biulight/age-plugin-phone/releases)已提供 Beta 8 及相应下载文件。使用 [Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) 时请按照该版本的发布说明操作。
:::

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。保留现有电脑状态和手机应用数据，升级后无需重新运行 `setup`。
:::

## 安装插件 {#install-plugin}

从 [Beta 8 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8)下载 `install.sh` 和 `SHA256SUMS.txt`。预编译插件无需 Rust、Xcode 或管理员权限。它采用 Ad-hoc 签名，没有 Developer ID 签名，也未经过 Apple 公证。若 macOS 阻止运行，请停止安装并保持 Gatekeeper 开启。

检查脚本内容，将以下摘要与可信校验清单中唯一的同名条目比对。不一致时请停止。若整个发布版本被替换，同一发布页上的清单也无法证明来源。

```sh
shasum -a 256 install.sh
```

校验通过后再运行脚本。脚本会在替换插件前检查压缩包和可执行文件。

```sh
sh ./install.sh
```

默认安装到 `~/.local/bin/age-plugin-phone`。如需更改，请将 `AGE_PLUGIN_PHONE_INSTALL_DIR` 设为当前用户拥有的绝对目录，路径中不能包含符号链接，且应避开 Cargo 和配对目录。脚本不会修改 PATH。若检测到 Cargo 管理的 bin 目录或文件权限不安全，请保留原副本和 Cargo 安装记录，另选安装目录。

### 手动下载

从同一发布页下载 `age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz`。解压前先核对压缩包摘要。

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz
```

确认一致后再解压到新建的空目录。进入该目录，将可执行文件摘要与清单中单独的 `age-plugin-phone` 条目比对。确认一致后再使用，将已核验的副本放在 PATH 中的独立目录下。

```sh
shasum -a 256 age-plugin-phone
```

### 检查 PATH 和版本

使用默认目录时，执行下列命令让当前终端优先使用该目录。其他安装方式请替换路径。继续之前，请检查旧副本或包装脚本是否排在前面。

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
```

直接检查已核验的文件。在终端配置中保留相同的 PATH 顺序，重启 Shine，并确认 age 和 Shine 都使用这一副本。图形应用可能继承不同的 PATH。

```sh
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

### 可选的源码安装

Cargo 默认安装到 `~/.cargo/bin`。此方式需要 Rust 1.88+ 和包含 macOS SDK、Swift 编译器的 Xcode Command Line Tools。

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.8' --locked
```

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
`status` 中的 `alpha` 字段值（`common-transport-adb-alpha`）为历史沿用名称。这项只读检查不会创建密钥或打开摄像头，因此出现 `unverified_no_key_operation_performed` 和 `experimental_acceptance_incomplete` 属于正常情况，Secure Enclave 会在 `setup` 配对时实际验证。请运行 `age-plugin-phone --version`，确认输出包含 `0.1.0-beta.8`。
:::

## 准备 Android 和 age

从 [Beta 8 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8)下载 [`age-plugin-phone-0.1.0-beta.8-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-android-arm64.apk)（已签名的 Android ARM64 APK，构建号 `1004`）。

从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/android-signature-verification.txt)，比对两个文件的 SHA-256：

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-android-arm64.apk android-signature-verification.txt
```

确认 `android-signature-verification.txt` 中的 `release_version: 0.1.0-beta.8`、`version_code: 1004`、`signature_verification: passed` 均与上述信息一致。升级时请将 `certificate_sha256` 与上一版本的可信记录比对，若不同请停止。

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
- **通过 USB（`adb`）**：直接运行 `adb install -r age-plugin-phone-0.1.0-beta.8-android-arm64.apk`。

若已有旧版，请直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-beta.8`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md#upgrade-in-place)验证原配对。

:::note macOS 连接提示
在 macOS 上通过 USB 连接 Android 时，配对命令必须显式指定 `--transport adb`——默认 `auto` 策略在找不到 Wi-Fi 监听器时会回退到二维码而非 ADB。即使已授权 ADB，每次解密仍需在手机上验证。iPhone 暂不对外分发，也不支持 ADB。
:::

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
