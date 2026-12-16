---
title: "Install on Windows"
sidebar_position: 1
---

# Install on Windows

Install the desktop CLI and the matching Android application, then verify your hardware capabilities before creating a pairing. Review [support and prerequisites](../support.md) first.

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md) before installing. Keep your existing desktop state and phone app data; you do not need to run `setup` again.
:::

## Install the desktop CLI

Most users should use the prebuilt Windows x64 ZIP. Building from source is an alternative if you prefer compiling with Rust.

### Option A: Windows x64 ZIP (recommended)

From the [Beta 6 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6), download:

- [`age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip)
- [`age-plugin-phone-0.1.0-beta.6-windows-SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-SHA256SUMS.txt) (checksums)
- [`age-plugin-phone-0.1.0-beta.6-windows-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-windows-signature-verification.txt) (release signature record)

Check the signature record for `release_version: 0.1.0-beta.6` and `custom_root_chain_validation: Valid`. In PowerShell, change to your download folder (for example `cd ~\Downloads`) and compare the ZIP hash below with the ZIP entry in the checksum file (ignore letter case). Stop before extraction if the values differ.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.6-windows-x64-beta-test-signed.zip -Algorithm SHA256
```

Extract the ZIP to a permanent folder of your choice (for example `C:\Tools\age-plugin-phone`) and keep the executable named `age-plugin-phone.exe`. Change into the extracted folder and compare the EXE hash below with the EXE entry in the checksum file (do not compare it with `Hash of file` in the signature record—that value is an Authenticode digest calculated over different bytes). Run the EXE only if its checksum matches.

```powershell
Get-FileHash .\age-plugin-phone.exe -Algorithm SHA256
```

:::caution Test signature and Windows SmartScreen
Because `age-plugin-phone.exe` is signed with a private test root rather than a publicly trusted certificate, Windows does not recognize the publisher by default and **Windows SmartScreen** may show a warning on first run. Verify the SHA-256 hash against the release checksum first, and **do not** import any test certificate into the Windows Trusted Root Certification Authorities store.
:::

**Add the folder to your user `PATH` (recommended, permanent):**

1. Press **Win**, search for **Edit environment variables for your account**, and open it.
2. Under **User variables**, select **Path** → **Edit** → **New**, and add the extracted folder path.
3. Click **OK** to save, then **open a new PowerShell window** and check the installation:

```powershell
age-plugin-phone --version
age-plugin-phone status
```

If you only want to test in the **current PowerShell window** without editing system settings, prepend the folder temporarily before running those two commands:

```powershell
$env:Path = '<extracted-folder>;' + $env:Path
age-plugin-phone --version
age-plugin-phone status
```

This temporary setting disappears when you close the PowerShell window, and GUI apps such as Shine launched outside this shell will not inherit it. If you use Shine, check the path and version of the `age-plugin-phone.exe` it actually runs.

### Option B: Build from source

Install Rust with the MSVC toolchain and Visual Studio C++ Build Tools with the Windows SDK, then run these commands in PowerShell:

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.6' --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` changes your default Rust toolchain. Cargo places `age-plugin-phone.exe` in `%USERPROFILE%\.cargo\bin`; make sure that directory is on the `PATH` inherited by `age` and reopen the terminal after changing `PATH`.

### Check `status` output

`age-plugin-phone status` is read-only. Before pairing, confirm that its platform lines report `supported`:

```text
status: common-transport-adb-alpha
...
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note Check the CLI version
The `alpha` labels in `status` (`common-transport-adb-alpha`, `windows_alpha_support`) are historical field names. Run `age-plugin-phone --version` and check for `0.1.0-beta.6`.
:::

## Install the phone app and age

From the same [Beta 6 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6), download:

- [`age-plugin-phone-0.1.0-beta.6-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-arm64.apk) (signed Android ARM64 APK; build `1002`)
- [`age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-SHA256SUMS.txt) (checksums)
- [`age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.6/age-plugin-phone-0.1.0-beta.6-android-signature-verification.txt) (signature record)

Check that `release_version` in the signature record is `0.1.0-beta.6`. In your download folder, compare the following hash with the APK entry in the checksum file (ignore letter case). Stop if it differs.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.6-android-arm64.apk -Algorithm SHA256
```

Install [age](https://github.com/FiloSottile/age#installation) 1.3 or later and check `age --version`. For Wi-Fi or QR, transfer the verified APK to your phone and skip the USB steps below. See [Choose a connection](../guides/transports.md).

### Developer USB only

Install [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) for `adb`.

On your Android phone, enable **Developer options** and turn on **USB debugging**. Connect the phone to your PC over USB and approve the RSA authorization prompt only for this computer. Then verify the tools and device connection:

```powershell
adb version
adb devices -l
```

Check that your phone appears with status `device`. If it shows `unauthorized`, unlock the phone, accept the USB debugging prompt, and run `adb devices -l` again. Keep the device serial number private.

### Install Lumekey on Android

Install the verified APK on the phone:

- **Without USB**: Transfer the verified APK to your phone and open it. Android will ask you to allow **"Install unknown apps"** for your file manager or browser—only install the APK whose SHA-256 hash you verified above.
- **With USB (`adb`)**: Run `adb install -r .\age-plugin-phone-0.1.0-beta.6-android-arm64.apk`.

If you already have an older version installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for `0.1.0-beta.6` and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md).

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
