---
title: "Versions and known limitations"
sidebar_position: 2
---

# Versions and known limitations

Use only disposable or synthetic data. Check the [official releases](https://github.com/biulight/age-plugin-phone/releases) for the exact version before following its instructions. Beta 7 instructions apply once the matching downloads are published.

## Beta 7 · Windows and Android {#beta-7}

- Choose the [unsigned Windows ZIP or versioned PowerShell installer](../installation/windows.md#beta-7). Use `SHA256SUMS.txt` for the ZIP, extracted EXE, installer, signed APK, signature record and `release-evidence.json`. The Android signing identity remains unchanged.
- [Upgrade from Beta 6](../guides/recovery.md#beta-7-upgrade) with the desktop first, then Android build `1003` over `1002`. Preserve the original keys, stub and pairing.
- Lumekey identifies whether the countdown is for verification or delivery. Check the computer for the result. [Shine 2.14.2](../guides/applications.md) may hide retry guidance. macOS remains source-only.

The [Beta 6 downloads](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6) from December 16, 2026 use separate platform checksums and signing records. The [Beta 6 CLI](https://crates.io/crates/age-plugin-phone/0.1.0-beta.6) is also available from crates.io.

## Beta 6 and Lumekey {#lumekey}

Beta 6 keeps the Lumekey app name and package identifiers, the `age-plugin-phone` command, and protocol v2. Check **Settings → About Lumekey** on your phone and `age-plugin-phone --version` on your computer. Under **Settings**, you can choose English or Simplified Chinese (**Language**) and light or dark mode (**Appearance**), or follow the system setting.

- New users can [pair a computer and test recovery](../quick-start.md). For new files, use a [paired address from the computer](../guides/recipients.md).
- For [foreground Wi-Fi](../guides/transports.md), **Ready for requests** means Lumekey can accept a new request. After a cancellation, timeout, or lost connection, wait for readiness and restart decryption on the computer. **Last request** shows the previous outcome.
- On a small screen, try the [optional desktop viewfinder](../guides/transports.md#qr-viewfinder). If the response code closes when its countdown expires, start a new decryption on the computer and scan the new request.

## Upgrading to Beta 6

[Verify independent recovery](../guides/recovery.md) before updating either device.

| Starting version | Upgrading to Beta 6 |
| --- | --- |
| Beta 5 | Update the desktop first, then install the verified Beta 6 APK over Beta 5 (build `1002` over `1001`) and keep your original identity and pairing. |
| Beta 4 | Update the desktop first, then install the APK in place. Keep your pairing, keys, and public stub—no re-encryption needed. |
| Beta 3 | Update both devices to open `p256tagv2`. Keep your tag address and original pairing. |
| Beta 1, Beta 2, or earlier | Check the release notes for your version before upgrading. Upgrading in place from the published Beta 2 APK remains unverified. |

## Current limitations

- Every decryption requires fresh native phone verification. No cached authorization or unattended mode exists.
- The Beta 6 Windows ZIP uses a private test root. Keep it out of the trust store. Beta 7 has no Windows signature. Keep SmartScreen enabled.
- macOS support is experimental and verified on recorded Apple Silicon hardware only. Intel/T2 Macs, other OS versions, and GUI callers remain unverified.
- Wi-Fi is foreground-only and experimental. Bluetooth (BLE) is unavailable. Physical testing for QR/tag and multi-phone setups remains incomplete.
- If Wi-Fi drops during verification or Lumekey restarts, the old prompt does not automatically reappear—always start a new decryption request from your computer. (Device testing of rejecting a previously consumed request re-delivered after restart remains incomplete for the signed APK.)
- Windows and macOS do not guarantee detection of older valid desktop replay snapshots. Never restore replay state from backups as recovery.
- Replacing a phone or computer requires independent recovery and re-encryption: a new pairing cannot open old `phone` v2 files. A surviving phone identity may open old `tag` files through a newly confirmed pairing, but lost hardware keys cannot be restored.

## Earlier beta versions

<details>
<summary>Beta 5, Beta 4, Beta 3, Beta 2, and pre-freeze compatibility history</summary>

### Beta 5

[Beta 5](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5) renamed the phone app to Lumekey and kept the app identifiers and pairings. Home began showing Wi-Fi readiness separately from the last request outcome.

### Beta 4

The [Beta 4 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) added `p256tagv2` support for files encrypted by `age` 1.4.0 or `rage` 0.13.0 alongside legacy `p256tag` files (matching desktop CLI on [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4)). Upgrading both devices preserves the existing pairing, public identity stub, P-256 key, and tag address without re-encryption. The default recipient remains `phone`; hybrid post-quantum tag addresses (`age1tagpq1…`) are unsupported.

### Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3) (December 9, 2026) was the first release targeting frozen protocol v2 (suite 1). It supports only legacy `p256tag` for tag addresses—if either device still runs Beta 3, use the default `phone` recipient when encrypting with `age` 1.4.0 or `rage` 0.13.0 (see [recipient choices](../guides/recipients.md)). In-place upgrade to Beta 3 was tested from a locally built Beta 2 APK; upgrading from the exact published Beta 2 APK remains unverified.

### Beta 2 and pre-freeze compatibility

[Beta 2](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2) fixed continuation past a nonmatching valid v2 phone identity in standard `age` multi-identity configurations without requiring re-pairing from Beta 1. On Beta 2, automatic Wi-Fi discovery can fail after the phone reconnects to the network.

Prerelease versions before protocol freeze do not promise cross-version compatibility, automatic state migration, or downgrade support; sharing the protocol number does not guarantee every feature works with an older phone app. The wire-format compatibility baseline begins at commit `41dd48d` (updating desktop first and phone in place preserved pairings from Alpha 5, though the Alpha 5 phone app rejects newer `p256tag` requests). Follow the [recovery guide](../guides/recovery.md) before upgrading older builds.

</details>
