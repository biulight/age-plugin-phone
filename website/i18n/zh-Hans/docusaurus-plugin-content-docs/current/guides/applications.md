---
title: "日常使用与应用接入"
sidebar_position: 3
---

# 日常使用与应用接入

完成[第一次加密与解密](../quick-start.md)后，为兼容应用配置加密用的公开收件人和解密用的身份存根路径。调用程序的 `PATH` 必须能找到 `age` 和 `age-plugin-phone`。

:::tip 忘了存根路径或收件人地址？
默认情况下，`setup` 会将公开身份存根（`identity-<hex>.txt`）保存在 Windows 的 `%LOCALAPPDATA%\age-plugin-phone` 或 macOS 的 `~/Library/Application Support/age-plugin-phone` 目录中。随时可以不连接手机直接运行 `age-plugin-phone recipients -i "<identity-stub-path>"` 重新打印收件人地址。
:::

## 直接使用 age

```sh
age -e -r "<phone-recipient>" -r "<recovery-recipient>" -o example.age example.txt
age -d -i "<identity-stub-path>" -o recovered.txt example.age
```

存根应传给 `-i`，不是收件人列表选项 `-R`。加密不需要手机授权。解密需要交互：保持手机可连接，并批准每次原生身份验证，不提供无人值守或缓存授权模式。请始终使用新的输出文件名，检查命令退出状态后再使用解密数据。

一部手机可以配对多台电脑（每台电脑保存各自的配对和存根），也可以在 `age` 中重复 `-i` 传入多个身份文件。Beta 2 及以上版本允许 `age` 跳过有效但不属于当前身份的 v2 phone 密文段，继续尝试后续身份。私有状态缺失或损坏仍是致命错误；一旦选中配对，取消或失败不会回退到其他配对。

## 接入 Shine 或其他兼容应用

Shine（基于 age 的密钥管理工具）使用标准 `age` CLI，不需要 `rage`。按照 [Shine 环境指南](https://biulight.github.io/shine/zh-Hans/guides/environment)和[配置参考](https://biulight.github.io/shine/zh-Hans/reference/configuration)配置公开收件人及本地身份存根路径。使用其手机引导配置流程前，先核对已安装的 Shine 版本，并在加密配置中保留独立恢复收件人。

通过 Wi-Fi 使用 Shine 时，先打开 Lumekey，开启 **Wi-Fi 自动监听**，等首页显示**等待验证请求**后再在 Shine 中发起解密。取消、断线或超时后，等监听恢复再回到 Shine 重试。即使手机显示**已发送响应**，也要在 Shine 中确认解密结果。参见 [Wi-Fi 排查步骤](../troubleshooting.md#wi-fi)。

关闭进度提示时，无论使用 Wi-Fi 还是开发者 USB，Shine 2.14.2 都可能在文件组和 Hybrid 解密失败时省略重试说明。请查看手机的**上次请求**。若响应发送超时或连接中断，先检查电脑端结果和连接，再重新发起请求。若手机没有出现新请求，先检查插件路径和传输方式。仅凭连接关闭无法判断用户是否取消。日常使用可保持进度提示关闭。

Windows 上修改 PATH 后请重启 Shine。用可丢弃的数据发起一次解密，在手机等待验证时查看运行中的 `age-plugin-phone.exe` 的实际路径。若使用 Windows 发布包，请将该文件的 SHA-256 与 EXE 对应记录比对。再用 age 直接解密，重复检查。仅查询终端中的命令路径无法确认 Shine 实际调用了哪一份插件。

其他兼容 `age` 的应用同样需要公开收件人、身份存根路径，以及可交互的插件调用路径。如果使用 [tag 模式](recipients.md)，请核对应用实际调用的 `age` 或 `rage` 客户端版本。

对于图形应用，需要单独检查它继承的 `PATH`、摄像头与网络权限以及连接环境变量，不能直接套用终端验证结果。USB 和 Wi-Fi 的插件提示默认静默；设置 `AGE_PLUGIN_PHONE_MESSAGES=1` 可启用不含载荷的进度提示（QR 仍会显示，因为手机必须扫描请求）。详情见[环境变量参考](../reference/commands.md)。

## 验证调用程序

使用可丢弃的文件，确认出现新的手机验证、解密结果逐字节一致，并且取消会失败。另行在手机不可用时测试独立恢复。直接 CLI 测试通过不代表所有图形应用的环境变量和权限都已配置好。
