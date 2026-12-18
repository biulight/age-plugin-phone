---
title: "在 Windows 上安装"
sidebar_position: 1
---

# 在 Windows 上安装

安装桌面 CLI 与对应的 Android 应用，并在创建配对之前检查设备硬件能力。请先阅读[支持范围与前置条件](../support.md)。

:::tip 正在从旧测试版升级？
如果你已有旧版配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。保留现有电脑状态和手机应用数据，升级后无需重新运行 `setup`。
:::

## 安装桌面 CLI

下方文件均来自 [Beta 7 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)。

### PowerShell 安装脚本（推荐） {#powershell-installer}

使用普通用户账户打开 Windows PowerShell 5.1 或 PowerShell 7，执行：

```powershell
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/install.ps1' -OutFile .\install.ps1
.\install.ps1
```

脚本会自动下载对应的 `v0.1.0-beta.7` 安装包、核对 SHA-256 摘要和版本号，并将 `age-plugin-phone.exe` 安装到 `%LOCALAPPDATA%\Programs\age-plugin-phone`，不会改动你原有的 `PATH` 和配对数据。如果系统禁止运行 `.ps1` 脚本，请直接改用下方的便携 ZIP。

<details>
<summary>可选：运行前核对脚本摘要或自定义安装目录</summary>

运行 `.\install.ps1` 前，可以先下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/SHA256SUMS.txt)、查看脚本内容，并将下方输出的 SHA-256 与清单中的 `install.ps1` 一行逐位比对（忽略大小写）：

```powershell
Get-FileHash .\install.ps1 -Algorithm SHA256
```

如需更改安装位置，可在运行 `.\install.ps1` 前将 `AGE_PLUGIN_PHONE_INSTALL_DIR` 设为专用的本地绝对路径（位于插件配置目录之外，且不包含符号链接或目录联接）。脚本默认安装所属版本（`0.1.0-beta.7`），也可以通过 `AGE_PLUGIN_PHONE_VERSION` 指定其他受支持版本。如果正在升级，请先关闭正在运行的 `age-plugin-phone.exe`。

</details>

:::note Windows SmartScreen 提示
测试版暂未购买商业代码签名证书，首次运行时 **Windows SmartScreen** 可能会提示「未知发布者」。请确认文件来自官方 GitHub Releases 页面（也可按需核对 SHA-256 摘要）后再放行，无需关闭 Windows 安全防护。
:::

### 加入 PATH 并验证 {#check-path}

1. 在**编辑账户的环境变量**中，将 `%LOCALAPPDATA%\Programs\age-plugin-phone`（或你的自定义安装目录）加入用户 **Path**，然后重新打开一个 PowerShell 窗口。如果你配合 **Shine** 使用，修改 `PATH` 后请重启 Shine。
2. 检查已安装的版本与硬件支持状态：

```powershell
age-plugin-phone --version
age-plugin-phone status
```

确认 `--version` 输出为 `age-plugin-phone 0.1.0-beta.7`，且只读的 `status` 检查中以下平台行均为 `supported`：

```text
status: common-transport-adb-alpha
...
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note 关于 `status` 中的历史 `alpha` 字段名
`status` 中的 `alpha` 字段名（`common-transport-adb-alpha`、`windows_alpha_support`）为历史沿用名称。请以 `age-plugin-phone --version`（`0.1.0-beta.7`）为准核对桌面插件版本。
:::

<details>
<summary>找不到命令或版本号不对？</summary>

如果只想先在当前 PowerShell 窗口临时测试、暂不修改用户环境变量，可将 `<plugin-folder>` 替换为安装目录后执行：

```powershell
$env:Path = '<plugin-folder>;' + $env:Path
```

若电脑上残留旧版插件、包装脚本或 Cargo 编译版导致调用了错误文件，请在新 PowerShell 窗口检查排在前面的路径：

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone -All
```

处理 `PATH` 冲突时不要删除配对数据，调整后重新运行 `age-plugin-phone --version`。详情见[故障排查](../troubleshooting.md#plugin-not-found)。

</details>

### 其他方式：便携 ZIP 或从源码安装

<details>
<summary>便携 ZIP</summary>

从 [Beta 7 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)下载 [`age-plugin-phone-0.1.0-beta.7-windows-x64.zip`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/age-plugin-phone-0.1.0-beta.7-windows-x64.zip)，解压到一个固定目录（例如 `C:\Tools\age-plugin-phone`），并保留文件名 `age-plugin-phone.exe`。如需使用 Wi-Fi 防火墙配置指南，请保留随包的 `windows-wifi-firewall.ps1` 辅助脚本。完成后按[加入 PATH 并验证](#check-path)操作。

运行前如需对照 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/SHA256SUMS.txt) 校验完整性（在对应文件所在目录分别执行）：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-windows-x64.zip -Algorithm SHA256
Get-FileHash .\age-plugin-phone.exe -Algorithm SHA256
```

</details>

<details>
<summary>从源码安装（Cargo）</summary>

安装使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools，然后在 PowerShell 中执行：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.7' --locked
```

`rustup default` 会更改默认 Rust 工具链。Cargo 会将 `age-plugin-phone.exe` 安装到 `%USERPROFILE%\.cargo\bin`；请确保该目录位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

</details>

## 安装手机应用和 age

从 [Beta 7 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)下载 [`age-plugin-phone-0.1.0-beta.7-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/age-plugin-phone-0.1.0-beta.7-android-arm64.apk)（已签名的 Android ARM64 APK，构建号 `1003`）。

<details>
<summary>可选：核对 APK 校验和与签名记录</summary>

从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/android-signature-verification.txt)，比对两个文件的 SHA-256（忽略大小写）：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk -Algorithm SHA256
Get-FileHash .\android-signature-verification.txt -Algorithm SHA256
```

确认 `android-signature-verification.txt` 中的 `release_version` 为 `0.1.0-beta.7`、`version_code` 为 `1003`、`signature_verification` 为 `passed`。升级时也可以将 `certificate_sha256` 与上一版本的可信记录比对，若不同请停止。

</details>

安装 [age](https://github.com/FiloSottile/age#installation) 1.3 或更高版本，运行 `age --version` 确认版本。使用 Wi-Fi 或二维码时，将 APK 传到手机即可，跳过下方 USB 步骤。参见[选择连接方式](../guides/transports.md)。

### 仅开发者 USB 需要的步骤

安装 [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) 以使用 `adb`。

在 Android 手机上开启**开发者选项**和 **USB 调试**，用数据线连接电脑，仅在你信任的这台电脑上确认 RSA 调试授权。随后检查工具和连接状态：

```powershell
adb version
adb devices -l
```

确认手机状态显示为 `device`。如果显示 `unauthorized`，请解锁手机并同意 USB 调试授权弹窗后重新运行 `adb devices -l`。不要公开设备序列号。

### 在 Android 上安装 Lumekey

将 APK 安装到手机：

- **不用 USB**：把 APK 传到手机本地打开安装。Android 可能会提示为文件管理器或浏览器开启「安装未知应用」权限。
- **通过 USB（`adb`）**：直接运行 `adb install -r .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk`。

如果手机上已有旧版，直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-beta.7`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md#upgrade-in-place)验证原配对。

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
