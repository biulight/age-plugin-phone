---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

This is an experimental source-install path. Check the [recorded hardware boundary](../support.md). If you already have a pairing, follow the [upgrade steps](../guides/recovery.md) before installing.

## Install and inspect

Install Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler. Then run in Terminal:

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo places the executable in its normal `bin` directory. Include that directory in the `PATH` used by age; GUI applications may inherit a different path. Desktop installation does not require Android/iOS development tooling or a Developer ID certificate. `status` does not create keys or request camera permission; actual setup still needs working Secure Enclave operations.

## Prepare Android and age

Download the signed Android ARM64 APK from [Beta 4](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4). Review the Android signature verification record and compare the following hash with the release checksum before installation.

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.4-android-arm64.apk
```

Install the verified APK over any existing installation. If Android reports a signing conflict, stop. Do not uninstall the app or clear its data. Keep any existing StrongBox identity. Only on first use, select **Create StrongBox identity** and complete the native flow. Confirm that the app reports an available StrongBox identity.

Install [age](https://github.com/FiloSottile/age#installation) 1.3+. The following steps prepare the USB connection used in the quick start. If your existing pairing uses Wi-Fi or QR, keep using [that connection](../guides/transports.md) after upgrading and skip USB setup.

Install Android SDK platform-tools. Connect the phone over USB, enable USB debugging and authorize only the intended computer. Then check the tools and device status.

```sh
age --version
adb version
adb devices -l
```

Check that the phone appears as `device`. If it appears as `unauthorized`, confirm the authorization on the phone and check again. Keep the serial number private.

For a first pairing, continue to the [quick start](../quick-start.md). After an upgrade, decrypt a test file with the existing pairing. Then disconnect the phone and open the same file with the independent recovery identity. You do not need to run `setup` again.

For Android over USB on macOS, specify `--transport adb` when pairing. The `auto` setting tries Wi-Fi discovery and falls back to QR if no listener is found. Each decryption still requires phone verification, even with ADB authorized. There is no public iPhone package, and iPhone cannot use ADB.
