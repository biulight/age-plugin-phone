---
title: "故障排查"
sidebar_position: 6
---

# 故障排查

请从只读检查开始，并保留现有配对状态。**不要手动删除插件配置目录里的任何文件**（例如密钥、重放状态、待处理文件或清理日志）来试图让失败的操作继续。

## age 找不到插件 {#plugin-not-found}

在实际调用 `age` 的终端或应用环境中运行 `age-plugin-phone --version`。可执行文件必须保留 `age-plugin-phone` 名称（Windows 上为 `age-plugin-phone.exe`）。修改 `PATH` 后需要重新打开终端；图形应用需单独检查。确认公开存根是通过 `-i` 传入，而不是 `-R`。

[Windows PowerShell 安装脚本](installation/windows.md#powershell-installer)和 [macOS 安装脚本](installation/macos.md#install-plugin)都不会修改 `PATH`：

- **Windows**：将安装目录（默认 `%LOCALAPPDATA%\Programs\age-plugin-phone`）加入用户 `Path` 后，在新 PowerShell 窗口运行 `where.exe age-plugin-phone` 和 `Get-Command age-plugin-phone -All`，确认排在前面的不是旧版插件或包装脚本。若升级替换失败，请保留提示中的备份，关闭正在运行的插件进程后再重试。若系统禁止执行脚本，请改用便携 ZIP。
- **macOS**：在新终端窗口运行 `type -a age-plugin-phone`，将要使用的副本所在目录放在 `PATH` 最前面。Apple Silicon 安装脚本默认安装到 `~/.local/bin`，Cargo 默认安装到 `~/.cargo/bin`（若从 Cargo 改用 `install.sh`，可运行 `cargo uninstall age-plugin-phone` 仅移除旧可执行文件，不会删除配对状态）。若 Gatekeeper 阻止预编译插件运行，请保持 Gatekeeper 开启并改为[从源码安装](installation/macos.md#build-from-source)。
- **配备 T2 的 Intel Mac**：如果 `dyld` 无法加载 `libswiftCore.dylib`，请按[源码安装步骤](installation/macos.md#build-from-source)指定 `MACOSX_DEPLOYMENT_TARGET=14.0`，在 Cargo 命令末尾加上 `--force` 重新编译同一版本。

## 忘了存根路径或收件人地址

默认情况下，`setup` 会将公开身份存根（`identity-<hex>.txt`）保存在：

- **Windows**：`%LOCALAPPDATA%\age-plugin-phone`
- **macOS**：`~/Library/Application Support/age-plugin-phone`

（如果设置了自定义 `AGE_PLUGIN_PHONE_CONFIG_DIR`，则在对应目录中。）找到存根文件路径后，无需连接手机即可随时重新打印收件人地址：

```sh
age-plugin-phone recipients -i "<identity-stub-path>"
```

## 解密命令没有输出或看似卡住

为了保持标准 `age` 输出简洁，USB 和 Wi-Fi 的进度提示默认关闭。在运行 `age` 的终端中设置 `AGE_PLUGIN_PHONE_MESSAGES=1`（见[环境变量参考](reference/commands.md#environment-variables)），即可打印不含载荷的进度提示，查看当前是在等待 Wi-Fi 发现、ADB 还是手机生物识别。同时检查手机是否已解锁；若使用 Wi-Fi，确认 Lumekey 处于前台且已开启 **Wi-Fi 自动监听**。

## 硬件或手机验证不可用

运行 `age-plugin-phone status`，并重新核对[平台条件](support.md)以及 Lumekey 的身份状态（**设置 → 我的身份**）。系统版本符合要求，不代表 TPM、StrongBox 或 Secure Enclave 可用。切勿用软件密钥替代硬件密钥。解锁目标手机并完成原生验证——取消后必须重新发起请求，不会为下一次操作授予权限。

## USB 连接失败

在本地运行 `adb devices -l`。在手机上解决 `unauthorized`；连接多台设备时请显式指定目标（`--adb-serial` / `AGE_PLUGIN_PHONE_ADB_SERIAL`）。**先**启动电脑配对 `setup`，**再**点击**开发者 USB 配对 → 连接电脑**（先点手机按钮可能会提示**USB 连接失败**）。iOS 不能使用开发者 USB。问题报告中不要包含设备序列号。

解密时，若你主动取消验证且 USB 仍连着，直接在电脑上重新发起即可。若手机显示**连接中断**，先检查线缆和 ADB 授权。重新插线后仍需在电脑上发起新请求并在手机上重新验证。

若开发者 USB 提示反向端口冲突或无法确认清理结果，请在本机运行 `adb -s SERIAL reverse --list`（将 `SERIAL` 替换为目标设备序列号）。若能确认 `tcp:47139` 是本插件残留的规则，请仅移除这一条：`adb -s SERIAL reverse --remove tcp:47139`（不要清空所有反向转发规则）；若无法确定其归属，请停止操作。冲突解决后重新发起解密。

## Wi-Fi

**首页**标题显示 Lumekey 现在能否接收请求，**上次请求**记录前一次的结果——首页同时显示**等待验证请求**和**请求已取消**是正常的。

| 看到的提示 | 下一步 |
| --- | --- |
| **请求已过期** | 检查两端时钟，重新发起请求并及时验证。验证或发送倒计时归零时，仍需等待实际处理结果。 |
| **请求已取消**、**连接中断**或**验证已超时** | 等首页显示**等待验证请求**，再回到 `age`（或 Shine 等应用）重新发起解密。手机应再次要求验证。 |
| **应用离开前台，请求已中止** | 保持 Lumekey 在前台显示，等首页恢复为**等待验证请求**后，再从电脑重新发起解密。 |
| **自动监听已关闭**或**监听暂不可用** | 在**首页**开启 **Wi-Fi 自动监听**，检查 Wi-Fi 连接和已配对设备，等待显示**等待验证请求**。 |
| **响应发送超时** | 手机在发送响应时超时。先看电脑端结果，若解密失败，等监听就绪后重新发起并再次验证。 |
| **等待 Wi-Fi 连接**或**正在恢复监听** | 保持 Lumekey 在前台，重新连上局域网并等待监听就绪。手机不会自动重发旧请求。 |
| **已发送响应** | 使用输出前先在电脑上确认解密成功——手机无法判断电脑是否已解开文件。 |
| `no complete phone response received over Wi-Fi` | 查看手机的**上次请求**。仅凭连接关闭，电脑无法判断你是否取消过验证。 |
| `phone response rejected` | 核对两端系统时间和所选配对，再发起新请求。 |

如果发现手机或建立连接失败，请按以下顺序检查：

1. 新配对时，**先**在手机点 **Wi-Fi 配对 → 开始等待**，再运行 `setup`。解密时，在已配对手机上开启 **Wi-Fi 自动监听**，并让 Lumekey 保持在前台。
2. 检查两端是否处于可互通的私有 IPv4 网络。即使连在同一个 Wi-Fi，访客隔离、VLAN、VPN 路由和防火墙策略也可能阻止发现。
3. 清除过期的 Wi-Fi 地址或 ADB 环境变量覆盖，运行一次仅发现检测：

```sh
age-plugin-phone wifi-doctor
age-plugin-phone wifi-doctor --identity-stub "<identity-stub-path>"
```

手机等待新配对时用第一条，已有配对时用第二条。命令不会创建配对或解密请求。退出码 `0` 表示恰好收到一个匹配来源的响应，非零表示失败。收到多个响应属于错误，不能随意挑选手机。

入站发现响应来自**远端** UDP 47141 端口，发往电脑系统临时分配的本地端口。发现成功后若 TCP 连接失败，检查 Lumekey 是否仍在前台，以及出站 TCP 47140 是否放行。手动端口探测会消耗等待中的一次性连接，请始终使用 `wifi-doctor` 检查发现。

<details>
<summary>Windows 防火墙配置脚本（<code>windows-wifi-firewall.ps1</code>）</summary>

PowerShell 安装脚本（`install.ps1`）只复制 EXE。如果你是通过 `install.ps1` 安装的，请先按[便携 ZIP](installation/windows.md#portable-zip) 步骤下载并校验 ZIP（或使用匹配版本的源码）以获取 `windows-wifi-firewall.ps1`，使用前先检查脚本内容。请选中实际使用的可执行文件路径。

- **Windows 11 的「专用网络」与「公用网络」**：Windows 11 默认将新连接的 Wi-Fi 设为**公用网络（Public）**，而本脚本会刻意拒绝 `Public` 和 `Domain` 配置。如果 `Get-NetConnectionProfile` 在你**可信的家庭/局域网 Wi-Fi** 上显示 `NetworkCategory : Public`，请先在 Windows 设置中将其切换为**专用网络**（*设置 → 网络和 Internet → WLAN → 网络属性*）。切勿将不可信的公共 Wi-Fi 设为专用网络。
- **PowerShell 脚本执行策略**：若系统阻止运行本地 `.ps1` 脚本，请先核对脚本内容；在受管理的公司设备上，请保留组织安全策略并联系管理员核对所需的防火墙规则。

在 PowerShell 中选定实际安装的可执行文件与物理网络适配器名称（`InterfaceAlias`，例如 `Wi-Fi` 或 `以太网`）：

```powershell
Get-Command age-plugin-phone.exe -All | Select-Object Source
Get-NetConnectionProfile
$pluginExe = (Get-Command age-plugin-phone.exe -CommandType Application).Source
$lan = '<exact physical InterfaceAlias>'
$helper = '<absolute-path-to-windows-wifi-firewall.ps1>'
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Enable -Program $pluginExe -InterfaceAlias $lan -WhatIf
```

检查和预览（`-WhatIf`）不需要提权。确认输出范围正确后，打开**管理员 PowerShell**，重新设置相同的三个变量，再执行不带 `-WhatIf` 的 `Enable`。规则仅放行指定程序、网卡接口、Private 网络配置文件和本地子网的入站 UDP 发现响应。切勿关闭防火墙或绕过组织策略。

```powershell
& $helper -Action Enable -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
```

撤销此放行时，先预览，再移除同一条确切规则：

```powershell
& $helper -Action Remove -Program $pluginExe -InterfaceAlias $lan -WhatIf
& $helper -Action Remove -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
```

移除后应报告 `Present=False`。规则已保存不代表实际生效的防火墙或网络策略允许流量；若出站 UDP 47141 / TCP 47140 受限，请联系网络管理员。仅凭发现超时不能确认防火墙故障。移动 EXE 或切换网卡后，请先用旧路径及旧接口移除原规则，再添加新规则。

</details>

## 二维码

- **小屏幕不好对准电脑摄像头**：开启[电脑取景框](guides/transports.md#qr-viewfinder)（`AGE_PLUGIN_PHONE_QR_PREVIEW=1`），让整个响应码连同白边都留在画面内。
- **手机提示「请放大窗口以显示二维码」**：退出分屏或小窗模式，或放大/展开 Lumekey 窗口，确保二维码能完整显示。
- **手机扫不出电脑上的请求码**：拉宽终端窗口或略微缩小字号，避免请求二维码自动折行。
- **电脑摄像头识别不到手机响应码**：确认实际调用程序（终端或图形应用）拥有摄像头权限，且没有其他应用独占摄像头。即使取景框窗口未能打开，后台仍可继续扫码。
- **手机提示相机权限未开启**：在 Android 系统设置中允许 Lumekey 访问相机，然后重新扫码。
- **电脑提示 `QR response scan timed out`、响应无效或已取消**：从电脑重新发起解密，扫描新请求，核对完整**请求指纹**后再次验证。不要向新请求展示上一次的响应码。

## 配对中断或私有状态不可用

不要覆盖已有存根。使用[恢复中断的配对](guides/recovery.md#interrupted-setup)处理记录中的操作，并确认配对与 `age` 使用同一个配置根目录（`AGE_PLUGIN_PHONE_CONFIG_DIR`）。即使调用传入多个 `-i` 身份，私有状态缺失或损坏仍是致命错误。切勿恢复旧快照来绕过；原配对不可用时请使用独立恢复密钥。

## Tag 解密失败

先检查加密时使用的客户端。对于 P-256 tag 地址（`age1tag1…`），`age` 1.4.0 和 `rage` 0.13.0 写入 `p256tagv2`。在调用 `age` 的终端中运行 `age-plugin-phone --version`，并在**设置 → 关于 Lumekey**中检查手机版本。若一端过旧，请[原地升级](guides/recovery.md#upgrade-in-place)，或使用加密时加入的独立恢复密钥。

对于旧的 `p256tag` 文件，请确认使用的是原公开身份存根、已配对电脑和原手机身份。导出其他收件人不会改变已有文件，参见[收件人选择](guides/recipients.md)。

## 报告未解决的问题

提供产品和 `age` 版本、系统及硬件能力类别、所选连接方式、失败步骤和脱敏后的错误类别。排除私钥、文件密钥、明文、QR 内容、原始载荷、设备序列号和私有状态路径。使用合成数据复现，并通过仓库的 [issue 列表](https://github.com/biulight/age-plugin-phone/issues)报告；安全问题遵循 [SECURITY.md](https://github.com/biulight/age-plugin-phone/blob/main/SECURITY.md)。
