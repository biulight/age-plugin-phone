---
title: "在 macOS 上安装"
sidebar_position: 2
---

# 在 macOS 上安装

需要 macOS 14 或更高版本和 Secure Enclave。请按 Mac 的芯片类型选择安装方式。

:::tip 正在升级已有配对？
如果你已经配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。不要先卸载手机应用或清除数据，升级后无需重新运行 `setup`。
:::

- **Apple Silicon（M 系列）** — 可安装 [ARM64 预编译包](#install-plugin)，也可[从源码安装](#build-from-source)。
- **配备 Apple T2 安全芯片的 Intel Mac** — 请直接[从源码安装](#build-from-source)。RC 1 未提供 Intel 预编译包，也不支持没有 T2 的 Intel Mac。

参见[实测配置](../support.md)和[已知限制](../reference/releases.md#limits)。

## Apple Silicon 预编译包 {#install-plugin}

请在原生 ARM64 终端中运行 `install.sh`。脚本和压缩包均来自 [RC 1 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)。

下列安装方式任选**一种**。无论选择哪种下载方式，都请从同一发布页保存 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt)，以便在运行或解压前核对文件摘要。

### 安装脚本（推荐）

脚本安装预编译插件，无需管理员权限或本地编译。在新建的空目录中先下载 [`install.sh`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/install.sh)，暂不运行：

```sh
curl -fsSL 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/install.sh' -o install.sh
```

检查脚本内容（例如确认下载地址指向 `github.com/biulight/age-plugin-phone`，且不会修改 `PATH` 或配对目录），再将以下摘要与 `SHA256SUMS.txt` 中唯一的 `install.sh` 条目比对（可运行 `grep install.sh SHA256SUMS.txt` 或直接打开 `SHA256SUMS.txt` 查看）。不一致时请停止。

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
- **指定版本（`AGE_PLUGIN_PHONE_VERSION`）**：默认安装 `0.1.0-rc.1`，支持 `0.1.0` 系列中的 `0.1.0-beta.8` 及后续版本。
- **校验范围**：`SHA256SUMS.txt` 中条目缺失、重复或摘要不符时请停止。该清单依赖对官方发布页的信任，若整个发布版本被替换，清单本身无法证明来源。

</details>

### 手动下载

> 通过浏览器下载压缩包会附带 macOS 隔离标记，通常会导致 Gatekeeper 阻止这个 Ad-hoc 签名的程序运行。建议优先使用上方的**安装脚本**（通过终端下载）或改为[从源码安装](#build-from-source)。

从同一发布页下载 [`age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz) 到新建目录中，解压前先与 `SHA256SUMS.txt` 核对压缩包摘要：

```sh
shasum -a 256 age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz
```

确认一致后再解压到名为 `plugin` 的**新目录**，并将可执行文件摘要与 `SHA256SUMS.txt` 中单独的 `age-plugin-phone` 条目比对：

```sh
mkdir -p plugin
tar -xzf age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz -C plugin
shasum -a 256 plugin/age-plugin-phone
```

校验通过后，将 `plugin/age-plugin-phone` 移到 `PATH` 中的用户独立目录（例如 `~/.local/bin`，保留文件名 `age-plugin-phone`），再继续[加入 PATH 并验证](#check-path)。

:::note Ad-hoc 签名与 macOS Gatekeeper
预编译插件采用 Ad-hoc 签名，没有 Developer ID 签名，也未经过 Apple 公证。若 macOS 阻止运行，**请保持 Gatekeeper 开启**，不要移除隔离标记。请停用该副本，保留原有安装或改为[从源码编译](#build-from-source)。
:::

## 从源码安装 {#build-from-source}

配备 T2 的 Intel Mac 需要使用这种方式，Apple Silicon Mac 也可以使用。请先安装 Rust 1.88+ 和包含 macOS SDK、Swift 编译器的 Xcode Command Line Tools。以下命令为本次编译指定部署目标，确保 Intel 版插件能加载系统的 Swift 运行库。

```sh
xcrun swiftc --version
MACOSX_DEPLOYMENT_TARGET=14.0 cargo install age-plugin-phone --version '=0.1.0-rc.1' --locked
```

## 加入 PATH 并验证 {#check-path}

只运行与你的安装方式对应的**一组**命令。若使用自定义目录，请替换为实际路径。

**Apple Silicon 预编译包**（安装脚本的默认目录）

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

**Cargo 源码安装**（配备 T2 的 Intel Mac 或 Apple Silicon Mac）

```sh
export PATH="$HOME/.cargo/bin:$PATH"
type -a age-plugin-phone
"$HOME/.cargo/bin/age-plugin-phone" --version
"$HOME/.cargo/bin/age-plugin-phone" status
```

确认 `type -a` 列出的第一项是要使用的副本，且 `--version` 输出 `age-plugin-phone 0.1.0-rc.1`。请将预编译版与 Cargo 版分目录存放（如果你在 Apple Silicon 上从 Cargo 改用 `install.sh`，可以运行 `cargo uninstall age-plugin-phone` 仅移除旧可执行文件，不会删除配对状态）。

上面的 `export PATH` 仅在当前终端窗口有效。如需在 zsh 中长期生效，可将其追加到 `~/.zshrc`（例如预编译包运行 `echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc`，Cargo 安装则改用 `$HOME/.cargo/bin`）后重新打开终端。重启 [Shine](../guides/applications.md) 或其他调用程序，确认实际调用的副本——图形应用继承的 `PATH` 可能与终端不同。

在 `status` 输出中，Apple Silicon 应显示 `desktop_arch: aarch64`，Intel 应显示 `desktop_arch: x86_64`。两者都应包含以下字段。

```text
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note 关于 `status` 中的正常诊断标签
`status` 是只读检查，不会创建密钥，因此 RC 1 中输出 `macos_support: beta`、`common-transport-adb-alpha`、`macos_setup: implemented_acceptance_incomplete`、`macos_snapshot_rollback_protection: unresolved` 以及 `unverified_*` 均属正常预期，不代表安装失败。请以 `age-plugin-phone --version`（`0.1.0-rc.1`）核对安装版本。首次配对时 `setup` 会实际验证 Secure Enclave；已有配对时解密一份测试文件即可验证。
:::

如遇命令找不到、版本不对或 Swift 运行库加载失败，请参见[故障排查](../troubleshooting.md#plugin-not-found)。

## 准备 Android 和 age

从 [RC 1 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)下载 [`age-plugin-phone-0.1.0-rc.1-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-android-arm64.apk)（已签名的 Android ARM64 APK）。

安装前从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/android-signature-verification.txt)，比对两个文件的 SHA-256：

```sh
shasum -a 256 age-plugin-phone-0.1.0-rc.1-android-arm64.apk android-signature-verification.txt
```

确认 `android-signature-verification.txt` 中列出 `release_version: 0.1.0-rc.1` 和 `signature_verification: passed`。升级时请将 `certificate_sha256` 与上一版本的可信记录比对，若不同请停止。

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
- **通过 USB（`adb`）**：直接运行 `adb install -r age-plugin-phone-0.1.0-rc.1-android-arm64.apk`。

若已有旧版，请直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-rc.1`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md#upgrade-in-place)验证原配对。

:::note macOS 连接提示
在 macOS 上通过 USB 连接 Android 时，配对命令必须显式指定 `--transport adb`——默认 `auto` 策略在找不到 Wi-Fi 监听器时会回退到二维码而非 ADB。即使已授权 ADB，每次解密仍需在手机上验证。iPhone 暂不对外分发，也不支持 ADB。
:::

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
