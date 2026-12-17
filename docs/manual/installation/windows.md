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

Choose one version on the [official Releases page](https://github.com/biulight/age-plugin-phone/releases). Use the Beta 7 instructions only when `v0.1.0-beta.7` is published. If it is absent, new users can use the [Beta 6 packages](#beta-6) and their own checksums. Never mix files from different releases.

### Beta 7 · PowerShell or portable ZIP {#beta-7}

Download `SHA256SUMS.txt`. It covers the other five downloads and the EXE inside the ZIP. The list does not hash itself. Choose **one** installation method. Compare all 64 digits from `Get-FileHash` with the entry for that exact filename, ignoring letter case. Stop if an entry is missing or differs. `release-evidence.json` records the commit, build run, attempt, hashes and Android signer.

:::caution Unsigned Windows executable
SmartScreen may warn. Leave Windows protections enabled. Matching SHA-256 values check file integrity against the trusted Release. Someone who can replace all the downloads could also replace the checksums. The installer cannot authenticate itself.
:::

**PowerShell installer.** In the folder containing the checksum list, save the script for this version using Windows PowerShell 5.1 or PowerShell 7 as a standard user.

```powershell
Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.7/install.ps1' -OutFile .\install.ps1
Get-FileHash .\install.ps1 -Algorithm SHA256
```

Inspect the script and verify its hash before running it. Close running plugin instances. The default is `%LOCALAPPDATA%\Programs\age-plugin-phone`. To change it, set `AGE_PLUGIN_PHONE_INSTALL_DIR` to a dedicated, writable absolute drive path without junctions or symbolic links. Keep it outside your default and custom configuration directories. Leave the existing pairing in place.

```powershell
$env:AGE_PLUGIN_PHONE_VERSION = '0.1.0-beta.7'
.\install.ps1
```

The script checks the ZIP, extracted EXE and version before replacing the plugin. It installs only the EXE and leaves PATH unchanged. If script execution is blocked, use the ZIP. If replacement fails, keep any reported backup and check the previous executable before retrying.

**Portable ZIP.** Download `age-plugin-phone-0.1.0-beta.7-windows-x64.zip` and verify it before extraction.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-windows-x64.zip -Algorithm SHA256
```

Extract into a dedicated directory. From that directory, verify the EXE against its **own** entry before running it. Keep the helpers if you need the Wi-Fi firewall guide.

```powershell
Get-FileHash .\age-plugin-phone.exe -Algorithm SHA256
```

Continue with [PATH](#check-path) and the matching Android package. Skip the Beta 6 downloads.

### Beta 6 · Test-signed ZIP {#beta-6}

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

### Check PATH for either version {#check-path}

Add the plugin directory to your user **Path** in **Edit environment variables for your account**, then open a new PowerShell window. For a temporary check in this window only, replace `<plugin-folder>` with the verified installation directory and run:

```powershell
$env:Path = '<plugin-folder>;' + $env:Path
```

**First check what would run.** Look at the first result of each lookup, including the command without `.exe`. A wrapper, alias or older Cargo installation can take precedence.

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone.exe -All
Get-Command age-plugin-phone -All
```

**Stop if any first result is missing or does not point to the verified EXE.** Resolve conflicts in user, system or application paths and check again in a new shell. Do not delete pairing data. Only after checking the paths, run the verified file directly. The example uses the installer's default directory. For a portable or custom installation, change the first line to use your verified absolute path, for example `$pluginExe = 'C:\Tools\age-plugin-phone\age-plugin-phone.exe'`.

```powershell
$pluginExe = Join-Path $env:LOCALAPPDATA 'Programs\age-plugin-phone\age-plugin-phone.exe'
& $pluginExe --version
& $pluginExe status
```

Confirm the selected version and hardware support before continuing. Restart Shine after persistent PATH changes. Apps launched outside this shell do not inherit temporary changes. [Check the actual process in both age and Shine](../guides/applications.md).

### Build from source (Beta 6 example)

Install Rust with the MSVC toolchain and Visual Studio C++ Build Tools with the Windows SDK, then run these commands in PowerShell:

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version '=0.1.0-beta.6' --locked
```

`rustup default` changes your default Rust toolchain. Cargo places `age-plugin-phone.exe` in `%USERPROFILE%\.cargo\bin`; make sure that directory is on the `PATH` inherited by `age` and reopen the terminal after changing `PATH`.

Repeat the [PATH checks](#check-path) using the absolute path of the Cargo binary. For Beta 7, substitute `=0.1.0-beta.7` only after that exact version is available on crates.io.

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
The `alpha` labels in `status` (`common-transport-adb-alpha`, `windows_alpha_support`) are historical field names. Check the verified executable’s `--version` output for `0.1.0-beta.7` (for Beta 6, expect `0.1.0-beta.6`).
:::

## Install the phone app and age

**Beta 7.** Download the signed APK and `android-signature-verification.txt` from the same Release. Check both against `SHA256SUMS.txt`. Verify `release_version` is `0.1.0-beta.7`, `version_code` is `1003` and `signature_verification` is `passed`. On upgrade, compare `certificate_sha256` with the trusted record for the installed version. Stop if it differs.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk -Algorithm SHA256
Get-FileHash .\android-signature-verification.txt -Algorithm SHA256
```

**Beta 6 only.** From the same [Beta 6 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6), download:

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
- **With USB (`adb`)**: Run `adb install -r .\age-plugin-phone-0.1.0-beta.7-android-arm64.apk` (for Beta 6 use `age-plugin-phone-0.1.0-beta.6-android-arm64.apk`).

If you already have an older version installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open **Lumekey**. Tap the globe icon on the welcome screen to choose English, Simplified Chinese, or the system language (you can change this later in **Settings → Language**).

- **First installation**: Set a screen lock and enroll strong biometrics in Android settings. Tap **Get started → Create identity**. When you see **Identity created**, tap **Add computer**.
- **Upgrade**: Check **Settings → About Lumekey** for the selected version and **Devices** for your computer. If Lumekey asks you to create a new identity, stop and preserve the app data. If the pairing is present, skip setup and test the existing pairing as described in the [upgrade guide](../guides/recovery.md).

For a new pairing, continue to [Encrypt and decrypt your first file](../quick-start.md).
