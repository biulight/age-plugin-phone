---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

Use an Apple Silicon Mac with Secure Enclave and macOS 14 or later. Support is [experimental](../support.md).

:::note Beta 8 packages
Use these instructions only when the [official releases](https://github.com/biulight/age-plugin-phone/releases) list Beta 8 and its downloads. For [Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7), follow that release's instructions.
:::

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md#upgrade-in-place) before installing. Keep your existing desktop state and phone app data; you do not need to run `setup` again.
:::

## Install the plugin {#install-plugin}

Download `install.sh` and `SHA256SUMS.txt` from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8). The prebuilt plugin needs no Rust, Xcode or administrator access. It has an ad-hoc signature without Developer ID or Apple notarization. If macOS blocks it, stop and keep Gatekeeper enabled.

Inspect the script and compare the following hash with its unique entry in the trusted checksum list. Stop on a mismatch. The list cannot authenticate a replacement of the entire release.

```sh
shasum -a 256 install.sh
```

Run the saved script after verification. It checks the archive and executable before replacing the plugin.

```sh
sh ./install.sh
```

The default is `~/.local/bin/age-plugin-phone`. To change it, set `AGE_PLUGIN_PHONE_INSTALL_DIR` to a user-owned absolute directory without symlinks, outside Cargo and pairing directories. The script leaves PATH unchanged. If it detects a Cargo-managed bin directory or unsafe file permissions, keep the old copy and choose a separate directory. Preserve Cargo’s installation records.

### Manual download

Download `age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz` from the same release. Check its hash before extracting.

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz
```

Only after a match, extract into a new empty folder. In that folder, compare the executable hash with the separate `age-plugin-phone` entry before use. Keep the verified copy in a separate directory on PATH.

```sh
shasum -a 256 age-plugin-phone
```

### Check PATH and version

For the default installation, put the directory first in this shell. Adapt the path for other locations. Check for older copies or wrappers before proceeding.

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
```

Check the verified file directly. Keep the same PATH order in your shell settings, restart Shine and confirm that both age and Shine use this file. GUI apps may inherit a different PATH.

```sh
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

### Optional source build

Cargo installs into `~/.cargo/bin` by default. This route requires Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler.

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.8' --locked
```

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
The `alpha` label (`common-transport-adb-alpha`) in `status` is historical. This read-only check does not create keys or open the camera, so `unverified_no_key_operation_performed` and `experimental_acceptance_incomplete` are expected. Secure Enclave operations are verified during `setup`. Run `age-plugin-phone --version` and check for `0.1.0-beta.8`.
:::

## Prepare Android and age

Download [`age-plugin-phone-0.1.0-beta.8-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-android-arm64.apk) (signed Android ARM64 APK, build `1004`) from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8).

Download [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) and [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/android-signature-verification.txt) from the same release, then compare both hashes:

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-android-arm64.apk android-signature-verification.txt
```

Confirm `android-signature-verification.txt` reports `release_version: 0.1.0-beta.8`, `version_code: 1004`, and `signature_verification: passed`. When upgrading, compare `certificate_sha256` against your previous release record; stop if it differs.

Install [age](https://github.com/FiloSottile/age#installation) 1.3 or later and check `age --version`. For Wi-Fi or QR, transfer the APK to your phone and skip the USB steps below. See [Choose a connection](../guides/transports.md).

### Developer USB only

Install [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) for `adb`.

On your Android phone, enable **Developer options** and **USB debugging**, connect it over USB, and authorize only this Mac. Then check the tools and device status:

```sh
adb version
adb devices -l
```

Check that the phone appears as `device`. If it appears as `unauthorized`, unlock the phone, accept the authorization prompt, and check again. Keep the serial number private.

### Install Lumekey on Android

Install the APK on your phone:

- **Without USB**: Transfer the APK to your phone and open it. Android will ask you to allow **"Install unknown apps"** for your file manager or browser.
- **With USB (`adb`)**: Run `adb install -r age-plugin-phone-0.1.0-beta.8-android-arm64.apk`.

If an older version is already installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for `0.1.0-beta.8` and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md#upgrade-in-place).

:::note macOS connection notes
To pair an Android phone over USB on macOS, pass `--transport adb` explicitly—the default `auto` policy tries Wi-Fi discovery first and falls back to QR (not ADB) on macOS. Each decryption still requires phone verification even when ADB is authorized. There is no public iPhone package, and iPhone cannot use ADB.
:::

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
