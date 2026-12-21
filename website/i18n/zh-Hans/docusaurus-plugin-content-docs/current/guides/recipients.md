---
title: "选择 phone 或 tag 收件人"
sidebar_position: 2
---

# 选择 phone 或 tag 收件人

为新加密选择公开地址格式。两种格式解密时使用同一个公开身份存根，都需要完整的已配对电脑状态、手机及新的身份验证。

## 什么时候选 `phone`，什么时候选 `tag`

- **选 `phone`（`age1phone1…`，默认）**：加密端电脑也安装了 `age-plugin-phone`，且希望收件人更私密（外人无法从密文判断它是否加密给你的地址）。
- **选 `tag`（`age1tag1…`，显式选择）**：需要他人、服务器或 CI 环境用原生 `age` 1.3+ 或 `rage` 0.12+ 给你加密文件，而**无需**在加密端安装 `age-plugin-phone`。

| 选择 | 地址前缀 | 加密端要求 | 隐私与兼容性 |
| --- | --- | --- | --- |
| `phone`（默认） | `age1phone1…` | 兼容的 age 客户端及 `age-plugin-phone` | 收件人更私密（外人无法从密文判断它是否加密给你的地址）；无歧义的旧 v1 格式文件仍可读取 |
| `tag`（显式选择） | `age1tag1…` | 支持原生 tag 加密的客户端；加密端无需手机插件 | 知道该 tag 地址的人可以检测密文头部是否可能指向它 |

:::note 请使用电脑端输出的地址
Lumekey 的**设置 → 公开地址 → 手机地址 · v1** 显示的是仅含手机密钥的旧地址。它与配对后的 v2 地址都以 `age1phone1…` 开头。请始终在已配对的电脑上使用 `age-plugin-phone setup` 或 `age-plugin-phone recipients` 获取 v2 或 tag 地址。
:::

你不需要手动选择 `p256tag` 或 `p256tagv2`：对同一个 P-256 tag 地址（`age1tag1…`），加密端客户端会自动决定写入格式，RC 1 两种都能读取。暂不支持混合后量子地址（`age1tagpq1…`）。

- **`p256tag`** — 由 `age` 1.3.1、`age` 1.3.2 和 `rage` 0.12.1 写入。观察者可以枚举这种格式较短的收件人哈希前缀，关联不同文件。
- **`p256tagv2`** — 由 `age` 1.4.0 和 `rage` 0.13.0 写入。若某一端版本过旧，请先[原地升级](recovery.md#upgrade-in-place)。保留原身份和配对即可继续使用原 tag 地址，无需重新加密。

## 从已有配对导出

将下文的 `<identity-stub-path>` 替换为[第一次加密与解密](../quick-start.md)中保存的公开身份存根路径并保留引号（Windows 请在 PowerShell 中运行）：

```sh
age-plugin-phone recipients -i "<identity-stub-path>" --recipient-type tag
age-plugin-phone recipients -i "<identity-stub-path>" --recipient-type phone
```

每条命令输出一个公开收件人地址。导出时无需连接手机或读取私有状态。已有配对可以直接导出两种地址。

仅在**新建**配对并希望直接显示 tag 地址时，才使用以下命令（如需脚本解析可加 `--json`）：

```sh
age-plugin-phone setup --label "My PC" --recipient-type tag
```

此示例使用默认 `auto` 连接策略，请遵循[对应平台的操作顺序](transports.md)。仍需比较完整指纹。如果已确认配对的公开文件已经使用 `tag` 创建，恢复 `setup` 时也应重复 `--recipient-type tag`；冲突的类型会被拒绝。

## 加密并验证

准备一份可丢弃的 `synthetic.txt` 测试文件。将 `<tag-recipient>` 换成上面导出的 tag 地址，将 `<recovery-recipient>` 换成已独立验证的恢复收件人地址：

```sh
age -e -r "<tag-recipient>" -r "<recovery-recipient>" -o synthetic.age synthetic.txt
age -d -i "<identity-stub-path>" -o recovered.txt synthetic.age
```

按照[第一次加密与解密](../quick-start.md)验证手机和恢复两条路径。tag 操作失败不会切换到 phone 模式或其他配对。导出新地址不会转换现有密文；迁移需要先解密再重新加密。更新收件人列表不会撤销对旧副本的访问；必要时轮换实际的上游凭据。
