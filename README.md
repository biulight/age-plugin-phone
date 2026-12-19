# age-plugin-phone

Approve individual [age](https://age-encryption.org/) decryption operations on
your phone with **Lumekey** while keeping the long-term decryption key off
your computer. It works with standard `age` clients and compatible applications without relying on
any third-party service.

> **Limited technical beta (`0.1.0-beta.8`, December 19, 2026)** — Use synthetic
> or disposable data only, and always include an independently verified recovery
> recipient when encrypting. Do not use this beta to protect real secrets.

## How it works

1. **Pair once:** Pair your computer with an Android phone that supports
   StrongBox. Use Windows 11 x64 with TPM 2.0 or macOS 14+ with Secure Enclave
   (Apple Silicon or Intel with the Apple T2 Security Chip).
2. **Encrypt offline:** Encrypt files on your computer with `age` even when your
   phone is disconnected.
3. **Approve each decryption:** When decrypting with `age -d -i <identity-stub>`,
   confirm a fresh biometric prompt on your phone. Authorization is never cached.

## User manual and downloads

- **User manual:** [English](https://biulight.github.io/age-plugin-phone/) ·
  [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/)
- **Start here:**
  [Support and prerequisites](https://biulight.github.io/age-plugin-phone/support) ·
  [Install on Windows](https://biulight.github.io/age-plugin-phone/installation/windows) ·
  [Install on macOS](https://biulight.github.io/age-plugin-phone/installation/macos) ·
  [First encryption and decryption](https://biulight.github.io/age-plugin-phone/quick-start)
- **Lifecycle:**
  [Upgrade, revoke, and recover](https://biulight.github.io/age-plugin-phone/guides/recovery) ·
  [Versions and known limitations](https://biulight.github.io/age-plugin-phone/reference/releases)
- **Downloads:**
  [Beta 8 packages and installers](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8) ·
  [Desktop CLI on crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.8) ·
  [Installation and upgrade notes](docs/releases/v0.1.0-beta.8.md)

Beta 8 ships an unsigned Windows x64 ZIP, an Apple Silicon ARM64 tar.gz
and a signed Android ARM64 APK. Use the release's `install.ps1` on Windows
or `install.sh` on Apple Silicon. The repository scripts are build templates.
Verify downloads against the release's `SHA256SUMS.txt`.

On Intel Macs with T2, [build from source](https://biulight.github.io/age-plugin-phone/installation/macos#build-from-source)
with `MACOSX_DEPLOYMENT_TARGET=14.0`. There is no Intel binary in the release.

The Mac binary has an ad-hoc signature without Developer ID or Apple
notarization. Keep Gatekeeper and SmartScreen enabled. See the
[tested configurations and limits](https://biulight.github.io/age-plugin-phone/support).
iOS has no public distribution, Linux desktop hardware setup is unsupported,
and BLE is unavailable.

**Upgrading an existing pairing?** [Verify recovery and update in place](https://biulight.github.io/age-plugin-phone/guides/recovery).
Update `age-plugin-phone` first, then install the signed APK over the existing app.
Check **Settings → About Lumekey** and the original pairing under **Devices**.
Keep your identity, public stub and pairing to open existing `phone`, `p256tag`
and `p256tagv2` files.

For [foreground Wi-Fi](https://biulight.github.io/age-plugin-phone/guides/transports), keep Lumekey open
with **Wi-Fi auto-listen** enabled. After cancellation, timeout or a lost
connection, wait for **Ready for requests** and retry on the computer.
Each attempt needs fresh verification.

Windows ZIPs built from this checkout include the versioned release notes,
[setup instructions](docs/windows-beta-quickstart.md), and
[Wi-Fi diagnostics](docs/windows-wifi.md).

## Development and security

- [Development entry points](docs/development.md)
- [Architecture](docs/architecture.md), [protocol](docs/protocol.md), and [threat model](docs/threat-model.md)
- [Protocol v2 freeze notes](docs/protocol-v2-freeze-preparation.md)
- [Security policy](SECURITY.md)
- [Development roadmap](docs/roadmap.md)
- [Documentation maintenance](docs/documentation-maintenance.md)

User manuals are maintained in this repository in English and Simplified Chinese.
The Biulight blog provides the product portal. Internal design and release records
are not part of the published user manual.
