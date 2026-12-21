---
title: "Install on macOS"
sidebar_position: 2
---

# Install on macOS

Use macOS 14 or later with Secure Enclave. Choose the installation method for your Mac.

:::tip Upgrading an existing pairing?
If you already have a pairing, follow the [in-place upgrade steps](../guides/recovery.md#upgrade-in-place) before installing. Do not uninstall the phone app or clear its data; you do not need to run `setup` again.
:::

- **Apple Silicon (M series)** — Use the [ARM64 package](#install-plugin) or [build from source](#build-from-source).
- **Intel with the Apple T2 Security Chip** — [Build from source](#build-from-source). RC 1 has no Intel binary and does not support Intel Macs without T2.

See [tested configurations](../support.md) and [known limitations](../reference/releases.md#limits).

## Prebuilt plugin for Apple Silicon {#install-plugin}

Use a native ARM64 terminal for `install.sh`. Both the script and the archive come from the [RC 1 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1).

Choose **one** method below. For either download, also save [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt) from the same release so you can verify file hashes before running or extracting.

### Install script (recommended)

The script installs the prebuilt plugin without administrator access or a local build. In a new empty folder, download [`install.sh`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/install.sh) without running it:

```sh
curl -fsSL 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/install.sh' -o install.sh
```

Inspect the script (for example, confirm downloads come from `github.com/biulight/age-plugin-phone` and it leaves `PATH` and your pairing folder untouched), then compare its SHA-256 hash against the unique `install.sh` entry in `SHA256SUMS.txt` (you can run `grep install.sh SHA256SUMS.txt` or open `SHA256SUMS.txt` directly). Stop on a mismatch.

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
- **Specific version (`AGE_PLUGIN_PHONE_VERSION`)**: Defaults to `0.1.0-rc.1` and supports `0.1.0-beta.8` and later in the `0.1.0` series.
- **Checksum scope**: Stop if an entry in `SHA256SUMS.txt` is missing, repeated, or different. The checksum list depends on trusting the official release and cannot by itself authenticate a replacement of the entire release.

</details>

### Manual download

> Downloading the archive in a web browser attaches a macOS quarantine attribute that typically causes Gatekeeper to block this ad-hoc signed binary. Prefer the **Install script** above (which downloads in Terminal) or [build from source](#build-from-source).

Download [`age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz) into a new folder and check its SHA-256 hash against `SHA256SUMS.txt` before extracting:

```sh
shasum -a 256 age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz
```

Only after a match, extract into a **new** folder named `plugin` and compare the executable hash against the separate `age-plugin-phone` entry in `SHA256SUMS.txt`:

```sh
mkdir -p plugin
tar -xzf age-plugin-phone-0.1.0-rc.1-darwin-arm64.tar.gz -C plugin
shasum -a 256 plugin/age-plugin-phone
```

After verification, move `plugin/age-plugin-phone` into a dedicated user-owned directory on `PATH` (such as `~/.local/bin`, keeping the filename `age-plugin-phone`), then continue to [Add to PATH and verify](#check-path).

:::note Ad-hoc signature and macOS Gatekeeper
The prebuilt plugin has an ad-hoc signature without a Developer ID or Apple notarization. If macOS blocks the plugin, **keep Gatekeeper enabled** and leave the quarantine attribute intact. Stop using that copy and keep your previous installation or [build from source](#build-from-source).
:::

## Build from source {#build-from-source}

Use this method on Intel Macs with T2. It also works on Apple Silicon. Install Rust 1.88+ and Xcode Command Line Tools with the macOS SDK and Swift compiler. Set the deployment target for this build so the Intel executable can load the system Swift runtime.

```sh
xcrun swiftc --version
MACOSX_DEPLOYMENT_TARGET=14.0 cargo install age-plugin-phone --version '=0.1.0-rc.1' --locked
```

## Add to PATH and verify {#check-path}

Run the commands for **one** installation method. Substitute your actual directory if you chose a custom location.

**Apple Silicon package** (default script location)

```sh
export PATH="$HOME/.local/bin:$PATH"
type -a age-plugin-phone
"$HOME/.local/bin/age-plugin-phone" --version
"$HOME/.local/bin/age-plugin-phone" status
```

**Cargo source build** (Intel with T2 or Apple Silicon)

```sh
export PATH="$HOME/.cargo/bin:$PATH"
type -a age-plugin-phone
"$HOME/.cargo/bin/age-plugin-phone" --version
"$HOME/.cargo/bin/age-plugin-phone" status
```

Confirm that `type -a` lists the intended copy first and `--version` reports `age-plugin-phone 0.1.0-rc.1`. Keep prebuilt and Cargo copies in separate directories (if you switched from Cargo to `install.sh` on Apple Silicon, you can run `cargo uninstall age-plugin-phone` to remove only the old executable without deleting pairing state).

The `export PATH` line above applies only to the current Terminal window. To persist it in zsh, append it to `~/.zshrc` (for example, `echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc` for the prebuilt package, or use `$HOME/.cargo/bin` for Cargo) and reopen Terminal. Restart [Shine](../guides/applications.md) or any other caller and check which copy it uses—GUI apps may inherit a different `PATH`.

In `status`, look for `desktop_arch: aarch64` on Apple Silicon or `desktop_arch: x86_64` on Intel. Both should report these fields.

```text
desktop_key_backend: cryptokit_secure_enclave_dual_p256
secure_enclave_usability: unverified_no_key_operation_performed
```

:::note Expected diagnostic labels in `status`
`status` is read-only and creates no keys, so labels such as `macos_support: beta`, `common-transport-adb-alpha`, `macos_setup: implemented_acceptance_incomplete`, `macos_snapshot_rollback_protection: unresolved`, and `unverified_*` are expected in RC 1 and do not mean installation failed. Rely on `age-plugin-phone --version` (`0.1.0-rc.1`) for the installed release. A new pairing tests Secure Enclave during `setup`; for an existing pairing, verify it by decrypting a test file.
:::

If the command is missing, the version is wrong or Swift fails to load, see [Troubleshooting](../troubleshooting.md#plugin-not-found).

## Prepare Android and age

Download [`age-plugin-phone-0.1.0-rc.1-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/age-plugin-phone-0.1.0-rc.1-android-arm64.apk) (signed Android ARM64 APK) from the [RC 1 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1).

Verify the APK before installing by downloading [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/SHA256SUMS.txt) and [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/android-signature-verification.txt) from the same release and comparing both hashes:

```sh
shasum -a 256 age-plugin-phone-0.1.0-rc.1-android-arm64.apk android-signature-verification.txt
```

Confirm `android-signature-verification.txt` reports `release_version: 0.1.0-rc.1` and `signature_verification: passed`. When upgrading, compare `certificate_sha256` against your previous release record; stop if it differs.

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
- **With USB (`adb`)**: Run `adb install -r age-plugin-phone-0.1.0-rc.1-android-arm64.apk`.

If an older version is already installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for `0.1.0-rc.1` and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md#upgrade-in-place).

:::note macOS connection notes
To pair an Android phone over USB on macOS, pass `--transport adb` explicitly—the default `auto` policy tries Wi-Fi discovery first and falls back to QR (not ADB) on macOS. Each decryption still requires phone verification even when ADB is authorized. There is no public iPhone package, and iPhone cannot use ADB.
:::

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
