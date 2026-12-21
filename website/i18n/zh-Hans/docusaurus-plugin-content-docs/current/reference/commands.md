---
title: "命令与环境变量"
sidebar_position: 1
---

# 命令与环境变量

本参考适用于 **0.1.0-rc.1**。日常使用优先选择自动管理本地文件路径的 `setup`。运行 `age-plugin-phone --help` 或 `age-plugin-phone <command> --help` 查看完整用法；不带子命令执行等同于 `status`。

## 常用命令

| 命令 | 选项与默认值 | 结果或限制 |
| --- | --- | --- |
| `status` | 无选项 | 只读报告实现状态与平台硬件能力 |
| `setup` | `--label LABEL`；`--recipient-type phone\|tag`（默认 `phone`）；`--transport auto\|adb\|ble\|wifi\|qr`（默认 `auto`）；可选 `--adb-serial SERIAL`、`--json` | 自动管理本地硬件路径创建配对；新配对必须提供 `--label` |
| `setup --resume` | 可选 `--recipient-type`、`--json` | 仅继续完成已在本地确认过指纹的配对；不能与 `--label`、`--cleanup`、`--transport` 或 `--adb-serial` 组合 |
| `setup --cleanup` | 无 JSON 输出 | 确认后删除确切的未完成操作；不能与 `--resume`、`--label`、`--transport` 或 `--adb-serial` 组合 |
| `recipients` | 必填 `-i` / `--identity PATH`；`--recipient-type phone\|tag`（默认 `phone`） | 输出一个公开地址，不联系手机或访问私有状态 |
| `wifi-doctor` | 可选 `--identity-stub PATH` | 执行一次局域网发现检测（超时自动结束）；省略路径检测新配对模式，提供路径检测已有配对 |
| `remove-desktop-state` | 必填 `--identity-stub PATH` | 确认完整指纹后，破坏性清理确切配对 |
| `remove-orphaned-desktop-state` | 必填 `--locator PATH` | 破坏性清理孤立状态；要求位于配置根目录直接子级中的确切定位文件 |

`status` 的 `tagged_recipient` 一行列出桌面插件支持的 `p256tag` 和 `p256tagv2`。手机版本请在 Lumekey 的**设置 → 关于 Lumekey**中查看。用可丢弃的文件试一次，确认两端能配合工作。

清理前阅读[恢复指南](../guides/recovery.md)。`ble` 是不可用的保留选项。

## Setup JSON

新配对和恢复支持 `--json`。成功时 stdout 恰好包含一个对象：

```json
{"schema_version":1,"identity_path":"<public-stub-path>","recipient":"<public-recipient>"}
```

提示、QR 展示、指纹确认和警告仍使用 stderr。失败时不输出成功对象。清理没有 JSON 模式。JSON 不会绕过交互或手机原生身份验证。

## 高级诊断

以下命令不是常规文件加密解密接口；文件操作请使用 `age`。

| 命令 | 必填选项 | 可选选项 |
| --- | --- | --- |
| `pair` | `--label`、`--desktop-state`、`--identity-output`、`--replay-state` | `--recipient-type`（默认 `phone`）、`--transport`（默认 `auto`）、`--adb-serial` |
| `unwrap` | `--identity-stub`、`--desktop-state`、`--replay-state`、`--stanza-arg`、`--stanza-body` | `--caller-hint`、`--transport`（默认 `auto`）、`--adb-serial`、`--wifi-address` |
| `qr-capture-probe` | 无 | `--label`（默认 `Desktop QR capture probe`）、`--cycles`（默认 `12`）、`--html-output PATH` |

`pair` 只创建新路径。在 Windows 和 macOS 上，私有电脑状态与重放状态必须是受保护配置根目录的直接子级；不能复用已有或不确定的状态。

Windows 要求电脑状态、重放状态、自动生成的重放锁文件（`<replay-state>.lock`）和公开存根的路径互不相同，且均未被占用。遇到冲突请改用新路径，保留已有文件。

在 macOS 上显式运行 `pair` 时，为 `--desktop-state`、`--replay-state` 和 `--identity-output` 指定三个不同的绝对路径，即使目录不同，文件名也必须各不相同。文件名只能包含小写 ASCII 字母、数字、点、下划线和连字符，并避开保留扩展名（`.cbor`、`.lock`、`.pending`）和保留前缀（`.replace-`、`.state-`）。公开存根可以放在配置根目录之外。

`unwrap` 处理单个密文段，而不是整个加密文件；不要在报告中收集原始密文段或请求值。`qr-capture-probe` 仅验证扫描，不完成配对或解密；不要公开其 QR 输出。隐藏的 age 协议与清理辅助命令不是用户接口。

## 环境变量 {#environment-variables}

在启动 `age` 的进程中设置这些变量。`setup` 和显式诊断命令使用各自的连接选项。

| 变量 | 默认值 | 含义 |
| --- | --- | --- |
| `AGE_PLUGIN_PHONE_TRANSPORT` | 配对保存的选择 | 覆盖标准 age 调用的连接方式；接受 `auto`、`adb`、`wifi`、`qr` 和保留的 `ble` |
| `AGE_PLUGIN_PHONE_ADB_SERIAL` | 不显式指定设备 | 为标准 age 调用选择 Android 设备；有多台 ADB 设备时需要设置 |
| `AGE_PLUGIN_PHONE_WIFI_ADDRESS` | 符合条件时自动发现 | 诊断用私有 IPv4 端点，包含端口；通常无需指定地址 |
| `AGE_PLUGIN_PHONE_QR_PREVIEW` | 关闭 | 设为 `1`、`true`、`yes` 或 `on`（不区分大小写并忽略首尾空白）可开启 Windows 和 macOS 的[扫码取景框](../guides/transports.md#qr-viewfinder)，同时适用于 `age` 解密和二维码配对。连接方式需另选 `qr` |
| `AGE_PLUGIN_PHONE_MESSAGES` | 关闭 | 设为 `1`、`true`、`yes` 或 `on`（不区分大小写并忽略首尾空白）启用不含载荷的电脑端进度提示；关闭时仍显示 QR |
| `AGE_PLUGIN_PHONE_CONFIG_DIR` | `%LOCALAPPDATA%\age-plugin-phone`（Windows）或 `~/Library/Application Support/age-plugin-phone`（macOS） | 绝对路径形式的替代配置根目录；配对和后续 `age` 调用必须使用相同值 |

`setup` 会将公开身份存根（`identity-<hex>.txt`）和私有配对状态保存在上述配置根目录中。

ADB 与 Wi-Fi 提示不能组合。显式连接提示可能跳过自动发现，且必须符合所选连接方式。清除覆盖时请直接删除环境变量，不要设为空值或错误格式。不要为更换配置根目录而移动或恢复插件状态；请参阅[恢复指南](../guides/recovery.md)。

连接多台 Android 设备时，在 PowerShell 中执行 `$env:AGE_PLUGIN_PHONE_ADB_SERIAL = "SERIAL"`，完成后用 `Remove-Item Env:AGE_PLUGIN_PHONE_ADB_SERIAL` 清除设置。macOS 可为单次命令赋值，例如 `AGE_PLUGIN_PHONE_ADB_SERIAL=SERIAL age -d -i "<identity-stub-path>" -o recovered.txt example.age`。将 `<identity-stub-path>` 替换为 `setup` 输出的公开身份存根路径，将 `SERIAL` 替换为目标设备的序列号。不要公开序列号。

### 安装脚本环境变量

[Windows](../installation/windows.md#powershell-installer) 和 [macOS（Apple Silicon）](../installation/macos.md#install-plugin) 安装脚本在运行前均读取以下可选变量：

| 变量 | 默认值 | 含义 |
| --- | --- | --- |
| `AGE_PLUGIN_PHONE_INSTALL_DIR` | `%LOCALAPPDATA%\Programs\age-plugin-phone`（Windows）或 `~/.local/bin`（macOS） | 专用本地绝对安装目录，不能包含符号链接或目录联接，且必须避开配置根目录和 Cargo 目录 |
| `AGE_PLUGIN_PHONE_VERSION` | 安装脚本对应的发布版本 | 指定要安装的版本（可带 `v` 前缀）。`0.1.0` 系列中，Windows 支持 Beta 7+，macOS 支持 Beta 8+，两者均支持 RC 与 `0.1.0`；指定 `latest` 需要已发布的稳定版 |
