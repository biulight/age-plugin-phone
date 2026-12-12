---
title: "Support and prerequisites"
sidebar_position: 2
---

# Support and prerequisites

Check your complete desktop/phone combination before installing. A successful build, a published package, and physical-device acceptance are different claims.

| Component | Available path | Boundary |
| --- | --- | --- |
| Windows | Windows 11 or later x64 client, TPM 2.0, Microsoft Platform Crypto Provider; test-signed ZIP or source install | Limited technical beta; not Windows Server or software-key fallback |
| macOS | Source install with Secure Enclave on the recorded Apple Silicon host | Experimental; macOS 14 is the compilation floor, not a tested minimum; Intel/T2 and other OS/hardware combinations remain unverified |
| Android | Signed ARM64 APK; live StrongBox P-256 capability and strong biometric authentication required | Android version alone does not prove hardware compatibility |
| iOS | Existing iOS 17+ development-device cohort, Secure Enclave and Face ID/Touch ID | No external iOS package or TestFlight distribution; Developer USB unavailable |
| Linux desktop | No supported phone-decryption setup path in this beta | Portable builds/tests do not establish desktop hardware-key support |

## How to check your hardware

- **Windows**: Install the CLI and run `age-plugin-phone status`. It performs a read-only check for Windows 11 x64, TPM 2.0, and Microsoft Platform Crypto Provider.
- **macOS**: Install the CLI and run `age-plugin-phone status` to inspect the host details; `status` does not create keys, so Secure Enclave availability is verified during pairing.
- **Android**: Install the verified APK and open it. On first use, tap **Create StrongBox identity** to test live hardware key creation. If the status badge at the top right shows **Ready**, StrongBox hardware support is confirmed. If it shows **Unavailable** or **Unsupported**, that phone cannot be used with this beta.

## Devices used for testing

| Platform | Project test device |
| --- | --- |
| Android | Samsung SM-F9660 (Android 16) |
| iOS | iPhone 15 Pro |
| Windows | Windows 11 x64 PC with TPM 2.0 |
| macOS | Apple Silicon MacBook Pro (MacBookPro18,3, tested on macOS 26.6.2) |

For an existing pairing, see
[versions and known limitations](reference/releases.md) before upgrading.

## Tools and access

- The default phone examples work with age 1.3.1 and 1.4.0. For native tag addresses, check the [encrypting client version](guides/recipients.md).
- Source installation requires Rust 1.88+, plus Windows MSVC C++ Build Tools/Windows SDK or macOS Xcode Command Line Tools.
- Developer USB requires Android platform-tools (`adb`), USB debugging, and explicit ADB authorization. An authorized ADB host has broader phone access than this application needs.
- Wi-Fi requires the app to remain in the foreground on a reachable local IPv4 network. It does not wake the phone in the background.
- QR needs working cameras and permissions at both ends and remains experimental. BLE is reserved but not implemented.

Keep an independent recovery identity outside plugin state and verify it with disposable data. Do not use this beta to protect real secrets. Continue to [Windows installation](installation/windows.md) or [macOS installation](installation/macos.md).
