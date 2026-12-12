---
title: "在 Windows 上安装"
sidebar_position: 1
---

# 在 Windows 上安装

安装桌面 CLI 与对应 Android 应用，在创建配对之前检查设备能力。请先阅读[支持范围与前置条件](../support.md)。

## 安装桌面 CLI

可选择下载 [Beta 4 Windows x64 ZIP](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)，也可以从源码安装。若已有配对，请先阅读[升级步骤](../guides/recovery.md)。

从源码安装时，请准备使用 MSVC 工具链的 Rust，以及包含 Windows SDK 的 Visual Studio C++ Build Tools。在 PowerShell 中执行以下命令。

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` 会更改默认 Rust 工具链。插件可执行文件必须位于 age 继承的 `PATH` 中；修改 `PATH` 后重新打开终端。`status` 是只读检查：开始配对前，它必须报告受支持的 Windows 客户端、TPM 2.0 和 Microsoft Platform Crypto Provider。

如果使用 Windows ZIP，请先对照同一版本的校验文件核对 SHA-256，查看签名验证记录，然后解压。保留 `age-plugin-phone.exe` 文件名，把所在目录加入 age 使用的 `PATH`，在该环境中运行 `age-plugin-phone --version` 和 `age-plugin-phone status`。不要将私有测试根证书安装到系统信任库。

## 安装手机应用和 age

从同一 Beta 4 发布页下载已签名的 Android ARM64 APK、Android 校验文件和签名验证记录。安装前查看签名记录，并将以下命令输出的哈希值与校验文件中的 APK 条目比较。

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk -Algorithm SHA256
```

安装校验过的 APK。若已安装旧版，请覆盖安装。若 Android 提示签名冲突，请停止安装，不要卸载应用或清除数据。打开应用后，保留已有的 StrongBox 身份。仅在首次使用时点击 **Create StrongBox identity** 并完成原生流程。确认应用显示 StrongBox 身份可用。

安装 [age](https://github.com/FiloSottile/age#installation) 1.3+。以下步骤适用于快速入门中的 USB 连接。若已有配对使用 Wi-Fi 或 QR，升级后请沿用[原连接方式](../guides/transports.md)，跳过 USB 设置。

安装 Android SDK platform-tools，用 USB 连接手机并启用 USB 调试。只授权你信任的电脑，然后检查工具和设备状态。

```powershell
age --version
adb version
adb devices -l
```

确认手机状态为 `device`。若显示 `unauthorized`，请在手机上确认授权后重新检查。不要公开设备序列号。

首次配对请继续阅读[快速入门](../quick-start.md)。若刚完成升级，请用原配对解密测试文件，再断开手机并用独立恢复身份打开同一文件。无需重新运行 `setup`。
