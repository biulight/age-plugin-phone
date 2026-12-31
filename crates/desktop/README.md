# age-plugin-phone

Desktop CLI plugin for phone-authorized [age](https://age-encryption.org/)
decryption. Encrypt files offline on your computer. Each decryption using
the phone identity requires fresh biometric verification. The private key
stays on your phone. The computer receives the plaintext after approval.

> **Always include an independent recovery key.** Hardware-bound keys cannot be
> exported—encrypt to both your phone recipient and an independently verified
> offline recovery key. `0.1.0` is an independently maintained free
> open-source project provided as-is without a third-party security audit.

## User manual and companion phone app

This crate installs only the **desktop plugin** (`age-plugin-phone`). You also
need the matching **signed Android ARM64 APK** from the
[GitHub Releases page](https://github.com/biulight/age-plugin-phone/releases).
Check the [v0.1.0 release notes](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0)
and the original signing certificate before installing the matching APK.
To upgrade from RC 1, verify independent recovery with the phone offline,
update all paired desktops first, then update the Android app in place.
Keep the original pairing and public stub. Each unwrap needs fresh approval.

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
- **macOS:** macOS 14 or later with Secure Enclave. See the
  [macOS installation guide](https://biulight.github.io/age-plugin-phone/installation/macos).
  - **Apple Silicon** supports source builds and the prebuilt ARM64 tar.gz.
    Use the matching release’s `install.sh` or download the archive manually.
    Verify the archive and inner executable against `SHA256SUMS.txt`. The
    ad-hoc signature has no Developer ID or notarization. Keep Gatekeeper enabled.
  - **Intel Macs with the Apple T2 Security Chip** require a source build.
    Set `MACOSX_DEPLOYMENT_TARGET=14.0` when running `cargo install` so the
    executable can load the system Swift runtime.
  - Source builds require Rust 1.88+ and Xcode Command Line Tools
    (`xcrun swiftc`). The Swift bridge is bundled. No mobile build tools
    or Developer ID certificate are needed.
- Other desktop platforms have no supported hardware-key setup path in 0.1.0.
  Windows and macOS provide no software-key fallback.

Use foreground Wi-Fi for daily decryption. Developer USB is an Android developer
option and QR remains experimental. Keep `phone` as the default recipient.
The plugin also reads `p256tag` and `p256tagv2` with compatible phone versions.

Windows and macOS do not guarantee detection of older valid desktop replay
snapshots; never restore replay files from an older backup.
