# age-plugin-phone

Desktop CLI plugin for phone-authorized [age](https://age-encryption.org/)
decryption. Encrypt files offline on your computer and approve each decryption
with fresh biometric verification on your phone, keeping the long-term
decryption key off the desktop.

> **Limited technical beta:** Use disposable or synthetic data only, together
> with an independently verified recovery recipient. Do not use this beta to
> protect real secrets.

## User manual and companion phone app

This crate installs only the **desktop plugin** (`age-plugin-phone`). You also
need the matching **signed Android ARM64 APK** from the
[GitHub Releases page](https://github.com/biulight/age-plugin-phone/releases).

- User manual: [English](https://biulight.github.io/age-plugin-phone/) ·
  [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/)
- Repository, architecture, and security documentation:
  <https://github.com/biulight/age-plugin-phone>

## Platform and build prerequisites

- **Windows:** Windows 11 or later x64 client with TPM 2.0 and Microsoft
  Platform Crypto Provider. Building from source requires Rust 1.88+ (MSVC
  toolchain) and Visual Studio C++ Build Tools with the Windows SDK. From
  Beta 7, you can also use the unsigned Windows x64 ZIP or `install.ps1`
  from the matching GitHub Release. Follow the
  [Windows installation guide](https://biulight.github.io/age-plugin-phone/installation/windows)
  to check SHA-256 against `SHA256SUMS.txt` for the files you use, including
  the extracted EXE. Checksums rely on a trusted Release. Keep SmartScreen enabled.
- **macOS (experimental):** macOS 14+ on Apple Silicon with Secure Enclave.
  For Beta 8, check the matching Release for the ARM64 tar.gz and `install.sh`.
  Verify the archive and inner executable against `SHA256SUMS.txt`. The linker
  ad-hoc signature has no Developer ID or notarization. Keep Gatekeeper enabled.
  Building from
  source requires Rust 1.88+ and Xcode Command Line Tools (`xcrun swiftc`); the
  Swift bridge is bundled in this crate. No mobile build tools or Developer ID
  certificate are needed. Broader macOS hardware/OS combinations remain
  unverified.
- **Other platforms:** No supported hardware-key desktop setup path in this
  beta; no software-key fallback is provided on Windows or macOS.

Windows and macOS do not guarantee detection of older valid desktop replay
snapshots; never restore replay files from an older backup.
