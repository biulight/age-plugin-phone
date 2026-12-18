---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

需要配备 Secure Enclave 的 Apple Silicon Mac 和 macOS 14 或更高版本。请先阅读[支持范围与前置条件](../support.md)。

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。不要先卸载手机应用或清除数据，升级后无需重新运行 `setup`。
:::

## 安装插件 {#install-plugin}

下方文件均来自 [Beta 8 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8)。

下列安装方式任选**一种**。无论选择哪种下载方式，都请从同一发布页保存 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt)，以便在运行或解压前核对文件摘要。

### 安装脚本（推荐）

预编译插件无需 Rust、Xcode 或管理员权限。在新建的空目录中先下载 [`install.sh`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.sh)，暂不运行：

```sh
curl -fsSL 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.sh' -o install.sh
```

检查脚本内容（例如确认下载地址指向 `github.com/biulight/age-plugin-phone`，且不会修改 `PATH` 或配对目录），再将以下摘要与 `SHA256SUMS.txt` 中唯一的 `install.sh` 条目比对。不一致时请停止。

```sh
shasum -a 256 install.sh
```

校验通过后再运行脚本。脚本会核对压缩包、可执行文件摘要、签名和版本号，然后安装到 `~/.local/bin/age-plugin-phone`，并保留原有 `PATH` 和配对数据：

```sh
sh ./install.sh
```

安装成功后继续[加入 PATH 并验证](#check-path)。

<details>
<summary>可选：自定义安装目录、版本或校验说明</summary>

- **自定义目录（`AGE_PLUGIN_PHONE_INSTALL_DIR`）**：运行 `install.sh` 前设为当前用户拥有的绝对目录，路径中不能包含符号链接，且应避开 Cargo（`~/.cargo/bin`）和配对目录。脚本不会写入 Cargo 管理的 bin 目录，也不会覆盖权限不安全的文件；若遇提示，请保留原副本并另选独立目录。
- **指定版本（`AGE_PLUGIN_PHONE_VERSION`）**：默认安装 `0.1.0-beta.8`，支持 `0.1.0` 系列中的 `0.1.0-beta.8` 及后续版本。
- **校验范围**：`SHA256SUMS.txt` 中条目缺失、重复或摘要不符时请停止。该清单依赖对官方发布页的信任，若整个发布版本被替换，清单本身无法证明来源。

</details>

### 手动下载

从同一发布页下载 [`age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz) 到新建目录中，解压前先与 `SHA256SUMS.txt` 核对压缩包摘要：

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz
```

确认一致后再解压到名为 `plugin` 的**新目录**，并将可执行文件摘要与 `SHA256SUMS.txt` 中单独的 `age-plugin-phone` 条目比对：

```sh
mkdir -p plugin
tar -xzf age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz -C plugin
shasum -a 256 plugin/age-plugin-phone
```

校验通过后，将 `plugin/age-plugin-phone` 移到 `PATH` 中的用户独立目录（例如 `~/.local/bin`，保留文件名 `age-plugin-phone`），再继续[加入 PATH 并验证](#check-path)。

:::note Ad-hoc 签名与 macOS Gatekeeper
预编译插件采用 Ad-hoc 签名，没有 Developer ID 签名，也未经过 Apple 公证。`install.sh` 通过 `curl` 下载，通常不会添加浏览器隔离标记；而通过浏览器手动下载的压缩包可能会被 Gatekeeper 拦截。若 macOS 阻止运行预编译插件，**请保持 Gatekeeper 开启**，停止使用该副本，改用下方的[从源码编译](#build-from-source)。
:::

### 加入 PATH 并验证 {#check-path}

1. 使用默认目录时，将 `~/.local/bin` 放到 `PATH` 最前面，并检查是否有旧副本或包装脚本排在前面（自定义目录请替换路径）：

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
```

如需在默认的 `zsh` 终端中长期生效，请将 `export PATH="$HOME/.local/bin:$PATH"` 写入 `~/.zshrc` 并重新打开终端。如果你此前通过 Cargo（`~/.cargo/bin`）安装过 Beta 7，请确认 `~/.local/bin/age-plugin-phone` 排在**第一项**，或执行 `cargo uninstall age-plugin-phone` 仅移除旧版可执行文件（不会删除配对状态）。如果你配合 [**Shine**](../guides/applications.md) 或其他图形应用使用，修改 `PATH` 后请重启应用并确认它调用的副本（macOS 图形应用继承的 `PATH` 可能与终端不同）。

2. 直接用绝对路径测试新装文件，确认版本号为 `0.1.0-beta.8` 且硬件检查输出正常（自定义目录请改为实际路径）：

```sh
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

在 Apple Silicon Mac 上，`status` 会输出类似如下的行：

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
`status` 中的 `alpha` 字段值（`common-transport-adb-alpha`）为历史沿用名称。这项只读检查不会创建密钥或打开摄像头，因此出现 `unverified_no_key_operation_performed` 和 `experimental_acceptance_incomplete` 属于正常情况，Secure Enclave 会在 `setup` 配对时实际验证。请以 `age-plugin-phone --version`（`0.1.0-beta.8`）为准核对桌面插件版本。
:::

<details>
<summary>找不到命令或版本号不对？</summary>

在新打开的终端窗口重新运行 `type -a age-plugin-phone`，确认没有旧副本（例如 `~/.cargo/bin/age-plugin-phone`）排在 `~/.local/bin/age-plugin-phone` 前面。保留所有配对数据，详情见[故障排查](../troubleshooting.md#plugin-not-found)。

</details>

### 从源码编译 {#build-from-source}

<details>
<summary>从源码编译（Cargo）</summary>

Cargo 默认安装到 `~/.cargo/bin`。此方式需要 Rust 1.88+ 和包含 macOS SDK、Swift 编译器的 Xcode Command Line Tools：

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.8' --locked
```

请确保 `~/.cargo/bin` 位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

</details>

## 准备 Android 和 age

从 [Beta 8 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8)下载 [`age-plugin-phone-0.1.0-beta.8-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-android-arm64.apk)（已签名的 Android ARM64 APK）。

安装前从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/android-signature-verification.txt)，比对两个文件的 SHA-256：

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
