---
title: "通过手机授权 age 解密"
sidebar_position: 1
slug: /
---

# 通过手机授权 age 解密

配对后，即使手机不在身边，你也可以在电脑上用 age 加密文件。当你在配对的电脑上用插件解密时，需要在手机上确认这次请求。文件在电脑上解密，长期解密密钥留在手机上。下次用插件解密时，手机会再次请你确认。

:::warning Beta 4 仅供测试
请只用 **0.1.0-beta.4** 加密丢失也无妨的测试文件，不要用它保护真实秘密。加密时，同时填入手机的收件人地址和独立恢复密钥的收件人地址。然后试一次只用恢复密钥打开文件。
:::

## 核心概念

- **收件人地址（`age1phone1…` 或 `age1tag1…`）**：加密时传给 `age -e -r` 的公开地址，加密过程不需要连接手机。请始终使用电脑端 `age-plugin-phone setup`（或 `age-plugin-phone recipients`）输出的地址。
- **公开身份存根（`identity-….txt`）**：配对时保存在电脑上的一个小型非机密文本文件。解密时将其传给 `age -d -i`，用于告诉 age 向已配对的手机请求解密授权。它不含私钥，也**不是**配对关系或手机密钥的备份。
- **独立恢复密钥**：保存在本插件之外的标准离线 age 密钥。每次加密时都同时加入它的公开收件人地址，这样即使手机或电脑丢失、损坏，依然可以解密文件。

## 第一次试用

教程使用 USB 连接 Windows 11 或更新版本的 x64 电脑和 Android 手机，两台设备都需要满足硬件要求。macOS 提供实验性源码安装。iPhone 没有公开安装包。

1. [检查我的电脑和手机是否支持](support.md)。
2. 按照 [Windows 安装指南](installation/windows.md)或 [macOS 安装指南](installation/macos.md)准备电脑和手机。
3. 完成[第一次加密与解密](quick-start.md)，用同一份测试文件分别验证手机授权解密和仅用恢复密钥解密。

## 第一次加密和解密成功后

- 了解[手机与电脑的其他连接方式](guides/transports.md)。
- 比较 [phone 和 tag 两种收件人](guides/recipients.md)。
- 在 [Shine（基于 age 的密钥管理工具）或其他兼容 age 的应用中使用插件](guides/applications.md)。
- 更换设备前，先了解[如何恢复文件](guides/recovery.md)。
- 更换版本前，先检查[兼容性与已知限制](reference/releases.md)。
