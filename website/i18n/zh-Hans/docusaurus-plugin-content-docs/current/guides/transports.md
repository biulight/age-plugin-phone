---
title: "选择连接方式"
sidebar_position: 1
---

# 选择连接方式

在 Lumekey 中打开**设备 → 添加电脑**。新配对时，先核对全部 64 位配对指纹，再分别在两端确认。每次解密都需要重新完成手机原生验证。

| 方式 | 哪一端先开始 | 解密前准备 |
| --- | --- | --- |
| **前台 Wi-Fi（`wifi`）** | **先在手机上**点 **Wi-Fi 配对 → 开始等待**，再在电脑运行 `setup`。 | 保持 Lumekey 在前台，开启 **Wi-Fi 自动监听**。 |
| **开发者 USB（`adb`，仅 Android）** | **先在电脑上**运行 `setup`，再在手机点**开发者 USB 配对 → 连接电脑**。 | 连接并授权 ADB，电脑会唤起手机验证。 |
| **二维码（`qr`，实验性）** | **先在电脑上**运行 `setup --transport qr`，手机点**二维码配对 → 扫描配对码**，再用电脑摄像头扫描手机屏幕上的响应二维码。 | 点**首页**右上角的扫码图标扫描电脑上的请求，再用电脑摄像头扫描手机响应码。 |

:::tip 记住两种方式相反的启动顺序
- **Wi-Fi**：**先手机**（**Wi-Fi 配对 → 开始等待**） → **后电脑**（`setup --transport wifi`）。
- **开发者 USB**：**先电脑**（`setup --transport adb`） → **后手机**（**开发者 USB 配对 → 连接电脑**）。
:::

等待 Wi-Fi 或 USB 连接时，可点**取消配对**。若已弹出系统确认框，请在确认框中取消。

## 开发者 USB

```sh
adb devices -l
age-plugin-phone setup --label "My PC" --transport adb
```

手机配对按钮只立即尝试连接一次。如果电脑端 `setup` 尚未就绪就点击**连接电脑**，可能会提示**USB 连接失败**。连接多台 Android 设备时，为 `setup` 添加 `--adb-serial SERIAL`，并为后续 `age` 调用设置 `AGE_PLUGIN_PHONE_ADB_SERIAL`。不要同时指定 ADB 设备和 Wi-Fi 地址覆盖。

ADB 的权限范围大于本应用所需，仅在信任的电脑上授权使用。连接线和 ADB 授权都不代表批准解密。

## 前台 Wi-Fi

让两端连接到可互通的本地 IPv4 网络。先在手机上点击 **Wi-Fi 配对 → 开始等待**，再在电脑上运行：

```sh
age-plugin-phone setup --label "My PC" --transport wifi
```

解密前在**首页**开启 **Wi-Fi 自动监听**，等到显示**等待验证请求**。自动监听默认关闭，会记住你的选择，仅用于已有配对。因为 Lumekey 不依赖云端推送服务器，所以自动监听仅在应用位于前台时生效，无法在后台唤醒。

关闭自动监听会中断当前请求。回到前台或重新连网后，等首页显示**等待验证请求**，再从电脑重新发起解密。恢复监听不会自动重发上一次请求。

通过 `--transport wifi` 创建的配对会记住仅使用 Wi-Fi 的设置。通常无需指定 IP 地址即可发现手机。发现失败时使用 [Wi-Fi 排查步骤](../troubleshooting.md#wi-fi)；仅凭超时不能断定是防火墙问题。

## 自动选择与手动覆盖

`setup` 默认使用 `auto`。没有显式连接提示时，它先进行有时限的 Wi-Fi 发现：恰好发现一个符合条件的监听器就用 Wi-Fi；没发现时，Windows 会回退到 ADB，macOS 会回退到二维码。响应不唯一或发现出错时立即停止。发送开始后，不会并行尝试、切换或静默重试其他路径。

标准 `age` 解密时，环境变量覆盖优先于配对保存的路径。在 PowerShell 中为已有配对临时尝试二维码：

```powershell
$env:AGE_PLUGIN_PHONE_TRANSPORT = "qr"
age -d -i "<identity-stub-path>" -o recovered.txt example.age
Remove-Item Env:AGE_PLUGIN_PHONE_TRANSPORT
```

或在 macOS 中为单次命令临时设置：

```sh
AGE_PLUGIN_PHONE_TRANSPORT=qr age -d -i '<identity-stub-path>' -o recovered.txt example.age
```

先清除冲突的 `AGE_PLUGIN_PHONE_ADB_SERIAL` 或 `AGE_PLUGIN_PHONE_WIFI_ADDRESS` 覆盖。二维码仅改变连接方式，不改变配对。摄像头权限必须在实际调用程序中可用；终端成功不代表图形应用有权限。QR/tag 的真机验证仍不完整。`ble` 是保留选项，执行会报告不可用。
