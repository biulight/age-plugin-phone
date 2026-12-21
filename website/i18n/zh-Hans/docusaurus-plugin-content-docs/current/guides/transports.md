---
title: "选择连接方式"
sidebar_position: 1
---

# 选择连接方式

在 Lumekey 中打开**设备 → 添加电脑**。新配对时，先核对全部 64 位配对指纹，再分别在两端确认。每次使用手机身份解密都需要重新完成手机原生验证。

| 方式 | 适用场景 | 哪一端先开始 | 解密前准备 |
| --- | --- | --- | --- |
| **前台 Wi-Fi（`wifi`）** | 日常推荐，同局域网即可，无需数据线 | **先在手机上**点 **Wi-Fi 配对 → 开始等待**，再在电脑运行 `setup`。 | 保持 Lumekey 在前台，开启 **Wi-Fi 自动监听**。 |
| **开发者 USB（`adb`，仅 Android）** | 有线方案，适合已开启 ADB 调试的 Android 用户 | **先在电脑上**运行 `setup`，再在手机点**开发者 USB 配对 → 连接电脑**。 | 连接并授权 ADB，电脑会唤起手机验证。 |
| **二维码（`qr`）** | 离线或跨网络备选（受摄像头、光线和屏幕尺寸影响） | **先在电脑上**运行 `age-plugin-phone setup --label "My PC" --transport qr`，手机点**二维码配对 → 扫描配对码**，再用电脑摄像头扫描手机屏幕上的响应二维码。 | 点**首页**右上角的扫码图标扫描电脑上的请求，再用电脑摄像头扫描手机响应码。 |

:::tip 记住两种方式相反的启动顺序
- **Wi-Fi**：**先手机**（**Wi-Fi 配对 → 开始等待**） → **后电脑**（`age-plugin-phone setup --label "My PC" --transport wifi`）。
- **开发者 USB**：**先电脑**（`age-plugin-phone setup --label "My PC" --transport adb`） → **后手机**（**开发者 USB 配对 → 连接电脑**）。
:::

Wi-Fi 和开发者 USB 在原生对话框中确认配对，二维码配对使用全屏确认页。两端全部 64 位指纹一致后，才点**指纹一致，确认配对**并在电脑上确认。

等待连接时可点**取消配对**。确认页打开后请在该页取消。若锁屏或切到后台导致确认页关闭，先检查**设备**和电脑端的配对结果，再[处理未完成的配对](recovery.md#interrupted-setup)。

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

Android 在遇到持续接收错误时会自动重启局域网发现监听。

## 自动选择与手动覆盖

`setup` 默认使用 `auto`。没有显式连接提示时，它先进行有时限的 Wi-Fi 发现：恰好发现一个符合条件的监听器就用 Wi-Fi；没发现时，Windows 会回退到 ADB，macOS 会回退到二维码。响应不唯一或发现出错时立即停止。发送开始后，不会并行尝试、切换或静默重试其他路径。

`ble` 是保留选项，暂不可用。标准 `age` 解密时，环境变量优先于配对保存的连接方式。

## 用二维码配对或解密与开启取景框 {#qr-viewfinder}

**二维码配对**时，先在电脑运行 `age-plugin-phone setup --label "My PC" --transport qr`，再在 Lumekey 点**二维码配对 → 扫描配对码**。进入全屏确认页后，让电脑扫完手机轮播的响应码（若确认按钮不可用，请展开手机或放大应用窗口，让每一帧都能完整显示），逐位核对全部 64 位指纹后再分别确认。

已有配对也可临时改用二维码解密，无需重新配对。先清除冲突的 `AGE_PLUGIN_PHONE_ADB_SERIAL` 和 `AGE_PLUGIN_PHONE_WIFI_ADDRESS` 设置，并确认实际调用程序有摄像头权限。二维码仍处于实验阶段。

电脑取景框默认关闭；开启后会在电脑屏幕上弹出摄像头实时预览小窗，方便把手机屏幕（尤其是小屏或折叠外屏）上的二维码对准摄像头。设置 `AGE_PLUGIN_PHONE_QR_PREVIEW=1` 同时适用于 `age` 解密和二维码配对。下面的示例同时选择二维码连接并开启取景框；只需扫码时，省略 `AGE_PLUGIN_PHONE_QR_PREVIEW` 设置即可。把 `<identity-stub-path>` 换成原公开存根路径，输出文件请用新文件名。

在新的 PowerShell 窗口中运行，测试结束后关闭该窗口。

```powershell
$env:AGE_PLUGIN_PHONE_TRANSPORT = "qr"
$env:AGE_PLUGIN_PHONE_QR_PREVIEW = "1"
age -d -i "<identity-stub-path>" -o recovered.txt example.age
```

在 macOS 上，以下设置仅用于这一次解密。

```sh
AGE_PLUGIN_PHONE_TRANSPORT=qr AGE_PLUGIN_PHONE_QR_PREVIEW=1 age -d -i '<identity-stub-path>' -o recovered.txt example.age
```

1. 在 Lumekey **首页**点扫码图标，扫描电脑上的请求码。逐位核对两端完整的**请求指纹**，完全一致才完成本次原生验证。
2. 将手机响应码连同白边完整对准电脑摄像头。取景框可拖动，鼠标移入时显示按钮：点眼睛按钮可隐藏或恢复预览画面，隐藏后仍会继续扫码。即使取景框窗口未能打开，后台仍可继续扫码。
3. 取景框中的帧数仅代表二维码收集进度，不代表文件已经解开。请先在电脑终端确认解密成功，再在 Android 上点**电脑已收到响应**返回首页。

要取消扫描，请点取景框的 **×**，或在取景框获得焦点时按 **Esc**。倒计时结束后，手机会自动关闭响应码。取消或过期后，请在电脑上重新发起解密，扫描新请求，核对新指纹后重新验证。
