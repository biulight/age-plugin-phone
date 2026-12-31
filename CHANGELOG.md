# Changelog

All notable changes to this project are documented here.

## [0.1.0](docs/releases/v0.1.0.md) — Unreleased

- Prepare the first stable release with the existing RC 1 platform scope,
  frozen protocol v2 suite 1, signing identity and recipient formats.
- Define stable maintenance and deprecation policy. Prioritize the latest
  stable version and assess critical backports individually.
- Document the direct upgrade from RC 1. Verify independent recovery, update
  all paired desktops first, then update the Android app in place.
- Extend offline age and rage interoperability tests and exercise Shine
  success, failure and retry for text, file groups and Hybrid.

## [0.1.0-rc.1](docs/releases/v0.1.0-rc.1.md) — 2026-12-21

- Use native pairing dialogs for Wi-Fi and Developer USB and a full-screen
  QR confirmation page. Android requires the entire QR sequence to fit
  before enabling confirmation. Keep comparing all 64 fingerprint characters.
- Show the public recipient, affected pairing count and recovery
  acknowledgement before identity deletion. Separate pending cleanup
  from a new deletion.
- Distinguish QR scan timeout and invalid fragments from camera failure.
  Direct users to system settings when camera access is denied. Improve
  interrupted pairing feedback and expire idle iOS QR assemblies in internal tests.
- Keep the existing Android signing identity, protocol v2 and all three
  recipient formats. Upgrading in place preserves the original pairing.

[GitHub Release](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)
· [Desktop CLI](https://crates.io/crates/age-plugin-phone/0.1.0-rc.1)

## [0.1.0-beta.8] - 2026-12-19

[Release packages](https://github.com/biulight/age-plugin-phone/actions/runs/50462055323)
and [four crates](https://github.com/biulight/age-plugin-phone/actions/runs/50474816055)
were published from `b510582`.

- Added a macOS 14+ ARM64 tar.gz and `install.sh` for Apple Silicon.
  The installer verifies the archive and plugin before replacement and
  keeps Cargo-managed installations separate.
- Included both desktop packages, both installers and the signed Android
  APK in one release with shared checksums and build evidence.
- Improved macOS replay-store error diagnostics and regression coverage
  for lock contention across processes.

See the [Beta 8 upgrade guide](docs/releases/v0.1.0-beta.8.md) and
[verified scope](docs/roadmap.md#shipped-in-beta-8).

## [0.1.0-beta.7] - 2026-12-18

[Release packages](https://github.com/biulight/age-plugin-phone/actions/runs/50179369634)
and [four crates](https://github.com/biulight/age-plugin-phone/actions/runs/50316247281)
were published from `c41c21a`.

- Replace Windows test signing with an unsigned portable x64 ZIP and a
  versioned PowerShell installer. Publish a common SHA-256 list and build
  record. Keep the Android signing identity.
- Distinguish verification, delivery and signed request deadlines. Check
  the deadline before Android key use and response delivery. Give separate
  retry guidance for Wi-Fi, Developer USB and QR.
- Check the selected USB device and reverse mapping before accepting
  results. Report uncertain cleanup even if connection setup failed.

See the [Beta 7 installation and upgrade instructions](docs/releases/v0.1.0-beta.7.md).

## [0.1.0-beta.6] - 2026-12-16

- Android resumes foreground Wi-Fi discovery after persistent socket errors.
  Lumekey distinguishes verification and delivery timeouts and gives separate
  retry guidance for Wi-Fi, QR and Developer USB.
- Improved small-screen QR rendering and decoding. Response codes close at
  expiry. Windows and macOS have an optional camera viewfinder.
- Windows now requires unused paths for explicit pairing. Windows and macOS
  block cleanup when another pairing in the same private directory shares
  the desktop ID or state files.
- The iOS source build checks the full signed pairing transcript before
  confirmation and explains how to restore local network access.
- Added opt-in Bonjour experiments for development. Broadcast remains the
  default discovery method.
- Published the [signed packages](https://github.com/biulight/age-plugin-phone/actions/runs/49794213125)
  and [four crates](https://github.com/biulight/age-plugin-phone/actions/runs/49838551134)
  from [`61091b4`](https://github.com/biulight/age-plugin-phone/commit/61091b4daf0f0e2e6991655d54ff6a1005763ea2).

See the [Beta 6 upgrade instructions](docs/releases/v0.1.0-beta.6.md).

## [0.1.0-beta.5] - 2026-12-13

- Renamed the mobile app to Lumekey. Added English and Simplified Chinese,
  appearance settings, guided pairing and recovery instructions.
- Separated foreground Wi-Fi readiness from the previous request outcome.
  After a cancellation, timeout or disconnect, start a new request on the
  computer when listening resumes.
- Improved desktop Wi-Fi diagnostics and native dialog cancellation handling.
  Kept the CLI name, mobile identifiers, protocol v2 and recipient formats.
- Published the [signed packages](https://github.com/biulight/age-plugin-phone/actions/runs/49031892268)
  and [four crates](https://github.com/biulight/age-plugin-phone/actions/runs/49034108629)
  from [`8c1689f`](https://github.com/biulight/age-plugin-phone/commit/8c1689fd36abcd18d1efe4c2b8a0b6c835981f45).

See the [Beta 5 upgrade instructions](docs/releases/v0.1.0-beta.5.md).

## [0.1.0-beta.4] - 2026-12-12

- Added support for `p256tagv2` files from age 1.4.0 and rage 0.13.0 on both desktop and phone.
  Existing P-256 keys, addresses, pairings and legacy `p256tag` files remain usable.
- Published the [signed packages](https://github.com/biulight/age-plugin-phone/actions/runs/48968191758)
  and [crates.io packages](https://github.com/biulight/age-plugin-phone/actions/runs/48969883981)
  from the same commit [`7d9e24a`](https://github.com/biulight/age-plugin-phone/commit/7d9e24a15831846c6bd01e6c5dc93f7fb877e3bf).

See the [Beta 4 upgrade instructions](docs/releases/v0.1.0-beta.4.md).

## [0.1.0-beta.3] - 2026-12-09

- Fixed Android foreground Wi-Fi discovery after network restoration. The signed Windows/Android
  pair passed the scoped idle and interrupted-approval recovery cases.
- Shipped the first release targeting frozen protocol v2, suite 1. The iOS source build rejects
  an out-of-range replay capacity while preserving the stored record.

See the [Beta 3 release and exact-package evidence](docs/releases/v0.1.0-beta.3.md).

## [0.1.0-beta.2] - 2026-09-11

Published maintenance release based on Beta 1. Protocol v2, public identity stubs,
pairing state, recipient formats, key custody, and mobile authorization behavior are unchanged.

### Fixed

- Valid nonmatching v2 phone stanzas now return an ordinary identity miss, allowing reference age
  to continue to later configured plugin identities. Malformed stanzas and unavailable or corrupt
  state remain fatal, and a miss does not contact the phone or consume replay state.

See the [release notes](docs/releases/v0.1.0-beta.2.md).

## [0.1.0-beta.1] - 2026-09-11

First limited technical Beta release.

### Added

- Explicit native tagged recipients on desktop, Android and iOS; public-only export
  and encryption without the phone plugin using age 1.3+. Default remains `phone`.
- iOS per-operation authentication deadline closes expired prompts and rejects late
  completion without resetting replay consumption.
- Recorded signed-candidate hardware, mixed-recipient, recovery and Shine 2.0.3
  evidence.
- Alpha/Beta release-channel validation and a limited technical-user
  [closeout plan](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/beta-readiness.md), with Windows/macOS source installation.

See the [release notes](docs/releases/v0.1.0-beta.1.md).

## [0.1.0-alpha.5] - 2026-09-10

Interim experimental release; additional macOS physical acceptance is deferred by the
[user-approved scope decision](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/macos-release-scope-decision.md), not marked passed.

### Added

- Four separately packaged desktop crates with exact internal dependency versions.
- macOS Secure Enclave dual-key custody, protected native storage, managed/explicit
  pairing journals, setup resume and normal/orphan cleanup, delivered through source installation.
- macOS build, archive, state-continuity and native acceptance evidence and recovery guides.

### Fixed

- macOS compact IPv4 netmask parsing, interface-scoped Wi-Fi discovery and response polling.
- Android foreground discovery reception ownership and payload-free discovery diagnostics.

### Scope

- Existing records cover exact earlier candidate artifacts; no new alpha.5 physical pass is claimed.
- Valid desktop replay snapshot restoration remains an explicit Windows/macOS limitation.
- Tagged recipients are the next implementation stage and are not included in this release.

See the [release notes](docs/releases/v0.1.0-alpha.5.md) for platform and artifact boundaries.

## [0.1.0-alpha.4] - 2026-09-07

Fourth test-signed developer prerelease. Exact signed-package owner-only acceptance passed.

### Added

- Experimental iOS 17+ Secure Enclave source implementation with native QR, foreground Wi-Fi,
  fresh Face ID/Touch ID authorization, and Swift protocol tests. No signed iOS artifact or
  physical-device acceptance is included in this Windows/Android candidate.
- Payload-free Windows `wifi-doctor` discovery diagnostics and an inspectable, scoped Windows
  firewall helper, included with the Wi-Fi guide in the Windows ZIP.
- An owner-assisted minimal Windows acceptance script and an alpha.4 exact-package checklist.

### Fixed

- USB and Wi-Fi pairing show loading state and disable duplicate submissions until completion.
- Android Activity-stop cleanup dismisses pending native pairing confirmation and closes USB,
  Wi-Fi, and authentication resources; returning to the foreground permits a fresh operation.
- Wi-Fi pairing UI handoff is guarded against stale completion.

### Validation

- Earlier alpha.3 signed-package and subsequent isolated debug UI/Wi-Fi evidence remain historical.
  They do not certify the alpha.4 package pair.
- The exact alpha.4 Windows/Android pair passed minimum unwrap, manual pairing/discovery,
  alpha.3 in-place upgrade, independent recovery and final cleanup. See the
  [acceptance record](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/windows-acceptance-2026-09-07.md). The complete public-Alpha matrix
  remains deferred; firewall evidence is limited to current-host Inspect and `-WhatIf`.

## [0.1.0-alpha.3] - 2026-09-04

Third test-signed developer prerelease.

### Added

- Added bounded Wi-Fi discovery for an existing paired phone and a one-shot foreground Wi-Fi
  pairing route. Discovery selects only a response authenticated by the paired phone key; before
  pairing it is an unauthenticated delivery hint.

### Changed

- `auto` now makes one deterministic Wi-Fi-first route decision before it creates a pairing or
  unwrap session. Explicit transport hints remain pinned, ambiguity fails closed, and failures
  never fall back in flight.

### Fixed

- Foreground Wi-Fi listeners reliably re-arm after pairing and after completed or failed unwrap
  sessions while the phone remains in the foreground.

## [0.1.0-alpha.2] - 2026-09-03

Second test-signed developer prerelease.

### Added

- Added `setup --json`, a versioned public handoff that reports the created public identity stub
  path and phone recipient for callers such as Shine while keeping interactive pairing on stderr.

### Changed

- Developer USB and Wi-Fi unwraps no longer emit informational `message` callbacks by default. Set
  `AGE_PLUGIN_PHONE_MESSAGES=1` to opt into desktop guidance; QR continues to render its one-time
  request in the terminal because that output is functional. Age clients may still present their
  own progress indicators independently of the plugin.

### Fixed

- Windows managed identity setup now stages and commits its TPM-backed desktop state
  transactionally, failing closed on interrupted or incomplete setup.

## [0.1.0-alpha.1] - 2026-09-03

First test-signed developer prerelease.

### Added

- Phone-held StrongBox P-256 identity with fresh biometric authorization for every unwrap.
- Windows 11 x64 TPM-backed desktop signing and private stanza-selection keys.
- Standard `age` and `rage` recipient/identity plugin integration.
- Developer USB, native QR, and explicit foreground-only Wi-Fi unwrap transports.
- Durable request and response replay protection, paired-desktop revocation, phone identity
  deletion, and crash-safe Windows cleanup.
- Independent recovery-recipient workflows and signed Windows/Android artifact generation.

### Validation

- Exact test-signed artifacts from commit `be1e85e` passed fresh StrongBox identity provisioning,
  full-fingerprint Developer USB pairing, a fresh-biometric Developer USB unwrap, and an
  independent-recovery decrypt of the same synthetic ciphertext.
- The same exact package pair passed an explicit foreground Wi-Fi unwrap, foreground/background
  listener termination and resume, final listener pause, and zero ADB reverse-rule residue.

### Known limitations

- Protocol version 2 is experimental and may change incompatibly.
- Windows artifacts are signed by a private test root and show an untrusted-publisher warning.
- Only one Android StrongBox device family has completed physical validation.
- BLE is unavailable; the designated Windows/Android feasibility run did not complete GATT service
  discovery.
- Foreground Wi-Fi has no discovery, background wake, authenticated route establishment, reconnect,
  or availability guarantee.
- This prerelease is for synthetic or disposable data with a separately verified independent
  recovery recipient. It is not a public-Alpha or production-secret claim.

[Unreleased]: https://github.com/biulight/age-plugin-phone/compare/v0.1.0-beta.8...HEAD
[0.1.0-beta.8]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8
[0.1.0-beta.7]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7
[0.1.0-beta.6]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6
[0.1.0-beta.5]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5
[0.1.0-beta.4]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4
[0.1.0-beta.3]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.3
[0.1.0-beta.2]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.2
[0.1.0-beta.1]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.1
[0.1.0-alpha.5]: https://github.com/biulight/age-plugin-phone/compare/v0.1.0-alpha.4...v0.1.0-alpha.5
[0.1.0-alpha.4]: https://github.com/biulight/age-plugin-phone/compare/v0.1.0-alpha.3...v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/biulight/age-plugin-phone/compare/v0.1.0-alpha.2...v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/biulight/age-plugin-phone/compare/v0.1.0-alpha.1...v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-alpha.1
