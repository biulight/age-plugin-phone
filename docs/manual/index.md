---
title: "Phone-authorized age decryption"
sidebar_position: 1
slug: /
---

# Phone-authorized age decryption

Use **Lumekey** on your phone and `age-plugin-phone` on your computer to approve individual `age` decryptions with your phone's biometrics—**no account, no cloud server, and no third-party service**. Once paired, you can encrypt files on your computer even when the phone is offline. Each decryption asks you to review and verify the request on your phone while the long-term decryption key stays in your phone's secure hardware.

**How it works at a glance:**

1. **Encrypt offline** (`age -e -r …`) on your computer—your phone does not need to be connected.
2. **Start decryption** (`age -d -i …`) on your computer—the plugin sends a one-time request to your phone over local Wi-Fi, USB, or QR.
3. **Approve on Lumekey**—review the request and complete a fresh biometric prompt (authorization is never cached).
4. **Computer decrypts the file**—your long-term key stays inside your phone's secure hardware.

:::warning For testing only
Use these betas only with files you can afford to lose. Do not use them to protect real secrets. When you encrypt a test file, include both the phone recipient and a recipient for an independent recovery key, and verify that the recovery key can open the file without the phone.
:::

Check [which version to install](reference/releases.md) first. Beta 6 and Beta 7 use different Windows downloads and checksums.

## Key concepts

| Item | Where it lives | What it does |
| --- | --- | --- |
| **Recipient** (`age1phone1…` or `age1tag1…`) | Public address (safe to share or store in config) | Passed to `age -e -r` to encrypt files—no phone connection needed. Always copy the address printed by `age-plugin-phone setup` or `age-plugin-phone recipients` on your computer. |
| **Public identity stub** (`identity-….txt`) | On your paired computer | Passed to `age -d -i` so `age` knows which paired phone to ask. Contains **no** private key and is **not** a backup of your pairing or phone key. |
| **Independent recovery key** (`AGE-SECRET-KEY-…`) | Stored offline outside this plugin (e.g., password manager, encrypted USB, or paper backup) | Include its **public recipient** alongside the phone recipient when encrypting. Use the recovery key to open files if your phone or computer is lost, broken, or replaced. |

## Start here

Already paired with an earlier beta? [Upgrade in place](guides/recovery.md) to keep access to existing files.

For a first pairing, you need an Android phone and either a Windows 11 (or later) x64 PC or an experimental Apple Silicon Mac. Pair over local Wi-Fi or Developer USB. There is no public iPhone package yet.

1. Check [whether your computer and phone are supported](support.md).
2. Follow the installation guide for [Windows](installation/windows.md) or [macOS](installation/macos.md).
3. Follow [Encrypt and decrypt your first file](quick-start.md). You’ll open the same test file once with phone approval and once with the recovery key. (If you plan to use **Shine**, complete installation and hardware checks first, then see [application integration](guides/applications.md).)

## After your first test

- Explore [other ways to connect your phone](guides/transports.md) (Wi-Fi, Developer USB, or QR).
- Compare [phone and tag recipients](guides/recipients.md).
- Use the plugin [with Shine (an age-based secrets manager) or another age-compatible application](guides/applications.md).
- Before replacing a device or uninstalling Lumekey, read [how to upgrade, revoke, and recover](guides/recovery.md).
- Before changing versions, check [compatibility and known limitations](reference/releases.md).
