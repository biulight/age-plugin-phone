---
title: "在 Windows 上安装"
sidebar_position: 1
---

# 在 Windows 上安装

安装桌面 CLI 与对应的 Android 应用，并在创建配对之前检查设备硬件能力。请先阅读[支持范围与前置条件](../support.md)。

:::tip 正在升级已有配对？
如果你已经配对，请先阅读[升级时保留配对](../guides/recovery.md#upgrade-in-place)再安装。不要先卸载手机应用或清除数据，升级后无需重新运行 `setup`。
:::

## 安装桌面 CLI

下方文件均来自 [RC 1 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)。

下列安装方式任选**一种**。无论选择哪种下载方式，都请从同一发布页保存 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt)，以便在运行或解压前核对文件摘要（可忽略大小写）。

### PowerShell 安装脚本（推荐） {#powershell-installer}

在新建文件夹中，以普通用户身份打开 Windows PowerShell 5.1 或 PowerShell 7，先下载 `install.ps1`，暂不运行：

```powershell
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/install.ps1' -OutFile .\install.ps1
```

查看脚本内容（例如确认下载地址指向 `github.com/biulight/age-plugin-phone`，且不会修改 `PATH` 或配对目录），再将以下摘要与 `SHA256SUMS.txt` 中唯一的 `install.ps1` 条目比对（可运行 `Select-String install.ps1 .\SHA256SUMS.txt` 或直接打开 `SHA256SUMS.txt` 查看）。不一致时请停止。

```powershell
Get-FileHash .\install.ps1 -Algorithm SHA256
```

校验通过后，关闭正在运行的插件再运行脚本。脚本会核对压缩包、EXE 和版本号，默认安装到 `%LOCALAPPDATA%\Programs\age-plugin-phone`，并保留原有 `PATH` 和配对数据：

```powershell
.\install.ps1
```

安装成功后继续[加入 PATH 并验证](#check-path)。如果 PowerShell 策略阻止脚本运行，请保留策略并改用下方的便携 ZIP。

<details>
<summary>可选：自定义安装目录、版本或校验说明</summary>

- **自定义目录（`AGE_PLUGIN_PHONE_INSTALL_DIR`）**：运行 `.\install.ps1` 前设为配置目录之外的本地专用绝对路径，路径中不能有符号链接或目录联接。
- **指定版本（`AGE_PLUGIN_PHONE_VERSION`）**：默认安装 `0.1.0-rc.1`，支持 `0.1.0` 系列中的 `0.1.0-beta.7` 及后续版本。
- **校验范围**：`SHA256SUMS.txt` 中条目缺失、重复或摘要不符时请停止。该清单依赖对官方发布页的信任，若整个发布版本被替换，清单本身无法证明来源。

</details>

### 便携 ZIP {#portable-zip}

下载 [`age-plugin-phone-0.1.0-rc.1-windows-x64.zip`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-windows-x64.zip)。在下载目录中先与 `SHA256SUMS.txt` 核对 ZIP 摘要，暂不解压：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-rc.1-windows-x64.zip -Algorithm SHA256
```

仅在摘要一致后，才解压到名为 `plugin` 的**新目录**：

```powershell
Expand-Archive -LiteralPath .\age-plugin-phone-0.1.0-rc.1-windows-x64.zip -DestinationPath .\plugin
```

仍在同一个 PowerShell 窗口中，将 EXE 摘要与 `SHA256SUMS.txt` 中单独的 `age-plugin-phone.exe` 条目比对：

```powershell
Get-FileHash .\plugin\age-plugin-phone.exe -Algorithm SHA256
```

校验通过后，将文件夹移到固定位置，例如 `C:\Tools\age-plugin-phone`。保留 EXE 文件名和[随包提供的 Wi-Fi 防火墙辅助脚本](../troubleshooting.md#wi-fi)，再用这个目录继续[加入 PATH 并验证](#check-path)。

:::note Windows SmartScreen 提示
EXE 未签名，SmartScreen 可能提示「未知发布者」。**请保持 Windows 安全防护开启**，不要关闭 SmartScreen。仅在完成上方 SHA-256 校验后再决定是否运行；如果 SmartScreen 阻止运行，或你不希望运行未签名的下载程序，请停用该副本（保留原有安装）并改为[从源码安装](#build-from-source)。
:::

### 加入 PATH 并验证 {#check-path}

1. 在**编辑账户的环境变量**中，将 `%LOCALAPPDATA%\Programs\age-plugin-phone`（或你的自定义安装目录）加入用户 **Path**，然后重新打开一个 PowerShell 窗口。如果你配合 [**Shine**](../guides/applications.md) 使用，修改 `PATH` 后请重启 Shine。
2. 先检查新装版本是否排在 `PATH` 最前面，确认没有旧副本或包装脚本抢占优先级：

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone.exe -All
Get-Command age-plugin-phone -All
```

如果任一命令找不到插件或优先匹配其他副本、包装脚本，请先调整 `PATH`。随后直接用绝对路径测试新装的 EXE，确认版本号和硬件状态正常（自定义目录或便携 ZIP 用户请改成实际路径）：

```powershell
$pluginExe = "$env:LOCALAPPDATA\Programs\age-plugin-phone\age-plugin-phone.exe"
& $pluginExe --version
& $pluginExe status
```

确认 `--version` 输出为 `age-plugin-phone 0.1.0-rc.1`，且只读的 `status` 检查中以下平台行均为 `supported`：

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
`status` 中的 `alpha` 字段名（`common-transport-adb-alpha`、`windows_alpha_support`）为历史沿用名称。请以 `age-plugin-phone --version`（`0.1.0-rc.1`）为准核对桌面插件版本。
:::

<details>
<summary>找不到命令或版本号不对？</summary>

如果只想先在当前 PowerShell 窗口临时测试、暂不修改用户环境变量，可将 `<plugin-folder>` 替换为安装目录后执行：

```powershell
$env:Path = '<plugin-folder>;' + $env:Path
```

重新执行上方三条路径检查命令。保留配对数据，详情见[故障排查](../troubleshooting.md#plugin-not-found)。

</details>

### 从源码安装 {#build-from-source}

<details>
<summary>从源码安装（Cargo）</summary>

安装使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools，然后在 PowerShell 中执行：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-rc.1' --locked
```

`rustup default` 会更改默认 Rust 工具链。Cargo 会将 `age-plugin-phone.exe` 安装到 `%USERPROFILE%\.cargo\bin`；请确保该目录位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

</details>

## 安装手机应用和 age

从 [RC 1 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)下载 [`age-plugin-phone-0.1.0-rc.1-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-android-arm64.apk)（已签名的 Android ARM64 APK）。

安装前从同一发布页下载 [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt) 和 [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/android-signature-verification.txt)，比对两个文件的 SHA-256（忽略大小写）：

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-rc.1-android-arm64.apk -Algorithm SHA256
Get-FileHash .\android-signature-verification.txt -Algorithm SHA256
```

确认 `android-signature-verification.txt` 中列出 `release_version: 0.1.0-rc.1` 和 `signature_verification: passed`。升级时请将 `certificate_sha256` 与上一版本的可信记录比对，若不同请停止。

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
- **通过 USB（`adb`）**：直接运行 `adb install -r .\age-plugin-phone-0.1.0-rc.1-android-arm64.apk`。

如果手机上已有旧版，直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对版本 `0.1.0-rc.1`，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md#upgrade-in-place)验证原配对。

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
