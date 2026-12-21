---
title: "Phone-authorized age decryption"
sidebar_position: 1
slug: /
---

# Phone-authorized age decryption

**Turn your phone into a hardware decryption key for `age`—your long-term private key never touches your computer, and every decryption requires your fresh biometric approval.**

Pair **Lumekey** on your phone with `age-plugin-phone` on your computer—**no account, no cloud server, and no third-party service**. Once paired, encrypt files on your computer anytime (even with the phone offline), and approve each decryption on your phone over local Wi-Fi, USB, or QR.

## Is it right for you?

**Great fit if you:**

- **Don't want long-term private keys sitting on your computer** — You use `age` or [Shine](guides/applications.md) for `.env` files, API keys, backups, or private notes, and want to stop malware, stolen laptops, or local scripts and AI tools from silently reading your secrets. Every decryption prompts your phone for explicit approval.
- **Want hardware-key protection without buying or plugging in a YubiKey** — Reuse the secure hardware (StrongBox) and biometrics in the Android phone you already carry. Approve everyday decryptions over local Wi-Fi with zero extra hardware cost.
- **Prefer no accounts, subscriptions, or cloud custody** — Everything stays local and peer-to-peer between your computer and your phone, backed by open-source code you can inspect.
- **Want standard `age` workflows with offline encryption** — Encrypt anytime while your phone is offline or locked, or export a `tag` address so other machines can encrypt for you with plain `age` or `rage` without installing this plugin.

**Probably not a fit if you:**

- **Need unattended or CI/CD auto-decryption** — By design, every decryption requires fresh native phone verification and authorization is never cached.
- **Use only iPhone or Linux desktop** — Public packages currently support Android phones paired with Windows 11+ x64 PCs or Macs on macOS 14+ (see [supported platforms](support.md)).

## How it works

Pair once; everyday use stays fast and predictable:

1. **Encrypt offline** (`age -e -r …`) — Encrypt on your computer as usual; your phone does not need to be connected or unlocked.
2. **Start decryption** (`age -d -i …`) — The plugin sends a one-time request to your phone over local Wi-Fi, Developer USB, or QR.
3. **Approve on Lumekey** — Review the request on your phone and complete a fresh biometric prompt (authorization is never cached).
4. **Computer decrypts the file** — Your long-term private key never leaves your phone's secure hardware.

## Start here

Already paired? [Upgrade in place](guides/recovery.md#upgrade-in-place) to keep access to existing files.

Desktop installers need no administrator access and leave `PATH` and system configuration untouched (Lumekey is downloaded from GitHub Releases rather than an app store). For a first pairing, use an Android phone with a Windows 11+ x64 PC or a Mac running macOS 14+ (Apple Silicon or Intel with the Apple T2 Security Chip) over local Wi-Fi or Developer USB.

1. Check [whether your computer and phone are supported](support.md).
2. Follow the installation guide for [Windows](installation/windows.md) or [macOS](installation/macos.md).
3. Complete [Encrypt and decrypt your first file](quick-start.md) with a test file—you'll verify both phone approval and offline recovery in a few minutes. (If you plan to use **Shine**, complete installation and hardware checks first, then see [application integration](guides/applications.md).)

:::warning Always include an independent recovery key
Hardware-bound phone and computer keys cannot be exported. Whenever you encrypt files you want to keep, include both the phone recipient and a recipient for an **independent offline recovery key**, and verify that the recovery key can open the file without the phone—this protects you if a device is lost, reset, replaced, or hits a compatibility issue.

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
