---
title: "Support and prerequisites"
sidebar_position: 2
---

# Support and prerequisites

Before installing, check whether your computer and phone combination is supported. This plugin relies on dedicated security hardware on both devices and never falls back to software keys.

| Platform | Status | Requirements and limits |
| --- | --- | --- |
| **Windows** | Beta | Windows 11 (or later) x64 with TPM 2.0 and Microsoft Platform Crypto Provider. Beta 6 has a test-signed ZIP. Beta 7 uses an unsigned ZIP with an optional PowerShell installer. Both support source builds. Windows Server and software-key fallbacks are not supported. |
| **macOS** | Experimental | Apple Silicon Mac with Secure Enclave, built from source. The minimum deployment target is macOS 14. See the tested configuration below. Intel/T2 Macs are unverified. |
| **Android** | Beta | Signed ARM64 APK. Requires StrongBox (P-256) security hardware and strong biometrics (fingerprint or secure face unlock). A recent Android version alone does not guarantee StrongBox support. |
| **iOS** | Not publicly available | Internal development testing only (iOS 17+ with Secure Enclave and Face ID/Touch ID). No App Store or TestFlight distribution; Developer USB is unavailable. |
| **Linux desktop** | Not supported | No supported hardware-backed desktop setup path in this beta. |

## How to check your hardware

### Quick check before installing

- **Windows**: Confirm you are on Windows 11 or later on an x64 PC with TPM 2.0 enabled.
- **macOS**: Confirm you have an Apple Silicon Mac (M-series chip) with Secure Enclave.
- **Android**: Make sure your phone has a screen lock and strong biometrics enrolled in system settings. Check StrongBox support by creating an identity in Lumekey on first use.

### Checks after installation

- **Windows**: Run `age-plugin-phone status` after [installing on Windows](installation/windows.md). It performs a read-only check for Windows 11 x64, TPM 2.0, and Microsoft Platform Crypto Provider.
- **macOS**: Run `age-plugin-phone status` after [installing on macOS](installation/macos.md) to inspect host details; `status` does not create keys, so Secure Enclave usability is confirmed during pairing.
- **Android**: On a new installation of Lumekey, tap **Get started → Create identity** and wait for **Identity created**. If you already have an identity, open **Settings → My identity** and check for **Identity ready** and StrongBox. If the identity shows as unavailable, stop and check [troubleshooting](troubleshooting.md) without uninstalling or clearing app data.

## Devices tested by the project

The Beta 6 release packages were tested together on the Windows PC and Samsung foldable phone below, covering Shine over foreground Wi-Fi and Developer USB as well as `age` decryption over QR on the phone’s folded outer screen. The Mac and iPhone are part of the wider test inventory (iPhone tests used a development build). These results apply to Beta 6. Check the [version guide](reference/releases.md#beta-7) before choosing a different package.

| Platform | Test device |
| --- | --- |
| Android | Samsung SM-F9660 (Android 16) |
| iOS | iPhone 15 Pro |
| Windows | Windows 11 x64 PC with TPM 2.0 |
| macOS | Apple Silicon MacBook Pro (MacBookPro18,3, macOS 26.6.2) |

Already paired with an earlier beta? Check [versions and known limitations](reference/releases.md) before upgrading.

## Required tools and network notes

- **age client**: Install `age` 1.3.1 or 1.4.0 (the default `phone` examples work with both). For native `tag` addresses, check the [encrypting client version](guides/recipients.md).
- **Building from source** (optional on Windows, required on macOS): Rust 1.88+, plus Windows MSVC C++ Build Tools / Windows SDK on Windows or Xcode Command Line Tools on macOS.
- **Foreground Wi-Fi**: Because Lumekey uses no cloud push server, it must remain open in the foreground on a reachable local IPv4 network and cannot wake in the background.
- **Developer USB**: Requires Android Platform-Tools (`adb`), USB debugging, and explicit ADB authorization. Note that an authorized ADB computer has broader access to your phone than this plugin needs.
- **QR & Bluetooth**: QR requires working cameras and camera permissions on both devices and remains experimental. Bluetooth (BLE) is reserved in the CLI but not yet implemented.

Next: continue to [Windows installation](installation/windows.md) or [macOS installation](installation/macos.md).
