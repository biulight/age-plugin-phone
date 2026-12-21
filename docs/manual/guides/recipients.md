---
title: "Choose phone or tag recipients"
sidebar_position: 2
---

# Choose phone or tag recipients

Choose the public address format for new encryption. Both formats use the same public identity stub for decryption and require intact paired desktop state, the phone, and fresh verification.

## When to choose `phone` vs `tag`

- **Use `phone` (`age1phone1…`, default)** when you encrypt on machines that have `age-plugin-phone` installed and want stronger recipient privacy (observers cannot tell from a ciphertext whether it targets your address).
- **Use `tag` (`age1tag1…`, explicit)** when another person, server, or CI environment needs to encrypt files for you using standard `age` 1.3+ or `rage` 0.12+ **without** installing `age-plugin-phone`.

| Choice | Address prefix | Encrypting machine | Privacy and compatibility |
| --- | --- | --- | --- |
| `phone` (default) | `age1phone1…` | Compatible age client and `age-plugin-phone` | Stronger recipient privacy (observers cannot tell from a ciphertext whether it targets your address); unambiguous legacy v1 files remain readable |
| `tag` (explicit) | `age1tag1…` | Any client with native tag encryption; no phone plugin needed | Anyone who knows the tag address can test whether a ciphertext stanza may target it |

:::note Use the address from your computer
In Lumekey, **Settings → Public address → Phone address · v1** shows a legacy phone-only address. Both v1 and paired v2 addresses start with `age1phone1…`. Always use `age-plugin-phone setup` or `age-plugin-phone recipients` on the paired computer to get your v2 or tag address.
:::

You do not choose between `p256tag` and `p256tagv2` manually: for the same P-256 tag address (`age1tag1…`), the encrypting client selects the format automatically, and RC 1 reads both. Hybrid post-quantum addresses (`age1tagpq1…`) are unsupported.

- **`p256tag`** — Written by `age` 1.3.1, `age` 1.3.2, and `rage` 0.12.1. Its short recipient-hash prefix allows an observer to correlate files by enumeration.
- **`p256tagv2`** — Written by `age` 1.4.0 and `rage` 0.13.0. If either device is out of date, [upgrade in place](recovery.md#upgrade-in-place). Keep the original identity and pairing to continue using the same tag address without re-encrypting files.

## Export from an existing pairing

Replace `<identity-stub-path>` with the public identity stub path saved during [Encrypt and decrypt your first file](../quick-start.md), keeping the quotes (on Windows, run in PowerShell):

```sh
age-plugin-phone recipients -i "<identity-stub-path>" --recipient-type tag
age-plugin-phone recipients -i "<identity-stub-path>" --recipient-type phone
```

Each command prints one public recipient without contacting the phone or reading private state. You can export both addresses from the same pairing.

Use the following command only if you are creating a **new** pairing and want it to display a tag address right away (add `--json` if you need machine-readable output):

```sh
age-plugin-phone setup --label "My PC" --recipient-type tag
```

This example uses the default `auto` connection policy; follow its [platform-specific order](transports.md). Full fingerprint comparison is still required. When resuming a confirmed setup whose public file was already created with `tag`, repeat `--recipient-type tag`; a conflicting type is rejected.

## Encrypt and verify

Create a disposable test file named `synthetic.txt`. Replace `<tag-recipient>` with the exported tag address and `<recovery-recipient>` with your independently tested recovery address:

```sh
age -e -r "<tag-recipient>" -r "<recovery-recipient>" -o synthetic.age synthetic.txt
age -d -i "<identity-stub-path>" -o recovered.txt synthetic.age
```

Verify both phone and recovery paths as in [Encrypt and decrypt your first file](../quick-start.md). A failed tag operation does not switch to phone mode or another pairing. Exporting a new address does not convert existing ciphertext: decrypt and encrypt again to migrate it. Updating a recipient list does not revoke access to old copies; rotate actual upstream credentials when needed.
