---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

This is an experimental source-install path. Check the [recorded hardware boundary](../support.md) first.

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md) before installing. Keep your existing desktop state and phone app data; you do not need to run `setup` again.
:::

## Install and inspect

Install Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler. Then run in Terminal:

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo places the executable in its normal `bin` directory (`~/.cargo/bin`). Include that directory in the `PATH` used by `age`; GUI applications may inherit a different path. Desktop installation does not require Android/iOS development tooling or a Developer ID certificate.

### Check `status` output

On an Apple Silicon Mac, `age-plugin-phone status` prints platform lines like:

```text
desktop_os: macos
desktop_arch: aarch64
macos_support: experimental_acceptance_incomplete
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note Expected `alpha` and `unverified` lines in `status`
Because `status` is strictly read-only, it does not create Secure Enclave keys or open the camera—so `unverified_no_key_operation_performed` and `experimental_acceptance_incomplete` are normal on macOS, as is the legacy `status: common-transport-adb-alpha` line (and `AGE IDENTITY · ALPHA` in the phone app). Actual Secure Enclave operations are checked during `setup`. Verify the version with `age-plugin-phone --version` (`0.1.0-beta.4`).
:::

## Prepare Android and age

Download the signed Android ARM64 APK (`age-plugin-phone-0.1.0-beta.4-android-arm64.apk`), Android checksum file, and signature-verification record from [Beta 4](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4). Review the signing record and compare the following hash with the release checksum before installation:

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.4-android-arm64.apk
```

Install [age](https://github.com/FiloSottile/age#installation) 1.3+ and [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) (`adb`)—for example via Homebrew (`age` and `android-platform-tools`) or the official downloads. If you plan to pair over Wi-Fi or QR instead of USB, skip the USB steps and follow [Choose a connection](../guides/transports.md).

On your Android phone, enable **Developer options** and **USB debugging**, connect it over USB, and authorize only this Mac. Then check the tools and device status:

```sh
age --version
adb version
adb devices -l
```

Check that the phone appears as `device`. If it appears as `unauthorized`, unlock the phone, accept the authorization prompt, and check again. Keep the serial number private.

Install the verified APK on the phone (either transfer it to the phone or run `adb install -r age-plugin-phone-0.1.0-beta.4-android-arm64.apk`). If an older version is already installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open the phone app (its UI is in English). On first use, tap **Create StrongBox identity** and complete the native flow. Confirm that the badge at the top right changes to **Ready**.

Continue to [Encrypt and decrypt your first file](../quick-start.md).

For Android over USB on macOS, specify `--transport adb` when pairing. The `auto` setting tries Wi-Fi discovery and falls back to QR if no listener is found. Each decryption still requires phone verification, even with ADB authorized. There is no public iPhone package, and iPhone cannot use ADB.
