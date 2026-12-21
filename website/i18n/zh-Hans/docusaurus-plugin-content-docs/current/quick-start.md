---
title: "第一次加密与解密"
sidebar_position: 4
---

# 第一次加密与解密

按 [Windows 安装指南](installation/windows.md)或 [macOS 安装指南](installation/macos.md)准备电脑和 Android 手机，并新建一个空目录存放测试文件。已有配对？请先[核对升级步骤](guides/recovery.md#upgrade-in-place)，然后用原存根和[电脑导出的配对地址](guides/recipients.md)直接从第 2 步开始。

## 1. 配对手机

在 Lumekey 创建身份后点**添加电脑**，或进入**设备 → 添加电脑**。下面两种方式**任选一种**——注意 Wi-Fi 和 USB 的启动先后顺序相反。命令里的 `"My PC"` 可换成任何方便你识别的电脑名。

- **Wi-Fi（先手机，后电脑）**：两端连入可互通的同一 IPv4 局域网。先在手机点 **Wi-Fi 配对 → 开始等待**，再在电脑执行：

```sh
age-plugin-phone setup --label "My PC" --transport wifi
```

- **开发者 USB（先电脑，后手机）**：连接 Android 手机并授权 ADB。**先执行下方命令**，再在手机点**开发者 USB 配对 → 连接电脑**。若有多台设备，配对时加上 `--adb-serial SERIAL`，解密时设置 [`AGE_PLUGIN_PHONE_ADB_SERIAL`](reference/commands.md#environment-variables)。

```sh
age-plugin-phone setup --label "My PC" --transport adb
```

**核对并确认 64 位配对指纹：**

1. 逐位核对两端显示的**全部 64 位配对指纹**。电脑名称未经验证。任何一位不同请立即取消。
2. 核对无误后，在 Lumekey 的原生配对对话框中点**指纹一致，确认配对**。
3. 逐位核对一致后，直接复制电脑终端显示的 64 位连续小写十六进制字符串并粘贴（或手动输入，**不含空格**），按回车确认。电脑端配对会话的 5 分钟时限包含等待手机响应的时间。

保存电脑输出的 `Public identity stub`（公开身份存根路径）和 `Recipient`（收件人地址）。默认存根保存在 Windows 的 `%LOCALAPPDATA%\age-plugin-phone` 或 macOS 的 `~/Library/Application Support/age-plugin-phone`，随时可运行 `age-plugin-phone recipients -i "<identity-stub-path>"` 重新查看收件人地址。若配对中断，请按[恢复中断的配对](guides/recovery.md#interrupted-setup)处理。

:::caution 请使用电脑输出的配对地址
Lumekey 中**设置 → 公开地址**里的**手机地址 · v1** 仅用于兼容旧格式。加密新文件请始终使用电脑端 `setup` 或 [`age-plugin-phone recipients`](guides/recipients.md) 输出的地址。
:::

## 2. 加密测试文件，验证两种解密方式

选择与你的电脑对应的一组命令。把前两行的占位符换成配对时输出的公开身份存根路径和手机收件人地址。任何命令报错时，先停下来排查。

通过 Wi-Fi 解密前，在**首页**开启 **Wi-Fi 自动监听**，保持 Lumekey 在前台，等到显示**等待验证请求**。通过 USB 解密时，请保持已授权的手机连接。

### Windows PowerShell

生成一把单独的经典 X25519 测试恢复密钥（`-pq=false` 可在 `age 1.4+` 中保持密钥简短并兼容 `age 1.3+`；若报错不支持该参数，请检查 `age --version` 是否为 1.3 或更新版本），再把测试文件同时加密给手机和恢复密钥。加密时手机不会提示确认。

```powershell
$identityStub = "<printed-public-identity-stub-path>"
$phoneRecipient = "<printed-recipient>"
age-keygen -pq=false -o .\recovery-test-identity.txt
$recoveryRecipient = age-keygen -y .\recovery-test-identity.txt
Set-Content -NoNewline -Encoding utf8 .\probe.txt "synthetic test file"
age -e -r $phoneRecipient -r $recoveryRecipient -o .\probe.txt.age .\probe.txt
```

用手机授权解密。确认手机上的请求是自己刚发起的，再按系统提示验证。等待时终端默认静默无输出——如果想看进度提示，可先执行 `$env:AGE_PLUGIN_PHONE_MESSAGES = "1"`。请先确认命令成功，再使用 `probe.phone.txt`。

```powershell
age -d -i $identityStub -o .\probe.phone.txt .\probe.txt.age
```

退出 Lumekey，拔下连接手机的 USB 线（如有）。用独立恢复密钥打开同一个文件——这应当在不提示手机的情况下直接成功。

```powershell
age -d -i .\recovery-test-identity.txt -o .\probe.recovery.txt .\probe.txt.age
```

查看两份解密内容（应输出 `synthetic test file`），并校验 SHA-256 哈希与原文件完全一致（一致时后两行不会输出任何内容）：

```powershell
Get-Content .\probe.phone.txt
Get-Content .\probe.recovery.txt
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.phone.txt -Algorithm SHA256).Hash) { throw "phone digest mismatch" }
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.recovery.txt -Algorithm SHA256).Hash) { throw "recovery digest mismatch" }
```

### macOS

生成一把单独的经典 X25519 测试恢复密钥（`-pq=false` 可在 `age 1.4+` 中保持密钥简短并兼容 `age 1.3+`；若报错不支持该参数，请检查 `age --version` 是否为 1.3 或更新版本），再把测试文件同时加密给手机和恢复密钥。加密时手机不会提示确认。

```sh
identityStub='<printed-public-identity-stub-path>'
phoneRecipient='<printed-recipient>'
age-keygen -pq=false -o recovery-test-identity.txt
recoveryRecipient=$(age-keygen -y recovery-test-identity.txt)
printf '%s' 'synthetic test file' > probe.txt
age -e -r "$phoneRecipient" -r "$recoveryRecipient" -o probe.txt.age probe.txt
```

用手机授权解密。确认手机上的请求是自己刚发起的，再按系统提示验证。等待时终端默认静默无输出——如果想看进度提示，可在命令前加上 `AGE_PLUGIN_PHONE_MESSAGES=1`。请先确认命令成功，再使用 `probe.phone.txt`。

```sh
age -d -i "$identityStub" -o probe.phone.txt probe.txt.age
```

退出 Lumekey，拔下连接手机的 USB 线（如有）。用独立恢复密钥打开同一个文件——这应当在不提示手机的情况下直接成功。

```sh
age -d -i recovery-test-identity.txt -o probe.recovery.txt probe.txt.age
```

查看两份解密内容（应输出 `synthetic test file`），并用 `cmp` 校验与原文件逐字节一致（一致时 `cmp` 不会输出任何内容）：

```sh
cat probe.phone.txt; echo
cat probe.recovery.txt; echo
cmp probe.txt probe.phone.txt
cmp probe.txt probe.recovery.txt
```

## 3. 确认手机每次都会询问

恢复连接，换一个输出文件名再次用手机解密，这次在手机上点**取消**。命令应失败，不能产生可用的明文。若使用 Wi-Fi，等 Lumekey 首页显示**等待验证请求**后，在电脑上重新发起解密，确认手机再次要求验证。无法重试时请查看 [Wi-Fi 排查步骤](troubleshooting.md#wi-fi)。

不要把这个测试恢复私钥提交到代码仓库、贴进问题报告，或放进插件配置目录中。注意，仅在同一电脑上配对第二部手机，不能覆盖电脑丢失的情况。删除任何身份前，先阅读[升级、撤销与恢复](guides/recovery.md)，然后了解[连接方式](guides/transports.md)或[应用接入](guides/applications.md)。
