---
title: "Versions and known limitations"
sidebar_position: 2
---

# Versions and known limitations

This manual covers **0.1.0-beta.3**, published on December 9, 2026 for owner testing with disposable or synthetic data.

## Beta 3

The [release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3) provides the signed Android ARM64 APK, private-root test-signed Windows x64 ZIP and verification records. The desktop CLI is also on crates.io. This is the first release targeting frozen protocol v2, suite 1.

Before upgrading from the published Beta 2 APK, verify your independent recovery identity. The in-place upgrade was checked with a locally built Beta 2 APK.

For new files with age 1.4.0 or rage 0.13.0, select the default `phone` recipient. Their `age1tag1…` files use `p256tagv2`, which the published Beta 3 cannot open. For an existing file, use an independent recovery identity included during encryption. Support for the new format requires a later desktop and phone build. Keep the existing tag address and P-256 keys. See [recipient choices](../guides/recipients.md).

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

- Every unwrap requires fresh native phone verification. No cached authorization or unattended mode exists.
- The Windows ZIP uses a private test root, not publicly trusted signing. Do not add that root to a system trust store.
- macOS acceptance is restricted to recorded hardware. Other OS versions, Intel/T2, GUI callers, and broader lifecycle/device combinations remain unverified.
- Wi-Fi is foreground-only and experimental. BLE is unavailable. QR/tag physical coverage and broader multi-phone coverage remain incomplete.
- Windows/macOS do not guarantee detection of older valid desktop replay snapshots. Do not restore replay state as recovery.
- Phone/desktop replacement needs independent recovery and re-encryption; a new pairing cannot recover old phone v2 ciphertext. A surviving phone identity may access old tag ciphertext through a newly confirmed pairing; it cannot restore lost keys.
