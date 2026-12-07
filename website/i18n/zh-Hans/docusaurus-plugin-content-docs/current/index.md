---
title: "通过手机授权 age 解密"
sidebar_position: 1
slug: /
---

# 通过手机授权 age 解密

配对后，即使手机不在身边，你也可以在电脑上用 age 加密文件。当你在配对的电脑上用插件解密时，需要在手机上确认这次请求。文件在电脑上解密，长期解密密钥留在手机上。下次用插件解密时，手机会再次请你确认。

:::warning Beta 2 仅供测试
请只用 **0.1.0-beta.2** 加密丢失也无妨的测试文件，不要用它保护真实秘密。加密时，同时填入手机的收件人地址和独立恢复密钥的收件人地址。然后试一次只用恢复密钥打开文件。
:::

## 第一次试用

教程使用 USB 连接 Windows 11 或更新版本的 x64 电脑和 Android 手机，两台设备都需要满足硬件要求。macOS 提供实验性源码安装。iPhone 没有公开安装包。

1. [检查我的电脑和手机是否支持](support.md)。
2. 按照 [Windows 安装指南](installation/windows.md)或 [macOS 安装指南](installation/macos.md)准备电脑和手机。
3. [第一次加密与解密](quick-start.md)会带你打开同一份测试文件两次，一次在手机上确认，一次只用恢复密钥。

## 第一次加密和解密成功后

- 了解[手机与电脑的其他连接方式](guides/transports.md)。
- 比较 [phone 和 tag 两种收件人](guides/recipients.md)。
- 在 [Shine 或其他兼容 age 的应用中使用插件](guides/applications.md)。
- 更换设备前，先了解[如何恢复文件](guides/recovery.md)。仅备份电脑上的公开身份存根文件，无法恢复配对关系或手机密钥。
- 更换版本前，先检查[兼容性与已知限制](reference/releases.md)。
