---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

Use an Apple Silicon Mac with Secure Enclave and macOS 14 or later. Review [support and prerequisites](../support.md) first.

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md#upgrade-in-place) before installing. Do not uninstall the phone app or clear its data; you do not need to run `setup` again.
:::

## Install the plugin {#install-plugin}

All files below come from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8).

Choose **one** method below. For either download, also save [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) from the same release so you can verify file hashes before running or extracting.

### Install script (recommended)

The prebuilt plugin needs no Rust, Xcode, or administrator access. In a new empty folder, download [`install.sh`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.sh) without running it:

```sh
curl -fsSL 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.sh' -o install.sh
```

Inspect the script (for example, confirm downloads come from `github.com/biulight/age-plugin-phone` and it leaves `PATH` and your pairing folder untouched), then compare its SHA-256 hash against the unique `install.sh` entry in `SHA256SUMS.txt`. Stop on a mismatch.

```sh
shasum -a 256 install.sh
```

Once verified, run the script. It checks the archive, executable hash, signature, and version before installing to `~/.local/bin/age-plugin-phone`, leaving `PATH` and pairing data unchanged:

```sh
sh ./install.sh
```

Continue to [Add to PATH and verify](#check-path).

<details>
<summary>Optional: customize install directory, version, or verification notes</summary>

- **Custom directory (`AGE_PLUGIN_PHONE_INSTALL_DIR`)**: Set this before running `install.sh` to a user-owned absolute directory without symlinks, outside Cargo (`~/.cargo/bin`) and pairing directories. The script refuses to write into a Cargo-managed bin directory or replace files with unsafe permissions—if prompted, keep your existing copy and choose a separate directory.
- **Specific version (`AGE_PLUGIN_PHONE_VERSION`)**: Defaults to `0.1.0-beta.8`; supports `0.1.0-beta.8` and later in the `0.1.0` series.
- **Checksum scope**: Stop if an entry in `SHA256SUMS.txt` is missing, repeated, or different. The checksum list depends on trusting the official release and cannot by itself authenticate a replacement of the entire release.

</details>

### Manual download

Download [`age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz) into a new folder and check its SHA-256 hash against `SHA256SUMS.txt` before extracting:

```sh
shasum -a 256 age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz
```

Only after a match, extract into a **new** folder named `plugin` and compare the executable hash against the separate `age-plugin-phone` entry in `SHA256SUMS.txt`:

```sh
mkdir -p plugin
tar -xzf age-plugin-phone-0.1.0-beta.8-darwin-arm64.tar.gz -C plugin
shasum -a 256 plugin/age-plugin-phone
```

After verification, move `plugin/age-plugin-phone` into a dedicated user-owned directory on `PATH` (such as `~/.local/bin`, keeping the filename `age-plugin-phone`), then continue to [Add to PATH and verify](#check-path).

:::note Ad-hoc signature and macOS Gatekeeper
The prebuilt plugin has an ad-hoc signature without a Developer ID or Apple notarization. `install.sh` downloads via `curl` without adding a browser quarantine attribute, whereas a browser-downloaded archive may be blocked by Gatekeeper. If macOS blocks the prebuilt plugin, **keep Gatekeeper enabled**, stop using that copy, and use [Build from source](#build-from-source) below instead.
:::

### Add to PATH and verify {#check-path}

1. For the default install location, put `~/.local/bin` first in `PATH` and check whether any older copy or wrapper appears ahead of it (adapt the path if you installed elsewhere):

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
```

To make this persist across new Terminal windows in the default `zsh` shell, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` and reopen Terminal. If you previously installed Beta 7 via Cargo (`~/.cargo/bin`), ensure `~/.local/bin/age-plugin-phone` appears **first**—or run `cargo uninstall age-plugin-phone` to remove only the old executable (your pairing state stays untouched). If you use [**Shine**](../guides/applications.md) or another GUI app, restart it after changing `PATH` and check which copy it invokes (macOS GUI apps may inherit a different `PATH` than Terminal).

2. Test the newly installed file directly by absolute path to confirm both its version (`0.1.0-beta.8`) and hardware capability report (adjust the path if you installed elsewhere):

```sh
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

On an Apple Silicon Mac, `status` prints lines like:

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
The `alpha` label (`common-transport-adb-alpha`) in `status` is historical. This read-only check does not create keys or open the camera, so `unverified_no_key_operation_performed` and `experimental_acceptance_incomplete` are expected. Secure Enclave operations are verified during `setup`. Rely on `age-plugin-phone --version` (`0.1.0-beta.8`) for the CLI version.
:::

<details>
<summary>Command not found or wrong version?</summary>

Re-run `type -a age-plugin-phone` in a fresh Terminal window and confirm no older copy (such as `~/.cargo/bin/age-plugin-phone`) appears ahead of `~/.local/bin/age-plugin-phone`. Keep all pairing data intact. See [Troubleshooting](../troubleshooting.md#plugin-not-found).

</details>

### Build from source {#build-from-source}

<details>
<summary>Build from source (Cargo)</summary>

Cargo installs into `~/.cargo/bin` by default. This route requires Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler:

```sh
xcrun swiftc --version
cargo install age-plugin-phone --version '=0.1.0-beta.8' --locked
```

Make sure `~/.cargo/bin` is on the `PATH` inherited by `age` and reopen Terminal after changing `PATH`.

</details>

## Prepare Android and age

Download [`age-plugin-phone-0.1.0-beta.8-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-android-arm64.apk) (signed Android ARM64 APK) from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8).

Verify the APK before installing by downloading [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) and [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/android-signature-verification.txt) from the same release and comparing both hashes:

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
