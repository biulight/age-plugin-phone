# age-plugin-phone

Approve individual [age](https://age-encryption.org/) decryption operations on
your phone while keeping its long-term decryption key off the desktop. Works
through the standard age plugin interface and is independent of Shine.

> **Limited technical beta:** `0.1.0-beta.4` was published on December 12, 2026.
> The [protocol v2 freeze](docs/protocol-v2-freeze-preparation.md) starts at `41dd48d`, after Beta 2.
> Use synthetic or disposable data only, with an
> independently verified recovery recipient. Do not use it to protect real secrets.

## User manual

- [English](https://biulight.github.io/age-plugin-phone/)
- [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/)
- [Support and prerequisites](https://biulight.github.io/age-plugin-phone/support)
- [First encryption and decryption](https://biulight.github.io/age-plugin-phone/quick-start)
- [Upgrade, revocation, and recovery](https://biulight.github.io/age-plugin-phone/guides/recovery)

The beta provides Windows/macOS source installation, a test-signed Windows x64
ZIP, and a signed Android ARM64 APK. macOS remains experimental and iOS remains
an existing development-device cohort, without external distribution. BLE is
not implemented. Published packages do not certify every hardware combination.

Download the [Beta 4 packages](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4)
or install the [desktop CLI from crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4).
Check the [version guide](https://biulight.github.io/age-plugin-phone/reference/releases)
for known limitations.

To open `p256tagv2` files from age 1.4.0 or rage 0.13.0 through the phone,
[upgrade both the desktop plugin and phone app](docs/releases/v0.1.0-beta.4.md).
Keep the existing P-256 key, tag address, public identity stub and pairing.
Older `p256tag` files remain readable. The default recipient is still `phone`.
Hybrid post-quantum tag recipients are unsupported.

Windows ZIPs built from this checkout include the versioned release notes,
[setup instructions](docs/windows-beta-quickstart.md) and [Wi-Fi diagnostics](docs/windows-wifi.md).

## Development and security

- [Development entry points](docs/development.md)
- [Architecture](docs/architecture.md), [protocol](docs/protocol.md), and [threat model](docs/threat-model.md)
- [Security policy](SECURITY.md)
- [Development roadmap](docs/roadmap.md)
- [Documentation maintenance](docs/documentation-maintenance.md)

User manuals are maintained in this repository in English and Simplified Chinese.
The Biulight blog provides the product portal. Internal design and release records
are not part of the published user manual.
