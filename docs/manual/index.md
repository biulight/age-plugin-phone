---
title: "Phone-authorized age decryption"
sidebar_position: 1
slug: /
---

# Phone-authorized age decryption

**Use your phone as a hardware key for `age`. Its private key stays in the phone’s secure hardware. Each decryption using this identity requires fresh biometric verification.**

Pair **Lumekey** on your phone with `age-plugin-phone` on your computer. No account, cloud server or third-party service is required. Encrypt files even when the phone is offline. For phone-assisted decryption, send the request over local Wi-Fi, Developer USB or QR.

## Is it right for you?

**Great fit if you:**

- **Want to approve decryption requests yourself.** When you use `age` or [Shine](guides/applications.md) for `.env` files, API keys, backups or private notes, a local script can request decryption, but using your phone identity still requires your approval on the phone.
- **Want hardware-key protection without buying or plugging in a YubiKey** — Reuse the secure hardware (StrongBox) and biometrics in the Android phone you already carry. Approve everyday decryptions over local Wi-Fi with zero extra hardware cost.
- **Prefer no accounts, subscriptions, or cloud custody** — Everything stays local and peer-to-peer between your computer and your phone, backed by open-source code you can inspect.
- **Want standard `age` workflows with offline encryption** — Encrypt anytime while your phone is offline or locked, or export a `tag` address so other machines can encrypt for you with plain `age` or `rage` without installing this plugin.

**Probably not a fit if you:**

- **Need unattended decryption in CI/CD or background jobs.** The phone identity requires fresh verification for each request and never caches approval.
- **Use only iPhone or Linux desktop** — Public packages currently support Android phones paired with Windows 11+ x64 PCs or Macs on macOS 14+ (see [supported platforms](support.md)).

## How it works

Pair once; everyday use stays fast and predictable:

1. **Encrypt offline** (`age -e -r …`) — Encrypt on your computer as usual; your phone does not need to be connected or unlocked.
2. **Start decryption** (`age -d -i …`) — The plugin sends a one-time request to your phone over local Wi-Fi, Developer USB, or QR.
3. **Approve on Lumekey** — Review the request on your phone and complete a fresh biometric prompt (authorization is never cached).
4. **The computer decrypts the file.** Only approve requests you initiated on a trusted computer. Malware on the computer can read the plaintext after you approve.

## Start here

Already paired? [Upgrade in place](guides/recovery.md#upgrade-in-place) to keep access to existing files.

Desktop installers need no administrator access and leave `PATH` and system configuration untouched (Lumekey is downloaded from GitHub Releases rather than an app store). For a first pairing, use an Android phone with a Windows 11+ x64 PC or a Mac running macOS 14+ (Apple Silicon or Intel with the Apple T2 Security Chip) over local Wi-Fi or Developer USB.

1. Check [whether your computer and phone are supported](support.md).
2. Follow the installation guide for [Windows](installation/windows.md) or [macOS](installation/macos.md).
3. Complete [Encrypt and decrypt your first file](quick-start.md) with a test file—you'll verify both phone approval and offline recovery in a few minutes. (If you plan to use **Shine**, complete installation and hardware checks first, then see [application integration](guides/applications.md).)

:::warning Always include an independent recovery key
Encrypt to both your phone recipient and an independent recovery recipient. The recovery key can decrypt the file without phone approval. Store it offline, separate from both devices, and verify that it opens the file with the phone offline.

`0.1.0-rc.1` (Release Candidate 1 / RC 1) is an independently maintained free open-source project provided as-is. Its pairing and file format are stable, but it has not undergone a third-party security audit and has been tested on a limited set of [supported devices](support.md); if you encounter a device compatibility issue, please report it on GitHub.
:::

## Key concepts

| Item | Where it lives | What it does |
| --- | --- | --- |
| **Recipient** (`age1phone1…` or `age1tag1…`) | Public address (safe to share or store in config) | Passed to `age -e -r` to encrypt files—no phone connection needed. Always copy the address printed by `age-plugin-phone setup` or `age-plugin-phone recipients` on your computer. |
| **Public identity stub** (`identity-….txt`) | On your paired computer | Passed to `age -d -i` so `age` knows which paired phone to ask. Contains **no** private key and is **not** a backup of your pairing or phone key. |
| **Independent recovery key** (`AGE-SECRET-KEY-…`) | Stored offline outside this plugin (e.g., password manager, encrypted USB, or paper backup) | Include its **public recipient** alongside the phone recipient when encrypting. Use the recovery key to open files if your phone or computer is lost, broken, or replaced. |

## After your first test

- Explore [other ways to connect your phone](guides/transports.md) (Wi-Fi, Developer USB, or QR).
- Compare [phone and tag recipients](guides/recipients.md).
- Use the plugin [with Shine (an age-based secrets manager) or another age-compatible application](guides/applications.md).
- Before replacing a device or uninstalling Lumekey, read [how to upgrade, revoke, and recover](guides/recovery.md).
- Before changing versions, check [compatibility and known limitations](reference/releases.md).
