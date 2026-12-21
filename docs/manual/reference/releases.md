---
title: "Versions and known limitations"
sidebar_position: 2
---

# Versions and known limitations

## RC 1 {#rc-1}

[0.1.0-rc.1](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1) shipped on December 21, 2026. The [desktop plugin](https://crates.io/crates/age-plugin-phone/0.1.0-rc.1) is also available through Cargo. It is an independently maintained free open-source project provided as-is and has not undergone a third-party security audit. Always include an independent recovery recipient at encryption time and verify recovery with the phone offline.

- **Existing pairings.** [Upgrade the desktop plugin first, then update the phone in place](../guides/recovery.md#upgrade-in-place). Keep your identity, pairing and stub to read existing `phone`, `p256tag` and `p256tagv2` files.
- **New pairings.** Wi-Fi and Developer USB use native dialogs. QR pairing uses a full-screen confirmation page. Confirm only after all 64 fingerprint characters match on both devices. See [connection options](../guides/transports.md).
- **Deleting a phone identity.** Check the public recipient and number of affected pairings before confirming. Ciphertext remains, but removing the key can permanently prevent access.
- **QR troubleshooting.** Check system settings if camera access is denied. Start a new request on the computer after a scan timeout or an invalid response. See [troubleshooting](../troubleshooting.md).

## Current limitations {#limits}

- Every phone-assisted decryption needs fresh native verification. Cached authorization and unattended decryption are unavailable.
- The Windows executable is unsigned. Keep SmartScreen enabled. The Apple Silicon binary has an ad-hoc signature without Developer ID or Apple notarization. Keep Gatekeeper enabled and preserve quarantine. Intel Macs with T2 require a [source build](../installation/macos.md#build-from-source).
- Wi-Fi requires Lumekey in the foreground. Developer USB requires Android USB debugging authorization. QR remains experimental with the desktop viewfinder off by default. Bluetooth (BLE) is unavailable and there is no public iOS build.
- If Wi-Fi drops during verification or Lumekey restarts, wait for listening to resume and start a fresh request on the computer. In Shine 2.14.2, when progress messages are off, its file groups and Hybrid mode can omit retry guidance. Check the desktop result and **Last request** on the phone. See [application integration](../guides/applications.md).
- Windows and macOS cannot guarantee detection of older valid desktop replay snapshots. Never restore replay state from backups.
- A new pairing cannot open old paired `phone` v2 files. [Verify independent recovery](../guides/recovery.md) before replacing a device. A surviving phone identity may open old `tag` files through a new pairing, but lost hardware keys cannot be restored.

## Earlier beta versions

<details>
<summary>Beta 8 through Beta 2 and pre-freeze compatibility history</summary>

### Beta 8 {#beta-8}

[Beta 8](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8) shipped on December 19, 2026. It added the prebuilt Apple Silicon package and `install.sh` and unified the platform checksum lists.

### Beta 7 {#beta-7}

[Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) added the Windows PowerShell installer, separate verification and response-delivery countdowns, and stricter USB device and reverse-port checks.

### Beta 6

The [Beta 6 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6) (December 16, 2026; matching CLI on [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.6)) added the [optional desktop QR viewfinder](../guides/transports.md#qr-viewfinder), improved small-screen QR decoding, automatically closed expired QR response codes, and resumed foreground Wi-Fi discovery after socket errors. Its Windows ZIP used a private test root certificate (never import it into the Windows trust store) and separate platform checksum files.

### Beta 5

[Beta 5](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5) renamed the phone app to Lumekey and kept the app identifiers and pairings. Home began showing Wi-Fi readiness separately from the last request outcome, and Settings added language (English / Simplified Chinese) and appearance (light / dark) choices.

### Beta 4

The [Beta 4 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) added `p256tagv2` support for files encrypted by `age` 1.4.0 or `rage` 0.13.0 alongside legacy `p256tag` files (matching desktop CLI on [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4)). Upgrading both devices preserves the existing pairing, public identity stub, P-256 key, and tag address without re-encryption. The default recipient remains `phone`; hybrid post-quantum tag addresses (`age1tagpq1…`) are unsupported.

### Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3) (December 9, 2026) was the first release targeting frozen protocol v2 (suite 1). It supports only legacy `p256tag` for tag addresses—if either device still runs Beta 3, use the default `phone` recipient when encrypting with `age` 1.4.0 or `rage` 0.13.0 (see [recipient choices](../guides/recipients.md)). In-place upgrade to Beta 3 was tested from a locally built Beta 2 APK; upgrading from the exact published Beta 2 APK remains unverified.

### Beta 2 and pre-freeze compatibility

[Beta 2](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2) fixed continuation past a nonmatching valid v2 phone identity in standard `age` multi-identity configurations without requiring re-pairing from Beta 1. On Beta 2, automatic Wi-Fi discovery can fail after the phone reconnects to the network.

Prerelease versions before protocol freeze do not promise cross-version compatibility, automatic state migration, or downgrade support; sharing the protocol number does not guarantee every feature works with an older phone app. The wire-format compatibility baseline begins at commit `41dd48d` (updating desktop first and phone in place preserved pairings from Alpha 5, though the Alpha 5 phone app rejects newer `p256tag` requests). Follow the [recovery guide](../guides/recovery.md) before upgrading older builds.

</details>
