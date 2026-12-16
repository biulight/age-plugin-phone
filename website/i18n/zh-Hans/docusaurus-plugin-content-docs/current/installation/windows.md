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

从 [Beta 6 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)下载以下三个文件：

- [`age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip)
- [`age-plugin-phone-0.1.0-beta.6-windows-SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-SHA256SUMS.txt)（校验文件）
- [`age-plugin-phone-0.1.0-beta.6-windows-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-signature-verification.txt)（签名验证记录）

确认签名记录中的 `release_version` 为 `0.1.0-beta.6`、`custom_root_chain_validation` 为 `Valid`。在 PowerShell 中先切换到下载目录（例如 `cd ~\Downloads`），计算 ZIP 的 SHA-256，与校验文件中 ZIP 一行比对（大小写可忽略）。若不一致，请停止，不要解压。

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip -Algorithm SHA256
```

将 ZIP 解压到一个固定目录（例如 `C:\Tools\age-plugin-phone`），并保留文件名 `age-plugin-phone.exe`。切换到解压目录运行以下命令，将结果与校验文件中 EXE 一行比对（不要拿它去对照签名记录里的 `Hash of file`——后者是 Authenticode 摘要，计算范围不同，数值不同属正常）。校验一致后才可运行 EXE。

```powershell
Get-FileHash .\age-plugin-phone.exe -Algorithm SHA256
```

:::caution 测试签名与 Windows SmartScreen 提示
`age-plugin-phone.exe` 使用私有测试根证书签名，而非公开商业证书，因此 Windows 默认不识别发布者，首次运行时可能弹出 **Windows SmartScreen** 提示。请先确认 SHA-256 与发布页校验文件一致，且**切勿**将任何测试证书导入 Windows 的「受信任的根证书颁发机构」。
:::

**将解压目录永久加入用户 `PATH`（推荐）：**

1. 按 **Win** 键，搜索并打开**编辑账户的环境变量**。
2. 在**用户变量**中选中 **Path** → **编辑** → **新建**，填入解压目录路径。
3. 点击**确定**保存，然后**重新打开一个新的 PowerShell 窗口**并检查安装：

```powershell
age-plugin-phone --version
age-plugin-phone status
```

如果你只想在**当前 PowerShell 窗口临时试用**而不修改系统环境变量，可以先执行下面第一行再检查：

```powershell
$env:Path = '<extracted-folder>;' + $env:Path
age-plugin-phone --version
age-plugin-phone status
```

这种临时设置在关闭当前 PowerShell 窗口后会失效，直接从开始菜单或桌面启动的 Shine 等图形应用也不会继承它。使用 Shine 时，请确认它实际调用的 `age-plugin-phone.exe` 路径和版本。

### 方式 B：从源码安装

安装使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools，然后在 PowerShell 中执行：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.6' --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` 会更改默认 Rust 工具链。Cargo 会将 `age-plugin-phone.exe` 安装到 `%USERPROFILE%\.cargo\bin`；请确保该目录位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

### 核对 `status` 输出

`age-plugin-phone status` 是只读检查。配对前确认以下平台检查行均为 `supported`：

```text
status: common-transport-adb-alpha
...
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note 核对桌面插件版本
`status` 中的 `alpha` 字段名（`common-transport-adb-alpha`、`windows_alpha_support`）为历史沿用名称。请运行 `age-plugin-phone --version`，确认输出包含 `0.1.0-beta.6`。
:::

## 安装手机应用和 age

从同一 [Beta 6 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)下载以下三个文件：

- [`age-plugin-phone-0.1.0-beta.6-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-arm64.apk)（已签名的 Android ARM64 APK；构建号 `1002`）
- [`age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt)（校验文件）
- [`age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt)（签名验证记录）

确认签名记录中的 `release_version` 为 `0.1.0-beta.6`。在下载目录中将下面命令的输出与校验文件中 APK 一行逐位比对（大小写可忽略）。若不一致，请停止安装。

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.6-android-arm64.apk -Algorithm SHA256
```

安装 [age](https://github.com/FiloSottile/age#installation) 1.3 或更高版本，运行 `age --version` 确认版本。使用 Wi-Fi 或二维码时，将校验过的 APK 传到手机，跳过下方 USB 步骤。参见[选择连接方式](../guides/transports.md)。

### 仅开发者 USB 需要的步骤

安装 [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) 以使用 `adb`。

在 Android 手机上开启**开发者选项**和 **USB 调试**，用数据线连接电脑，仅在你信任的这台电脑上确认 RSA 调试授权。随后检查工具和连接状态：

```powershell
adb version
adb devices -l
```

确认手机状态显示为 `device`。如果显示 `unauthorized`，请解锁手机并同意 USB 调试授权弹窗后重新运行 `adb devices -l`。不要公开设备序列号。

### 在 Android 上安装 Lumekey

将校验过的 APK 安装到手机：

- **不用 USB**：把校验过的 APK 传到手机本地打开安装。Android 可能会提示为文件管理器或浏览器开启「安装未知应用」权限，请确认安装的是刚校验过 SHA-256 的文件。
- **通过 USB（`adb`）**：直接运行 `adb install -r .\age-plugin-phone-0.1.0-beta.6-android-arm64.apk`。

如果手机上已有旧版，直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-beta.6`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md)验证原配对。

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
