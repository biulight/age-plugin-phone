---
title: "Choose phone or tag recipients"
sidebar_position: 2
---

# Choose phone or tag recipients

Choose the public address format for new encryption. Both formats use the same public identity stub for decryption and require intact paired desktop state, the phone, and fresh verification.

| Choice | Encrypting machine | Privacy and compatibility |
| --- | --- | --- |
| `phone` (default) | Compatible age client and phone plugin | Phone v2 uses private paired-desktop selection; legacy v1 remains readable for unambiguous files |
| `tag` (explicit) | A client with native tag encryption; no phone plugin needed | Anyone who knows the recipient can test whether a stanza may target it |

For the same tag address, compatibility depends on the stanza the encrypting client writes.

- **`p256tag`** — Beta 3 can open this format. Verified examples of clients that write it include age 1.3.1, age 1.3.2 and rage 0.12.1. Its short recipient-hash prefix also allows an observer to correlate files by enumeration.
- **`p256tagv2`** — age 1.4.0 and rage 0.13.0 write this format. Phone decryption requires support on both the desktop and phone. That support is unreleased. With Beta 3, use the default `phone` address for new files from these clients. For an existing file, use an independent recovery identity included at encryption or keep the file until both endpoints support it.

## Export from an existing pairing

Use the public stub from [setup](../quick-start.md):

```sh
age-plugin-phone recipients -i phone-identity.txt --recipient-type tag
age-plugin-phone recipients -i phone-identity.txt --recipient-type phone
```

Each invocation prints one public recipient. Export does not contact the phone or open private state. You can keep your existing protocol v2 pairing when updating both endpoints for tag support.

To make a new setup display a tag recipient:

```sh
age-plugin-phone setup --label "Test laptop" --recipient-type tag --json
```

This example uses the default `auto` connection policy; follow its [platform-specific order](transports.md). Full fingerprint comparison is still required. When resuming a confirmed setup whose public file was already created with tag, repeat `--recipient-type tag`; a conflicting type is rejected.

## Encrypt and verify

Replace both recipient placeholders with exported public addresses. The second must be an independently tested recovery recipient:

```sh
age -e -r '<tag-recipient>' -r '<recovery-recipient>' -o synthetic.age synthetic.txt
age -d -i phone-identity.txt -o recovered.txt synthetic.age
```

Verify both phone and recovery paths as in the [quick start](../quick-start.md). A failed tag operation does not switch to phone mode or another pairing. Exporting a new address does not convert existing ciphertext: decrypt and encrypt again to migrate it. Updating a recipient list does not revoke access to old copies; rotate actual upstream credentials when needed.
