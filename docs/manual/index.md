---
title: "Phone-authorized age decryption"
sidebar_position: 1
slug: /
---

# Phone-authorized age decryption

After pairing, you can encrypt a file on your computer with age even when your phone is offline. When you use the plugin to decrypt it on the paired computer, approve the request on your phone. The computer decrypts the file. The long-term decryption key stays on the phone, and each request needs a new approval.

:::warning Beta 4 is for testing only
Use **0.1.0-beta.4** only with files you can afford to lose. Do not use it to protect real secrets. When you encrypt a test file, include both the phone recipient and a recipient for a separate recovery key. Check that the recovery key can open the file without the phone.
:::

## Key concepts

- **Recipient (`age1phone1…` or `age1tag1…`)**: A public encryption address passed to `age -e -r`. Encrypting to it requires no phone connection. Always copy the address printed by `age-plugin-phone setup` (or `age-plugin-phone recipients`).
- **Public identity stub (`identity-….txt`)**: A small non-secret text file created on your computer when you pair. Passing it to `age -d -i` tells age to request decryption approval from your paired phone. It contains no private key and is **not** a backup of your pairing or phone key.
- **Independent recovery key**: A standard offline age identity stored outside this plugin. Include its public recipient on every encrypted file so you can still open your files if your phone or computer is lost or replaced.

## Start here

The tutorial pairs a Windows 11 or later x64 PC with an Android phone over USB. Both devices must meet the hardware requirements. macOS has an experimental source installation. There is no public iPhone package.

1. Check [whether your computer and phone are supported](support.md).
2. Follow the installation guide for [Windows](installation/windows.md) or [macOS](installation/macos.md).
3. Follow [Encrypt and decrypt your first file](quick-start.md). You’ll open the same test file once with phone approval and once with the recovery key.

## After your first test

- Explore [other ways to connect your phone](guides/transports.md).
- Compare [phone and tag recipients](guides/recipients.md).
- Use the plugin [with Shine (an age-based secrets manager) or another age-compatible application](guides/applications.md).
- Before replacing a device, read [how to recover your files](guides/recovery.md).
- Before changing versions, check [compatibility and known limitations](reference/releases.md).
