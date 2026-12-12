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

对同一个 P-256 tag 地址（`age1tag1…`），文件格式取决于加密时使用的客户端。暂不支持混合后量子地址（`age1tagpq1…`）。

- Beta 3 和 Beta 4 可以打开 **`p256tag`**。已验证会写入这种格式的客户端包括 age 1.3.1、age 1.3.2 和 rage 0.12.1。观察者还可以枚举这种格式较短的收件人哈希前缀，关联不同文件。
- age 1.4.0 和 rage 0.13.0 会写入 **`p256tagv2`**。请将[桌面插件和手机应用](recovery.md)都升级到 Beta 4。保留原 tag 地址和 P-256 密钥，无需重新加密。

若任一端仍是 Beta 3，用这两个客户端加密新文件时请选择默认的 `phone` 收件人。对于已有的 `p256tagv2` 文件，可使用加密时加入的恢复身份解密，也可以保留文件，等两端都升级后再解密。

## 从已有配对导出

将下文的 `<identity-stub-path>` 替换为[配对](../quick-start.md)时 `setup` 输出的公开身份存根路径，保留引号。

```sh
age-plugin-phone recipients -i '<identity-stub-path>' --recipient-type tag
age-plugin-phone recipients -i '<identity-stub-path>' --recipient-type phone
```

每条命令输出一个公开收件人地址。导出时无需连接手机或读取私有状态。已有配对可以直接导出两种地址。

仅在新建配对并希望直接显示 tag 地址时，才使用以下命令。

```sh
age-plugin-phone setup --label "Test laptop" --recipient-type tag --json
```

此示例使用默认 `auto` 连接策略，请遵循[对应平台的操作顺序](transports.md)。仍需比较完整指纹。如果已确认配对的公开文件已经使用 tag 创建，恢复 setup 时也应重复 `--recipient-type tag`；冲突的类型会被拒绝。

## 加密并验证

准备一份可丢弃的 `synthetic.txt` 测试文件。将 `<tag-recipient>` 换成上面导出的 tag 地址，将 `<recovery-recipient>` 换成已独立验证的恢复收件人地址。

```sh
age -e -r '<tag-recipient>' -r '<recovery-recipient>' -o synthetic.age synthetic.txt
age -d -i '<identity-stub-path>' -o recovered.txt synthetic.age
```

按照[快速入门](../quick-start.md)验证手机和恢复两条路径。tag 操作失败不会切换到 phone 模式或其他配对。导出新地址不会转换现有密文；迁移需要先解密再重新加密。更新收件人列表不会撤销对旧副本的访问；必要时轮换实际的上游凭据。
