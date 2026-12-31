# age-plugin-phone

Approve individual [age](https://age-encryption.org/) decryption operations on
your phone with **Lumekey** while keeping the long-term decryption key off
your computer. It works with standard `age` clients and compatible applications without relying on
any third-party service.

> **Always include an independent recovery key.** Hardware-bound keys cannot be
> exported—encrypt to both your phone recipient and an independently verified
> offline recovery key so you keep access if a device is lost, replaced, or hits
> a compatibility issue. `0.1.0-rc.1` is an independently maintained free
> open-source project provided as-is without a third-party security audit; please
> report device compatibility issues on GitHub.

[Release candidate 0.1.0-rc.1](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)
is available for Windows, macOS and Android. It updates pairing confirmation,
shows how many pairings deleting a phone identity will revoke and improves
QR troubleshooting.

## How it works

1. **Pair once:** Pair your computer with an Android phone that supports
   StrongBox. Use Windows 11 x64 with TPM 2.0 or macOS 14+ with Secure Enclave
   (Apple Silicon or Intel with the Apple T2 Security Chip).
2. **Encrypt offline:** Encrypt files on your computer with `age` even when your
   phone is disconnected.
3. **Approve phone requests.** Each decryption using the phone identity
   requires fresh biometric verification. Only approve requests you started
   on a trusted computer. That computer receives the plaintext.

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
  [RC 1 packages and installers](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1) ·
  [Desktop CLI on crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-rc.1) ·
  [Installation and upgrade notes](docs/releases/v0.1.0-rc.1.md)

RC 1 ships an unsigned Windows x64 ZIP, an Apple Silicon ARM64 tar.gz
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
Update `age-plugin-phone` on all paired computers first, then install the signed APK over the existing app.
Check **Settings → About Lumekey** and the original pairing under **Devices**.
Keep your identity, public stub and pairing to open existing `phone`, `p256tag`
and `p256tagv2` files.

For [foreground Wi-Fi](https://biulight.github.io/age-plugin-phone/guides/transports), keep Lumekey open
with **Wi-Fi auto-listen** enabled. After cancellation, timeout or a lost
connection, wait for **Ready for requests** and retry on the computer.
Each attempt needs fresh verification. Developer USB is an Android developer
option. QR remains experimental with the desktop preview off by default.
Shine 2.14.2 can hide retry guidance for file groups and Hybrid when progress
is off. Check the desktop result and Lumekey's **Last request** before retrying.

The RC 1 Windows ZIP includes the release notes as packaged,
[setup instructions](https://github.com/biulight/age-plugin-phone/blob/v0.1.0-rc.1/docs/windows-beta-quickstart.md)
and [Wi-Fi diagnostics](https://github.com/biulight/age-plugin-phone/blob/v0.1.0-rc.1/docs/windows-wifi.md).

## Security and support

Personal files and secrets require a trusted computer, fresh native verification
for each phone unwrap and independent recovery verified offline. Never rely on a
single pairing as your only recovery path. Windows and macOS cannot reliably
detect restoration of an older valid replay snapshot. Never restore replay files.

The [stable policy](SECURITY.md#stable-policy-from-v010) starts with v0.1.0.
It distinguishes direct upgrades, access to existing ciphertext and security
maintenance. See the [v0.1.0 preparation notes](docs/releases/v0.1.0.md)
for the planned direct upgrade from RC 1. Until publication, use the RC 1
downloads above and keep the current pairing.

## Development and security

- [Development entry points](docs/development.md)
- [Architecture](docs/architecture.md), [protocol](docs/protocol.md), and [threat model](docs/threat-model.md)
- [Protocol v2 freeze notes](docs/protocol-v2-freeze-preparation.md)
- [Security policy](SECURITY.md)
- [Development roadmap](docs/roadmap.md) and [release acceptance](docs/rc-acceptance.md)
- [Documentation maintenance](docs/documentation-maintenance.md)

User manuals are maintained in this repository in English and Simplified Chinese.
The Biulight blog provides the product portal. Internal design and release records
are not part of the published user manual.
