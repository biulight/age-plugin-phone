# age-plugin-phone

Approve individual [age](https://age-encryption.org/) decryption operations on
your phone while keeping the long-term decryption key off your computer. It
works with standard `age` clients and compatible applications without relying on
any third-party service.

> **Limited technical beta (`0.1.0-beta.4`, December 12, 2026):** Use synthetic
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
  [Beta 4 release packages (Windows x64 ZIP & Android ARM64 APK)](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) ·
  [Desktop CLI on crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4)

**Platform boundaries:** Beta 4 provides a test-signed Windows x64 ZIP,
Windows/macOS source installation, and a signed Android ARM64 APK. macOS remains
experimental, iOS has no public distribution, Linux desktop hardware setup is
unsupported, and BLE is not implemented. Published packages do not certify every
hardware combination.

**Upgrading from Beta 3?** To open `age1tag1…` files encrypted with age 1.4.0 or
rage 0.13.0 (`p256tagv2`), [upgrade both the desktop plugin and the phone app](docs/releases/v0.1.0-beta.4.md)
in place. Keep your existing pairing, keys, and public identity stub; older
files remain readable without re-encryption. The default recipient remains
`phone`, and hybrid post-quantum tag addresses (`age1tagpq1…`) are unsupported.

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
