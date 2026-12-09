---
title: "选择 phone 或 tag 收件人"
sidebar_position: 2
---

# 选择 phone 或 tag 收件人

为新加密选择公开地址格式。两种格式解密时使用同一个公开身份存根，都需要完整的已配对电脑状态、手机及新的身份验证。

| 选择 | 加密端要求 | 隐私与兼容性 |
| --- | --- | --- |
| `phone`（默认） | 兼容的 age 客户端及手机插件 | phone v2 使用已配对电脑的私有选择；无歧义文件仍可读取旧 v1 格式 |
| `tag`（显式选择） | 客户端支持原生 tag 加密，加密端无需手机插件 | 知道收件人地址的人可以测试密文段是否可能属于它 |

对同一个 tag 地址，能否解密取决于加密客户端写入的密文段格式。

- Beta 3 可以打开 **`p256tag`**。已验证会写入这种格式的客户端包括 age 1.3.1、age 1.3.2 和 rage 0.12.1。观察者还可以枚举这种格式较短的收件人哈希前缀，关联不同文件。
- age 1.4.0 和 rage 0.13.0 会写入 **`p256tagv2`**。通过手机解密需要桌面端和手机端都支持它，这项支持尚未发布。配合 Beta 3 使用这两个客户端加密新文件时，请选默认的 `phone` 地址。已有文件可用加密时加入的独立恢复身份打开，也可以保留密文，等两端都支持后再解密。

## 从已有配对导出

使用[配对](../quick-start.md)得到的公开存根：

```sh
age-plugin-phone recipients -i phone-identity.txt --recipient-type tag
age-plugin-phone recipients -i phone-identity.txt --recipient-type phone
```

每次执行输出一个公开收件人地址。导出不联系手机，也不打开私有状态。为支持 tag 格式升级桌面和手机时，可以保留已有的协议 v2 配对。

让新配对显示 tag 收件人：

```sh
age-plugin-phone setup --label "Test laptop" --recipient-type tag --json
```

此示例使用默认 `auto` 连接策略，请遵循[对应平台的操作顺序](transports.md)。仍需比较完整指纹。如果已确认配对的公开文件已经使用 tag 创建，恢复 setup 时也应重复 `--recipient-type tag`；冲突的类型会被拒绝。

## 加密并验证

将两个收件人占位符替换为已导出的公开地址。第二个必须是独立验证过的恢复收件人：

```sh
age -e -r '<tag-recipient>' -r '<recovery-recipient>' -o synthetic.age synthetic.txt
age -d -i phone-identity.txt -o recovered.txt synthetic.age
```

按照[快速入门](../quick-start.md)验证手机和恢复两条路径。tag 操作失败不会切换到 phone 模式或其他配对。导出新地址不会转换现有密文；迁移需要先解密再重新加密。更新收件人列表不会撤销对旧副本的访问；必要时轮换实际的上游凭据。
