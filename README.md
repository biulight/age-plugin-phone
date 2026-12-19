# age-plugin-phone

Approve individual [age](https://age-encryption.org/) decryption operations on
your phone with **Lumekey** while keeping the long-term decryption key off
your computer. It works with standard `age` clients and compatible applications without relying on
any third-party service.

> **Limited technical beta (`0.1.0-beta.7`, December 18, 2026):** Use synthetic
> or disposable data only, and always include an independently verified recovery
> recipient when encrypting. Do not use this beta to protect real secrets.

## How it works

1. **Pair once:** Pair your computer (Windows 11 x64 with TPM 2.0, or
   experimental Apple Silicon macOS) with an Android phone that supports
   StrongBox hardware keys.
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
  [Beta 7 release packages (Windows x64 ZIP & Android ARM64 APK)](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7) ·
  [Desktop CLI on crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.7)

**Preparing Beta 8.** The [Beta 8 notes](docs/releases/v0.1.0-beta.8.md)
cover the experimental Apple Silicon tar.gz, Shell installer and upgrade
from Beta 7. Use those instructions only with the matching
published [GitHub Release](https://github.com/biulight/age-plugin-phone/releases).
The repository's `install.ps1` and `install.sh` are build templates.

**Platform boundaries:** Beta 7 provides an unsigned Windows x64 ZIP with an optional installer,
Windows/macOS source installation, and a signed Android ARM64 APK. macOS remains
experimental, iOS has no public distribution, Linux desktop hardware setup is
unsupported, and BLE is not implemented. Published packages do not certify every
hardware combination.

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
