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

先在[官方发布页](https://github.com/biulight/age-plugin-phone/releases)选择一个版本。请等 `v0.1.0-beta.7` 测试版发布后再使用下方 Beta 7 步骤。如果尚未发布，新用户可使用 [Beta 6 安装包](#beta-6)和它自己的校验文件。不要混用不同版本的文件。

### Beta 7 · PowerShell 或便携 ZIP {#beta-7}

下载 `SHA256SUMS.txt`。它列出其余五个下载文件和 ZIP 内 EXE 的摘要，不包含清单自身。从以下两种安装方式中**任选一种**。将 `Get-FileHash` 输出的全部 64 位字符与同名文件的记录逐位比对，忽略大小写。缺少记录或摘要不符时请停止。`release-evidence.json` 记录了提交、构建运行及尝试编号、文件摘要和 Android 签名证书指纹。

:::caution Windows 可执行文件未签名
SmartScreen 可能发出警告，请保持 Windows 安全防护开启。SHA-256 用于对照可信发布记录检查文件完整性。能替换整套下载文件的人也能替换校验文件。安装脚本无法验证自身来源。
:::

**PowerShell 安装脚本。** 使用普通用户账户打开 Windows PowerShell 5.1 或 PowerShell 7，在校验文件所在目录保存指定版本的脚本。

```powershell
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/install.ps1' -OutFile .\install.ps1
Get-FileHash .\install.ps1 -Algorithm SHA256
```

先阅读脚本并核对摘要，再关闭正在运行的插件。默认目录为 `%LOCALAPPDATA%\Programs\age-plugin-phone`。如需更改，请将 `AGE_PLUGIN_PHONE_INSTALL_DIR` 设为可写的专用本地目录，使用带盘符的绝对路径，不经过目录联接或符号链接。安装目录应位于默认和自定义配置目录之外。保留原配对的位置。

```powershell
$env:AGE_PLUGIN_PHONE_VERSION = '0.1.0-beta.7'
.\install.ps1
```

脚本会先校验 ZIP、解压出的 EXE 和版本，再替换插件。它只安装 EXE，保留原有 PATH。若系统禁止执行脚本，请改用 ZIP。若替换失败，请保留提示中的备份，检查旧文件后再重试。

**便携 ZIP。** 下载 `age-plugin-phone-0.1.0-beta.7-windows-x64.zip`，先校验再解压。

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-windows-x64.zip -Algorithm SHA256
```

解压到专用目录。进入该目录，按 **EXE 自己的记录**核对摘要，通过后才能运行。需要配置 Wi-Fi 防火墙时请保留随包的辅助脚本。

```powershell
Get-FileHash .\age-plugin-phone.exe -Algorithm SHA256
```

接下来请[检查 PATH](#check-path) 并安装配套的 Android 应用，跳过 Beta 6 下载步骤。

### Beta 6 · 测试签名 ZIP {#beta-6}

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

### 两个版本都要检查 PATH {#check-path}

在**编辑账户的环境变量**中将插件目录加入用户 **Path**，然后重新打开 PowerShell。若只想在当前窗口临时检查，请将 `<plugin-folder>` 替换为已核对的安装目录，执行以下命令。

```powershell
$env:Path = '<plugin-folder>;' + $env:Path
```

**先检查命令会调用哪个文件。** 查看每条命令的首个结果，包括省略 `.exe` 时的结果。包装脚本、别名或旧版 Cargo 安装的插件都可能排在前面。

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone.exe -All
Get-Command age-plugin-phone -All
```

**任一查询没有结果，或首个结果没有指向已校验的 EXE 时，请停止。** 处理用户、系统或应用路径冲突后，在新窗口重新检查。不要删除配对数据。确认路径后，直接运行已校验的文件。下例使用安装脚本的默认目录。使用便携版或自定义目录时，请将第一行改为实际核对过的绝对路径，例如 `$pluginExe = 'C:\Tools\age-plugin-phone\age-plugin-phone.exe'`。

```powershell
$pluginExe = Join-Path $env:LOCALAPPDATA 'Programs\age-plugin-phone\age-plugin-phone.exe'
& $pluginExe --version
& $pluginExe status
```

确认版本和硬件支持状态符合预期后再继续。永久修改 PATH 后请重启 Shine。在当前终端之外启动的应用不会继承临时修改。[检查 age 和 Shine 实际调用的进程](../guides/applications.md)。

### 从源码安装（以 Beta 6 为例）

安装使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools，然后在 PowerShell 中执行：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.6' --locked
```

`rustup default` 会更改默认 Rust 工具链。Cargo 会将 `age-plugin-phone.exe` 安装到 `%USERPROFILE%\.cargo\bin`；请确保该目录位于 `age` 继承的 `PATH` 中，修改 `PATH` 后重新打开终端。

使用 Cargo 安装的 EXE 绝对路径重复 [PATH 检查](#check-path)。使用 Beta 7 时，请等 crates.io 上有该版本后再将版本参数替换为 `=0.1.0-beta.7`。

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
`status` 中的 `alpha` 字段名（`common-transport-adb-alpha`、`windows_alpha_support`）为历史沿用名称。请确认已核对的可执行文件的 `--version` 输出包含 `0.1.0-beta.7`（Beta 6 显示 `0.1.0-beta.6`）。
:::

## 安装手机应用和 age

**Beta 7。** 从同一发布页下载签名 APK 和 `android-signature-verification.txt`，用 `SHA256SUMS.txt` 校验两个文件。确认 `release_version` 为 `0.1.0-beta.7`、`version_code` 为 `1003`、`signature_verification` 为 `passed`。升级时还要将 `certificate_sha256` 与已安装版本的可信记录进行比对，若不同请停止。

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk -Algorithm SHA256
Get-FileHash .\android-signature-verification.txt -Algorithm SHA256
```

**仅限 Beta 6。** 从同一 [Beta 6 发布页](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)下载以下三个文件：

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
- **通过 USB（`adb`）**：直接运行 `adb install -r .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk`（Beta 6 使用 `age-plugin-phone-0.1.0-beta.6-android-arm64.apk`）。

如果手机上已有旧版，直接覆盖安装；若 Android 提示签名冲突，请立即停止，不要卸载应用或清除数据。

打开 **Lumekey**。点欢迎页的地球图标，可选择简体中文、英语或跟随系统（以后可在**设置 → 语言**中切换）。

- **首次安装**：先在系统设置中开启锁屏并录入强生物识别信息。点**开始使用 → 创建身份**，看到**身份已创建**后点**添加电脑**。
- **原地升级**：在**设置 → 关于 Lumekey**中核对所选版本，再到**设备**查看原电脑。若应用要求重新创建身份，请停止操作并保留应用数据。原配对还在时，跳过配对步骤，按[升级指南](../guides/recovery.md)验证原配对。

首次配对请继续阅读[第一次加密与解密](../quick-start.md)。
