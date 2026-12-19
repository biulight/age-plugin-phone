---
title: "Versions and known limitations"
sidebar_position: 2
---

# Versions and known limitations

Use only disposable or synthetic data. Check the [official releases](https://github.com/biulight/age-plugin-phone/releases) for the latest downloads.

## Beta 8 {#beta-8}

[Beta 8](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8) was released on December 19, 2026. The matching [desktop CLI is on crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.8). You can upgrade in place from Beta 3–7 and keep using all three recipient formats (`phone`, `p256tag`, and `p256tagv2`).

- **macOS installation** — Apple Silicon users can install the [prebuilt ARM64 plugin](../installation/macos.md#install-plugin) with `install.sh` or by hand. The script verifies the archive, executable hash and signature before replacement and keeps Cargo installations separate. Intel Macs with T2 require a [source build](../installation/macos.md#build-from-source).
- **Unified release checksums**: ships one `SHA256SUMS.txt` covering the macOS archive, Windows ZIP, both installers, both inner executables, and the signed Android APK.
- **In-place upgrade from Beta 3–7**: [upgrade the desktop plugin first](../guides/recovery.md#upgrade-in-place), then install the Beta 8 Android APK over the existing app without re-pairing. Apple Silicon users moving from an earlier Cargo build to `install.sh` should verify `PATH` precedence or uninstall the old Cargo copy.

## Beta 7 {#beta-7}

[Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) stays compatible with Beta 3–6 pairings and existing recipient formats. Check **Settings → About Lumekey** on your phone and `age-plugin-phone --version` on your computer.

- **Simpler Windows installation**: adds a [PowerShell installer](../installation/windows.md#powershell-installer) alongside the portable ZIP, with a single `SHA256SUMS.txt` checksum list for the release. Beta 7 on macOS requires a source build.
- **Clearer expiry and retry handling**: Lumekey distinguishes verification and response-delivery countdowns, enforces signed request deadlines, and gives clearer retry guidance for Wi-Fi, Developer USB, and QR.
- **Stricter USB checks**: verifies the selected Android device and reverse-port mapping before accepting results, and flags uncertain cleanup instead of ignoring it.
- **In-place upgrades**: upgrade from Beta 3–6 by updating the desktop plugin first and installing the Beta 7 Android APK over the existing app—your keys, pairing, and existing `phone`, `p256tag`, and `p256tagv2` files stay intact. (Upgrading in place from Beta 1 or Beta 2 remains unverified.)

## Current limitations

- Every decryption requires fresh native phone verification. No cached authorization or unattended mode exists.
- Windows beta executables are not commercially code-signed yet; keep SmartScreen enabled.
- On macOS, [testing](../support.md) covered the Apple Silicon package and a source build on an Intel Mac with T2. A clean macOS 14 installation without developer tools, Gatekeeper behavior after a browser download and GUI callers remain unverified.
- Wi-Fi is foreground-only. Bluetooth (BLE) is unavailable. Physical testing for QR/tag and multi-phone setups remains incomplete.
- If Wi-Fi drops during verification or Lumekey restarts, the old prompt does not automatically reappear—always start a new decryption request from your computer.
- Windows and macOS do not guarantee detection of older valid desktop replay snapshots. Never restore replay state from backups as recovery.
- Replacing a phone or computer requires independent recovery and re-encryption: a new pairing cannot open old `phone` v2 files. A surviving phone identity may open old `tag` files through a newly confirmed pairing, but lost hardware keys cannot be restored.

## Earlier beta versions

<details>
<summary>Beta 6, Beta 5, Beta 4, Beta 3, Beta 2, and pre-freeze compatibility history</summary>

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
