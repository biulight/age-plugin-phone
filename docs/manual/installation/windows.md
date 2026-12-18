---
title: "Install on Windows"
sidebar_position: 1
---

# Install on Windows

Install the desktop CLI and the matching Android application, then verify your hardware capabilities before creating a pairing. Review [support and prerequisites](../support.md) first.

:::note Beta 8 packages
Use these instructions only when the [official releases](https://github.com/biulight/age-plugin-phone/releases) list Beta 8 and its downloads. For [Beta 7](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7), follow that release's instructions.
:::

:::tip Upgrading an existing pairing?
If you already paired an earlier beta, follow the [in-place upgrade steps](../guides/recovery.md#upgrade-in-place) before installing. Keep your existing desktop state and phone app data; you do not need to run `setup` again.
:::

## Install the desktop CLI

All files below come from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8).

Choose **one** method below. For either download, save [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) from that same trusted release. Compare each SHA-256 value with the single entry for that filename, ignoring letter case. Stop if an entry is missing, repeated or different. The list cannot authenticate a replacement of the entire release.

### PowerShell installer (recommended) {#powershell-installer}

In a new folder, open Windows PowerShell 5.1 or PowerShell 7 as a standard user. Download the script without running it.

```powershell
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.ps1' -OutFile .\install.ps1
```

Review the saved script and compare its hash with the `install.ps1` entry.

```powershell
Get-FileHash .\install.ps1 -Algorithm SHA256
```

Once verified, close any running plugin and run the script. It checks the archive, EXE and version before installing to `%LOCALAPPDATA%\Programs\age-plugin-phone`. It leaves PATH and pairing data unchanged.

To customize the installation, set `AGE_PLUGIN_PHONE_INSTALL_DIR` to a dedicated absolute local folder outside the configuration directory, without symlinks or junctions. The script defaults to `0.1.0-beta.8` unless you set `AGE_PLUGIN_PHONE_VERSION`.

```powershell
.\install.ps1
```

Continue to [PATH checks](#check-path). If PowerShell policy blocks the script, keep the policy enabled and use the portable ZIP.

### Portable ZIP

Download [`age-plugin-phone-0.1.0-beta.8-windows-x64.zip`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-windows-x64.zip). In its folder, compare the ZIP hash before extracting.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.8-windows-x64.zip -Algorithm SHA256
```

Only after a match, extract to a **new** folder named `plugin`.

```powershell
Expand-Archive -LiteralPath .\age-plugin-phone-0.1.0-beta.8-windows-x64.zip -DestinationPath .\plugin
```

From the same PowerShell window, compare the EXE hash with the separate `age-plugin-phone.exe` entry.

```powershell
Get-FileHash .\plugin\age-plugin-phone.exe -Algorithm SHA256
```

After verification, move the folder to a permanent location such as `C:\Tools\age-plugin-phone`. Keep the filename and the bundled Wi-Fi helpers. Use this location in the [PATH checks](#check-path).

:::note Windows SmartScreen
The EXE is unsigned. SmartScreen may warn about an unknown publisher. Keep Windows protections enabled.
:::

### Add to PATH and verify {#check-path}

1. Add `%LOCALAPPDATA%\Programs\age-plugin-phone` (or your custom install folder) to your user **Path** in **Edit environment variables for your account**, then open a new PowerShell window. If you use **Shine**, restart Shine after changing `PATH`.
2. Check the first result of each lookup before running the plugin.

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone.exe -All
Get-Command age-plugin-phone -All
```

If any result is missing or points to another copy or wrapper, fix PATH first. Use the verified EXE’s absolute path below. Adjust it for a custom directory or portable ZIP.

```powershell
$pluginExe = "$env:LOCALAPPDATA\Programs\age-plugin-phone\age-plugin-phone.exe"
& $pluginExe --version
& $pluginExe status
```

Confirm `--version` prints `age-plugin-phone 0.1.0-beta.8`, and that the read-only `status` check reports `supported` for these platform lines:

```text
status: common-transport-adb-alpha
...
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note Historical `alpha` labels in `status`
The `alpha` labels in `status` (`common-transport-adb-alpha`, `windows_alpha_support`) are historical field names. Rely on `age-plugin-phone --version` (`0.1.0-beta.8`) for the CLI version.
:::

<details>
<summary>Command not found or wrong version?</summary>

To test in the current PowerShell window without editing user environment variables yet, prepend your install folder temporarily:

```powershell
$env:Path = '<plugin-folder>;' + $env:Path
```

Repeat the three lookups above. Keep all pairing data. See [Troubleshooting](../troubleshooting.md#plugin-not-found).

</details>

### Build from source

<details>
<summary>Build from source (Cargo)</summary>

Install Rust with the MSVC toolchain and Visual Studio C++ Build Tools with the Windows SDK, then run:

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.8' --locked
```

`rustup default` changes your default Rust toolchain. Cargo places `age-plugin-phone.exe` in `%USERPROFILE%\.cargo\bin`; make sure that directory is on the `PATH` inherited by `age` and reopen the terminal after changing `PATH`.

</details>

## Install the phone app and age

Download [`age-plugin-phone-0.1.0-beta.8-android-arm64.apk`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/age-plugin-phone-0.1.0-beta.8-android-arm64.apk) (signed Android ARM64 APK, build `1004`) from the [Beta 8 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8).

Download [`SHA256SUMS.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/SHA256SUMS.txt) and [`android-signature-verification.txt`](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/android-signature-verification.txt) from the same release, then compare both hashes (ignoring letter case):

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.8-android-arm64.apk -Algorithm SHA256
Get-FileHash .\android-signature-verification.txt -Algorithm SHA256
```

Confirm `android-signature-verification.txt` reports `release_version: 0.1.0-beta.8`, `version_code: 1004`, and `signature_verification: passed`. When upgrading, compare `certificate_sha256` against your previous release record; stop if it differs.

Install [age](https://github.com/FiloSottile/age#installation) 1.3 or later and check `age --version`. For Wi-Fi or QR, transfer the APK to your phone and skip the USB steps below. See [Choose a connection](../guides/transports.md).

### Developer USB only

Install [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) for `adb`.

On your Android phone, enable **Developer options** and turn on **USB debugging**. Connect the phone to your PC over USB and approve the RSA authorization prompt only for this computer. Then verify the tools and device connection:

```powershell
adb version
adb devices -l
```

Check that your phone appears with status `device`. If it shows `unauthorized`, unlock the phone, accept the USB debugging prompt, and run `adb devices -l` again. Keep the device serial number private.

### Install Lumekey on Android

Install the APK on your phone:

- **Without USB**: Transfer the APK to your phone and open it. Android will ask you to allow **"Install unknown apps"** for your file manager or browser.
- **With USB (`adb`)**: Run `adb install -r .\age-plugin-phone-0.1.0-beta.8-android-arm64.apk`.

If you already have an older version installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for `0.1.0-beta.8` and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md#upgrade-in-place).

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
