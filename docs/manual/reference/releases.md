---
title: "Versions and known limitations"
sidebar_position: 2
---

# Versions and known limitations

This manual covers **0.1.0-beta.4**, published on December 12, 2026 as a limited technical beta for testing with disposable or synthetic data.

## Quick upgrade summary

| Upgrading from | Keep existing pairing? | Action needed |
| --- | --- | --- |
| Beta 3 → Beta 4 | Yes | Verify recovery, update desktop plugin first, then install Android APK in place; no re-encryption needed |
| Beta 1 or Beta 2 → Beta 4 | Check release notes | Verify independent recovery first; upgrade from the exact published Beta 2 APK to Beta 3+ remains unverified |
| Alpha 5 → Beta 4 | Preserved in baseline transition | Update desktop first, then phone in place; if replacing the pairing, decrypt retained `phone` files via recovery and re-encrypt |

## Beta 4

The [Beta 4 release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) includes a signed Android ARM64 APK, a Windows x64 ZIP containing a test-signed executable, checksums and signature verification records. The matching desktop CLI is available on [crates.io](https://crates.io/crates/age-plugin-phone/0.1.0-beta.4).

To open `p256tagv2` files from age 1.4.0 or rage 0.13.0, [verify independent recovery and upgrade both devices](../guides/recovery.md). Keep your existing pairing, public identity stub, P-256 key and tag address. Legacy `p256tag` files remain readable without re-encryption. The default recipient remains `phone`. Hybrid post-quantum tag addresses (`age1tagpq1…`) are unsupported.

## Beta 3

[Beta 3](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3), published on December 9, 2026, was the first release targeting frozen protocol v2, suite 1. It included the signed Android ARM64 APK, private-root test-signed Windows x64 package and verification records. The desktop CLI was also published on crates.io.

The in-place upgrade to Beta 3 was checked with a locally built Beta 2 APK. An upgrade from the exact published Beta 2 APK remains unverified.

Beta 3 supports only legacy `p256tag` for tag addresses. When using age 1.4.0 or rage 0.13.0 with Beta 3, select the default `phone` recipient for new files. See [recipient choices](../guides/recipients.md).

## Compatibility before protocol freeze

Beta 1 and Beta 2 both use protocol v2 and remain limited technical-test releases. Prerelease
versions before protocol freeze do not promise cross-version compatibility, automatic state
migration or downgrade support. A clearly announced breaking update may require updating both
endpoints, re-pairing and recovery-based re-encryption. Read the affected versions, update order
and retained-file consequences in the release notes before upgrading; follow the
[recovery guide](../guides/recovery.md). Sharing the protocol number does not guarantee all features
work with an older phone app.

The wire compatibility commitment starts at `41dd48d`. For the Alpha 5 transition to that baseline, updating the desktop first and then updating the phone in place preserved the pairing. The Alpha 5 phone app rejects newer `p256tag` requests. If you replace the pairing, use independent recovery to open retained phone-format files and encrypt them for the new pairing.

## Beta 2

The [GitHub release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2) provides a signed Android ARM64 APK, a test-signed Windows x64 ZIP, checksums, and signature-verification records. Windows and macOS can install the pinned CLI from crates.io with their platform build prerequisites. There is no external iOS distribution.

Beta 2 fixes continuation past a nonmatching valid v2 phone identity in standard age multi-identity configurations. It does not change protocol v2, recipient encodings, key custody, or the pairing format; upgrading from Beta 1 does not itself require re-pairing. Corrupt state and malformed supported stanzas remain fatal; failure after selection does not switch pairings.

On Beta 2, automatic discovery can fail after the phone reconnects to the network.

## Retained limitations

- Every decryption requires fresh native phone verification. No cached authorization or unattended mode exists.
- The Windows ZIP uses a private test root, not publicly trusted signing. Do not add that root to a system trust store.
- macOS acceptance is restricted to recorded hardware. Other OS versions, Intel/T2, GUI callers, and broader lifecycle/device combinations remain unverified.
- Wi-Fi is foreground-only and experimental. BLE is unavailable. QR/tag physical coverage and broader multi-phone coverage remain incomplete.
- Windows/macOS do not guarantee detection of older valid desktop replay snapshots. Do not restore replay state as recovery.
- Phone/desktop replacement needs independent recovery and re-encryption; a new pairing cannot recover old phone v2 ciphertext. A surviving phone identity may access old tag ciphertext through a newly confirmed pairing; it cannot restore lost keys.
