---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

This is an experimental source-install path for Apple Silicon Macs. Check [support and prerequisites](../support.md) first.

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md) before installing. Keep your existing desktop state and phone app data; you do not need to run `setup` again.
:::

## Install and inspect

The examples below use **Beta 6**. For **Beta 7**, wait for the CLI on crates.io and the matching signed APK on the [Releases page](https://github.com/biulight/age-plugin-phone/releases). Substitute `0.1.0-beta.7` in the Cargo command, APK filename and version checks. Use `age-plugin-phone-0.1.0-beta.7-android-arm64.apk`, `SHA256SUMS.txt` and `android-signature-verification.txt` for build `1003`. Check both the APK and signer record hashes with `shasum -a 256`. Compare `certificate_sha256` with the previous trusted Android record before upgrading. No macOS archive or installer is provided for Beta 7.

Install Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler. Then run in Terminal:

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.6' --locked
age-plugin-phone --version
age-plugin-phone status
```

Cargo places the executable in `~/.cargo/bin`. Include that directory in the `PATH` used by `age`; GUI applications may inherit a different path. Desktop installation does not require Android/iOS development tooling or a Developer ID certificate.

### Check `status` output

On an Apple Silicon Mac, `age-plugin-phone status` prints lines like:

```text
status: common-transport-adb-alpha
...
desktop_os: macos
desktop_arch: aarch64
macos_support: experimental_acceptance_incomplete
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note Check the CLI version
The `alpha` label (`common-transport-adb-alpha`) in `status` is historical. This read-only check does not create keys or open the camera, so `unverified_no_key_operation_performed` and `experimental_acceptance_incomplete` are expected. Secure Enclave operations are verified during `setup`. Run `age-plugin-phone --version` and check for `0.1.0-beta.6`.
:::

## Prepare Android and age

For Beta 7, use the files and checks listed above. The following three downloads apply only to Beta 6.

From the [Beta 6 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6), download:

- [`age-plugin-phone-0.1.0-beta.6-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-arm64.apk) (signed Android ARM64 APK; build `1002`)
- [`age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt) (checksums)
- [`age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt) (signature record)

Check that `release_version` in the signature record is `0.1.0-beta.6`. In your download folder, compare the following hash with the APK entry in the checksum file. Stop if it differs.

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.6-android-arm64.apk
```

Install [age](https://github.com/FiloSottile/age#installation) 1.3 or later and check `age --version`. For Wi-Fi or QR, transfer the verified APK to your phone and skip the USB steps below. See [Choose a connection](../guides/transports.md).

### Developer USB only

Install [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) for `adb`.

On your Android phone, enable **Developer options** and **USB debugging**, connect it over USB, and authorize only this Mac. Then check the tools and device status:

```sh
adb version
adb devices -l
```

Check that the phone appears as `device`. If it appears as `unauthorized`, unlock the phone, accept the authorization prompt, and check again. Keep the serial number private.

### Install Lumekey on Android

Install the verified APK on the phone:

- **Without USB**: Transfer the verified APK to your phone and open it. Android will ask you to allow **"Install unknown apps"** for your file manager or browser—only install the APK whose SHA-256 hash you verified above.
- **With USB (`adb`)**: Run `adb install -r age-plugin-phone-0.1.0-beta.6-android-arm64.apk`.

If an older version is already installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for `0.1.0-beta.6` and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md).

:::note macOS connection notes
To pair an Android phone over USB on macOS, pass `--transport adb` explicitly—the default `auto` policy tries Wi-Fi discovery first and falls back to QR (not ADB) on macOS. Each decryption still requires phone verification even when ADB is authorized. There is no public iPhone package, and iPhone cannot use ADB.
:::

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
