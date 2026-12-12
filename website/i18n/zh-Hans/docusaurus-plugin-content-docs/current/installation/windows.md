---
title: "在 Windows 上安装"
sidebar_position: 1
---

# 在 Windows 上安装

安装桌面 CLI 与对应的 Android 应用，并在创建配对之前检查设备硬件能力。请先阅读[支持范围与前置条件](../support.md)。

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md)再安装。保留现有电脑状态和手机应用数据，升级后无需重新运行 `setup`。
:::

## 安装桌面 CLI

大多数用户建议直接使用预编译的 Windows x64 ZIP；如果你习惯用 Rust 编译，也可以从源码安装。

### 方式 A：Windows x64 ZIP（推荐）

从 [Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)下载 Windows x64 ZIP（`age-plugin-phone-0.1.0-beta.4-windows-x64-beta-test-signed.zip`）、对应的校验文件（`age-plugin-phone-0.1.0-beta.4-windows-SHA256SUMS.txt`）以及签名验证记录（`age-plugin-phone-0.1.0-beta.4-windows-signature-verification.txt`）。

解压前先查看签名验证记录，并核对 ZIP 的 SHA-256 是否与校验文件一致：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-windows-x64-beta-test-signed.zip -Algorithm SHA256
```

将 ZIP 解压到任意目录，保留文件名 `age-plugin-phone.exe`。该可执行文件使用私有测试根证书签名，而非公开受信任的商业证书，因此 Windows 默认不会将其显示为受信任签名。**切勿**将任何测试证书导入 Windows 的「受信任的根证书颁发机构」。

将解压目录加入 `age` 可继承的 `PATH`（建议写入 Windows 用户环境变量后重新打开 PowerShell；或如下先在当前 PowerShell 会话中临时生效），然后验证安装：

```powershell
$env:Path = '<extracted-folder>;' + $env:Path
age-plugin-phone --version
age-plugin-phone status
```

### 方式 B：从源码安装

安装使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools，然后在 PowerShell 中执行：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` 会更改默认 Rust 工具链。Cargo 会将 `age-plugin-phone.exe` 安装到 `%USERPROFILE%\.cargo\bin`；请确保该目录位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

### 核对 `status` 输出

`age-plugin-phone status` 是只读检查。配对前确认以下平台检查行均为 `supported`：

```text
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note Beta 4 中的历史 `alpha` 字样
如果在命令输出中看到 `status: common-transport-adb-alpha`、`windows_alpha_support: supported`，或在手机应用顶部看到 `AGE IDENTITY · ALPHA`，这是 Beta 4 保留的既有字段名，并不表示装错了版本。实际版本号以 `age-plugin-phone --version` 输出的 `0.1.0-beta.4` 为准。
:::

## 安装手机应用和 age

从同一 [Beta 4 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)下载已签名的 Android ARM64 APK（`age-plugin-phone-0.1.0-beta.4-android-arm64.apk`）、Android 校验文件和签名验证记录。安装前查看签名记录，并核对 APK 的哈希值是否与校验文件一致：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk -Algorithm SHA256
```

安装 [age](https://github.com/FiloSottile/age#installation) 1.3+ 和 [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools)（`adb`）。如果你打算使用 Wi-Fi 或 QR 而非 USB 配对，可以跳过以下 USB 步骤，直接参考[选择连接方式](../guides/transports.md)。

在 Android 手机上开启**开发者选项**和 **USB 调试**，用数据线连接电脑，仅在你信任的这台电脑上确认 RSA 调试授权。随后检查工具和连接状态：

```powershell
age --version
adb version
adb devices -l
```

确认手机状态显示为 `device`。如果显示 `unauthorized`，请解锁手机并同意 USB 调试授权弹窗后重新运行 `adb devices -l`。不要公开设备序列号。

将校验过的 APK 安装到手机（可传到手机本地安装，或直接运行 `adb install -r .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk`）。如果手机上已有旧版，直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开手机应用（应用界面目前为英文）。首次使用时点击 **Create StrongBox identity** 并完成系统生物识别/PIN 流程，确认右上角状态变为 **Ready**。

继续阅读[第一次加密与解密](../quick-start.md)。
