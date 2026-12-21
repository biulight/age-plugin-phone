---
title: "Support and prerequisites"
sidebar_position: 2
---

# Support and prerequisites

Before installing, check whether your computer and phone combination is supported. This plugin relies on dedicated security hardware on both devices and never falls back to software keys.

| Platform | Status | Requirements and limits |
| --- | --- | --- |
| **Windows** | RC 1 | Windows 11 (or later) x64 with TPM 2.0 and Microsoft Platform Crypto Provider. Provided via PowerShell installer, portable ZIP, or source build. Windows Server and software-key fallbacks are not supported. |
| **macOS** | RC 1 | macOS 14 or later with Secure Enclave. Apple Silicon supports the [prebuilt plugin](installation/macos.md#install-plugin) or a source build. Intel Macs require the Apple T2 Security Chip and a [source build](installation/macos.md#build-from-source). |
| **Android** | RC 1 | Signed ARM64 APK. Requires StrongBox (P-256) security hardware and strong biometrics (fingerprint or secure face unlock). A recent Android version alone does not guarantee StrongBox support. |
| **iOS** | Not publicly available | Internal development testing only (iOS 17+ with Secure Enclave and Face ID/Touch ID). No App Store or TestFlight distribution; Developer USB is unavailable. |
| **Linux desktop** | Not supported | No supported hardware-backed desktop setup path in RC 1. |

## How to check your hardware

### Quick check before installing

- **Windows**: Confirm you are on Windows 11 or later on an x64 PC with TPM 2.0 enabled.
- **macOS**: Check About This Mac for an Apple M-series chip or an Intel processor. On Intel, run `system_profiler SPiBridgeDataType` and look for `Apple T2 Security Chip`.
- **Android**: Make sure your phone has a screen lock and strong biometrics enrolled in system settings. Check StrongBox support by creating an identity in Lumekey on first use.

### Checks after installation

- **Windows**: Run `age-plugin-phone status` after [installing on Windows](installation/windows.md). It performs a read-only check for Windows 11 x64, TPM 2.0, and Microsoft Platform Crypto Provider.
- **macOS**: Run `age-plugin-phone status` after [installing on macOS](installation/macos.md) to inspect host details; `status` does not create keys, so Secure Enclave usability is confirmed during pairing.
- **Android**: On a new installation of Lumekey, tap **Get started → Create identity** and wait for **Identity created**. If you already have an identity, open **Settings → My identity** and check for **Identity ready** and StrongBox. If the identity shows as unavailable, stop and check [troubleshooting](troubleshooting.md) without uninstalling or clearing app data.

## Devices tested by the project

RC 1 retained the original pairings between the Samsung phone and all three computers below. Each computer decrypted old and new files in all three formats (`phone`, `p256tag`, and `p256tagv2`) over foreground Wi-Fi and recovered them independently with the phone offline. Windows and Apple Silicon also passed Developer USB checks and QR pairing and decryption using the phone’s cover screen. The iPhone below is for internal development testing only.

| Platform | Test device |
| --- | --- |
| Android | Samsung SM-F9660 (Android 16) |
| iOS (internal dev only; no public build) | iPhone 15 Pro |
| Windows | Windows 11 x64 PC with TPM 2.0 |
| macOS | Apple Silicon MacBook Pro (MacBookPro18,3, macOS 27.0.1 with Xcode), ARM64 package |
| macOS | Intel MacBook Pro with T2 (MacBookPro15,2, macOS 15.7.7), x86_64 source build |

Already paired? Check [versions and known limitations](reference/releases.md) before upgrading.

## Required tools and network notes

- **age client**: Install `age` 1.3 or later (tested with 1.3.1, 1.3.2, and 1.4.0; the default `phone` examples work with all of them). For native `tag` addresses, check the [encrypting client version](guides/recipients.md).
- **Building from source** is required on Intel Macs and optional on Apple Silicon and Windows. Use Rust 1.88+ with Xcode Command Line Tools on macOS or MSVC C++ Build Tools and the Windows SDK on Windows.
- **Foreground Wi-Fi**: Because Lumekey uses no cloud push server, it must remain open in the foreground on a reachable local IPv4 network and cannot wake in the background.
- **Developer USB**: Requires Android Platform-Tools (`adb`), USB debugging, and explicit ADB authorization. Note that an authorized ADB computer has broader access to your phone than this plugin needs.
- **QR & Bluetooth**: QR works offline without a shared network or USB cable, but requires working cameras and camera permissions on both devices. Bluetooth (BLE) is reserved in the CLI but not yet implemented.

Next: continue to [Windows installation](installation/windows.md) or [macOS installation](installation/macos.md).
