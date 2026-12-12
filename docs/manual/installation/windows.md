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

From the [Beta 4 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4), download the Windows x64 ZIP (`age-plugin-phone-0.1.0-beta.4-windows-x64-beta-test-signed.zip`), its checksum file (`age-plugin-phone-0.1.0-beta.4-windows-SHA256SUMS.txt`), and its signature-verification record (`age-plugin-phone-0.1.0-beta.4-windows-signature-verification.txt`).

Review the signature-verification record and compare the ZIP hash against the checksum file before extracting:

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-windows-x64-beta-test-signed.zip -Algorithm SHA256
```

Extract the ZIP to a folder of your choice and keep the executable named `age-plugin-phone.exe`. Because the executable is signed with a private test root rather than a publicly trusted certificate, Windows does not trust the signature by default. **Do not** import any test certificate into the Windows Trusted Root Certification Authorities store.

Add the extracted folder to the `PATH` inherited by `age` (for example in Windows User Environment Variables, then reopen PowerShell; or for the current PowerShell session only as shown below), and check the installation:

```powershell
$env:Path = '<extracted-folder>;' + $env:Path
age-plugin-phone --version
age-plugin-phone status
```

### Option B: Build from source

Install Rust with the MSVC toolchain and Visual Studio C++ Build Tools with the Windows SDK, then run these commands in PowerShell:

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` changes your default Rust toolchain. Cargo places `age-plugin-phone.exe` in its `bin` directory (`%USERPROFILE%\.cargo\bin`); make sure that directory is on the `PATH` inherited by `age` and reopen the terminal after changing `PATH`.

### Check `status` output

`age-plugin-phone status` is read-only. Before pairing, confirm that its platform lines report `supported`:

```text
windows_alpha_support: supported
windows_client_edition: supported
windows_x64: supported
tpm_2_0: supported
microsoft_platform_crypto_provider: supported
```

:::note Legacy `alpha` labels in Beta 4
Seeing `status: common-transport-adb-alpha`, `windows_alpha_support: supported`, or the `AGE IDENTITY · ALPHA` header inside the phone app is expected in Beta 4 and does not mean you installed the wrong version. Check `age-plugin-phone --version` for `0.1.0-beta.4`.
:::

## Install the phone app and age

Download the signed Android ARM64 APK (`age-plugin-phone-0.1.0-beta.4-android-arm64.apk`), Android checksum file, and signature-verification record from the same [Beta 4 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4). Review the signing record and compare the APK hash against the checksum file before installing:

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk -Algorithm SHA256
```

Install [age](https://github.com/FiloSottile/age#installation) 1.3+ and [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) (`adb`). If you plan to pair over Wi-Fi or QR instead of USB, you can skip the USB steps and follow [Choose a connection](../guides/transports.md).

On your Android phone, enable **Developer options** and turn on **USB debugging**. Connect the phone to your PC over USB and approve the RSA authorization prompt only for this computer. Then verify the tools and device connection:

```powershell
age --version
adb version
adb devices -l
```

Check that your phone appears with status `device`. If it shows `unauthorized`, unlock the phone, accept the USB debugging prompt, and run `adb devices -l` again. Keep the device serial number private.

Install the verified APK on the phone (either transfer it to the phone and install it, or run `adb install -r .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk`). If you already have an older version installed, install over it—if Android reports a signing conflict, stop and do not uninstall the app or clear its data.

Open the phone app (its UI is in English). On first use, tap **Create StrongBox identity** and complete the native biometric/PIN flow. Confirm that the badge at the top right changes to **Ready**.

Continue to [Encrypt and decrypt your first file](../quick-start.md).
