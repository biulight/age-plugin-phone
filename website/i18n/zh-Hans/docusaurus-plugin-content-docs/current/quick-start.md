---
title: "第一次加密与解密"
sidebar_position: 4
---

# 第一次加密与解密

先按 [Windows 安装指南](installation/windows.md)或 [macOS 安装指南](installation/macos.md)准备电脑和 Android 手机。在电脑上新建一个空目录，在其中完成下面的练习，以免覆盖已有文件。你会通过 USB 配对手机，然后用两种方式打开同一个测试文件。

## 1. 配对手机

连接已授权的 Android 设备。**先**在电脑上启动以下命令，**再**在手机上点击 **Pair · USB**：

```sh
age-plugin-phone setup --label "Test laptop" --transport adb
```

同时连接多台 ADB 设备时，添加 `--adb-serial SERIAL`，将 `SERIAL` 替换为目标设备序列号。

逐字核对两端显示的**完整 64 位指纹**（手机端会分成两行四组、每组 16 位显示；设备标签只是未经信任的提示）。确认完全一致后，在 5 分钟内向电脑提示中输入或直接粘贴该 64 位小写十六进制字符串（**不要包含空格**），然后亲自完成手机上的原生确认。

保存输出的 `Public identity stub`（公开身份存根路径）和 `Recipient`（收件人地址）。默认情况下，`setup` 会将公开身份存根（`identity-<hex>.txt`）保存在 Windows 的 `%LOCALAPPDATA%\age-plugin-phone` 或 macOS 的 `~/Library/Application Support/age-plugin-phone` 目录中。之后随时可用 `age-plugin-phone recipients -i '<identity-stub-path>'` 重新打印收件人地址。确认完成后配对才成功；如中断，请使用[恢复指南](guides/recovery.md)。

:::caution 请使用 `setup` 输出的收件人，而不是手机应用首页的地址
手机应用顶部的 **Public recipient** 区域显示的是仅含手机密钥的旧版 v1 地址。常规配对 v2 加密请始终使用 `age-plugin-phone setup`（或 `age-plugin-phone recipients`）输出的 `Recipient:` 地址。
:::

如果连接了多台 ADB 设备，继续前先按照[环境变量参考](reference/commands.md)，在执行解密的终端中设置 `AGE_PLUGIN_PHONE_ADB_SERIAL`。

## 2. 加密测试文件，验证两种解密方式

选择与你的电脑对应的一组命令。把前两行的占位符换成配对时输出的公开身份存根路径和手机收件人地址。任何命令报错时，先停下来排查。

### Windows PowerShell

生成一把单独的经典 X25519 测试恢复密钥（`-pq=false`），再把测试文件同时加密给手机和恢复密钥。加密时手机不会提示确认。

```powershell
$identityStub = "<printed-public-identity-stub-path>"
$phoneRecipient = "<printed-recipient>"
age-keygen -pq=false -o .\recovery-test-identity.txt
$recoveryRecipient = age-keygen -y .\recovery-test-identity.txt
Set-Content -NoNewline -Encoding utf8 .\probe.txt "synthetic beta probe"
age -e -r $phoneRecipient -r $recoveryRecipient -o .\probe.txt.age .\probe.txt
```

保持 USB 连接，在电脑上运行下一条命令，然后查看手机上的解密请求并完成身份验证。等待手机期间，终端默认保持静默（如需查看进度提示，可设置 `AGE_PLUGIN_PHONE_MESSAGES=1`）。电脑会把解密结果写入 `probe.phone.txt`。

```powershell
age -d -i $identityStub -o .\probe.phone.txt .\probe.txt.age
```

拔下手机的 USB 线，再用恢复密钥解密同一个文件。这一步无需手机确认，结果会写入 `probe.recovery.txt`。

```powershell
age -d -i .\recovery-test-identity.txt -o .\probe.recovery.txt .\probe.txt.age
```

将两份解密结果分别与原文件比较。两次比较都应成功，文件一致时不会输出任何内容。

```powershell
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.phone.txt -Algorithm SHA256).Hash) { throw "phone digest mismatch" }
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.recovery.txt -Algorithm SHA256).Hash) { throw "recovery digest mismatch" }
```

### macOS

生成一把单独的经典 X25519 测试恢复密钥（`-pq=false`），再把测试文件同时加密给手机和恢复密钥。加密时手机不会提示确认。

```sh
identityStub='<printed-public-identity-stub-path>'
phoneRecipient='<printed-recipient>'
age-keygen -pq=false -o recovery-test-identity.txt
recoveryRecipient=$(age-keygen -y recovery-test-identity.txt)
printf '%s' 'synthetic beta probe' > probe.txt
age -e -r "$phoneRecipient" -r "$recoveryRecipient" -o probe.txt.age probe.txt
```

保持 USB 连接，在电脑上运行下一条命令，然后查看手机上的解密请求并完成身份验证。等待手机期间，终端默认保持静默（如需查看进度提示，可设置 `AGE_PLUGIN_PHONE_MESSAGES=1`）。电脑会把解密结果写入 `probe.phone.txt`。

```sh
age -d -i "$identityStub" -o probe.phone.txt probe.txt.age
```

拔下手机的 USB 线，再用恢复密钥解密同一个文件。这一步无需手机确认，结果会写入 `probe.recovery.txt`。

```sh
age -d -i recovery-test-identity.txt -o probe.recovery.txt probe.txt.age
```

将两份解密结果分别与原文件比较。两次比较都应成功，文件一致时不会输出任何内容。

```sh
cmp probe.txt probe.phone.txt
cmp probe.txt probe.recovery.txt
```

## 3. 确认手机每次都会询问

重新连接手机，再用插件解密到一个新文件，确认手机再次提示身份验证。另起一次解密并在手机上取消，这次操作应当失败，也不应产生可用的明文。重试时需要重新确认。

不要把这个测试用恢复私钥放入仓库、验收日志或插件状态中。仅在同一电脑上配对另一部手机，不能覆盖电脑丢失的情况。删除任何身份前，先阅读[恢复指南](guides/recovery.md)，然后了解[连接方式](guides/transports.md)或[应用接入](guides/applications.md)。
