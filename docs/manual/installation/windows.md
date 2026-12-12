---
title: "Install on Windows"
sidebar_position: 1
---

# Install on Windows

Install the desktop CLI and matching Android application, then check capabilities before creating a pairing. Review [support and prerequisites](../support.md) first.

## Install the desktop CLI

Choose either the [Beta 4 Windows x64 ZIP](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) or a source installation. For an existing pairing, follow the [upgrade steps](../guides/recovery.md) before installing.

To build from source, install Rust with the MSVC toolchain and Visual Studio C++ Build Tools with the Windows SDK. Run these commands in PowerShell.

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install age-plugin-phone --version 0.1.0-beta.4 --locked
age-plugin-phone --version
age-plugin-phone status
```

`rustup default` changes your default Rust toolchain. The plugin executable must be on the `PATH` inherited by age. Reopen the terminal after changing `PATH`. `status` is read-only: it must report a supported Windows client, TPM 2.0, and Microsoft Platform Crypto Provider before setup.

If using the Windows ZIP, compare its SHA-256 with the checksum from the same release
and review the signature-verification record before extracting it. Keep the executable
named `age-plugin-phone.exe` and add its directory to the `PATH` used by age. Run
`age-plugin-phone --version` and `age-plugin-phone status` from that environment.
Keep the private test root out of the system trust store.

## Install the phone app and age

Download the signed Android ARM64 APK, Android checksum file and signature verification record from the same Beta 4 release. Review the signing record and compare the following hash with the APK entry in the checksum file before installing.

```powershell
Get-FileHash .\age-plugin-phone-0.1.0-beta.4-android-arm64.apk -Algorithm SHA256
```

Install the verified APK over any existing installation. If Android reports a signing conflict, stop. Do not uninstall the app or clear its data. Keep any existing StrongBox identity. Only on first use, select **Create StrongBox identity** and complete the native flow. Confirm that the app reports an available StrongBox identity.

Install [age](https://github.com/FiloSottile/age#installation) 1.3+. The following steps prepare the USB connection used in the quick start. If your existing pairing uses Wi-Fi or QR, keep using [that connection](../guides/transports.md) after upgrading and skip USB setup.

Install Android SDK platform-tools. Connect the phone over USB, enable USB debugging and authorize only the intended computer. Then check the tools and device status.

```powershell
age --version
adb version
adb devices -l
```

Check that the phone appears as `device`. If it appears as `unauthorized`, confirm the authorization on the phone and check again. Keep the serial number private.

For a first pairing, continue to the [quick start](../quick-start.md). After an upgrade, decrypt a test file with the existing pairing. Then disconnect the phone and open the same file with the independent recovery identity. You do not need to run `setup` again.
