# Roadmap

[Beta 8](releases/v0.1.0-beta.8.md) shipped on December 19, 2026 for
synthetic or disposable data. It supports in-place upgrades from Beta 3–7.
See [what shipped](#shipped-in-beta-8), [current support](manual/support.md)
and the [upgrade guide](manual/guides/recovery.md).

The [RC 1 candidate inputs](releases/v0.1.0-rc.1.md) are in
[freeze preparation](rc-acceptance.md#decisions-and-owners).
The [independent source review](independent-rc1-review-2026-12-19.md)
and its fixes through `8683187` precede the version change. Reconcile
the remaining delta against protected `main` before signing.
The Beta 8 release waiver applies only to that prerelease.
The [remaining checks](#checks-carried-into-rc-1) are still open.

## Target scope for v0.1.0

The priority is everyday decryption with Shine on Windows and Lumekey in
the foreground on Android. Windows and macOS packages are now available.
Freeze features for `rc.1` and add `rc.2` only if fixes need another candidate.

| Platform | Planned support | Distribution |
| --- | --- | --- |
| Windows 11+ x64 with TPM 2.0 | Supported | Unsigned portable ZIP and `install.ps1` |
| Android ARM64 with StrongBox and strong biometrics | Supported on qualified devices | Signed Lumekey APK with the existing signing identity |
| macOS 14+ on Apple Silicon | Supported | Precompiled ARM64 tar.gz, `install.sh` or source build |
| macOS 14+ on Intel with the Apple T2 Security Chip | Supported | [Source build only](manual/installation/macos.md#build-from-source) |
| iOS | Internal development testing | No public package |

Keep publishing all four crates and preserve the
[frozen protocol v2 baseline](protocol-v2-freeze-preparation.md).
Use `phone` by default and preserve access to both [tagged formats](#tagged-recipient-compatibility).
Foreground Wi-Fi with broadcast discovery is the primary route. Developer USB
remains an Android developer option. QR pairing and decryption stay experimental,
with the desktop viewfinder off by default. Bonjour stays opt-in for development.

## RC 1 — Feature freeze and acceptance

Feature work stops at `b9adb61`. Limit changes to fixes, their regression
tests, acceptance tooling and documentation. Independently review changes
since the protocol freeze affecting pairing, fresh authorization, device
and request binding, durable replay consumption, identity selection,
revocation and cleanup. Include installer integrity and release provenance.
Use the [source review checklist](rc-acceptance.md#source-review) and
[upgrade matrix](rc-acceptance.md#platform-and-upgrade-matrix) before
approving any candidate. Preserve the [upgrade baseline](#upgrade-and-support-policy)
before updating either endpoint.

For RC and stable, follow the [native pairing checks](rc-acceptance.md#native-pairing-regression).
Keep real small-screen QR use and automated whole-sequence sizing. Live
window resizing and folding are optional.

### Checks carried into RC 1

These gaps were waived for Beta 8 only. Keep each open until all required
hardware and automated evidence is verified. Both desktop archives, both
installers, the signed APK and physical Mac acceptance remain required
for feature freeze.
Repeat the [device checks](#device-checks) on the exact RC packages.
Record each [A1–A8 result](rc-acceptance.md#eight-carried-checks) separately.
Missing required equipment or observations block approval.

| Area | Evidence still needed |
| --- | --- |
| macOS distribution | [A1](rc-acceptance.md#a1-and-a3-desktop-distribution) requires the verified ARM64 archive, installer protections and actual use of the installed program through age and Shine. Keep Gatekeeper and quarantine intact. |
| Secure Enclave | After a Mac reboot and unlock, reopen the original pairing and decrypt with the same keys and public stub. Keep this separate from restarting the CLI. |
| Windows distribution | [A3](rc-acceptance.md#a1-and-a3-desktop-distribution) requires the verified x64 ZIP, installer protections and actual use of the installed program through age and Shine. Keep SmartScreen and execution policy intact. |
| Android restart | Complete the [signed APK restart checks](../scripts/g3/android-restart.md), including Wi-Fi loss during verification. For each case require both phone-local rejections before expiry and a successful fresh request. |
| Recovery without restart | [A5](rc-acceptance.md#a5-and-a6-recovery-and-foreground-wi-fi) requires device checks of rejection, cancellation, verification timeout, connection loss and recovery. Require no plaintext on failure and fresh approval on retry. Use deterministic tests for callback ordering, delivery deadlines and signed expiry. |
| Foreground Wi-Fi | [A6](rc-acceptance.md#a6-foreground-wi-fi) requires separate 30-minute and two-hour idle checks, repeated foreground transitions and same-address reconnect on hardware. Verify signed discovery and fresh decryption after recovery. Always test address changes and persistent discovery receive and send faults in automation. Track changed-address reconnect, AP roaming, subnet changes and both fault directions separately as conditional hardware checks. |
| Developer USB and Shine | Check direct caller failures and retries over Wi-Fi and Developer USB. Exercise Shine text, file groups and Hybrid with progress off and on. Preserve output isolation and single-attempt behavior. |
| Experimental QR | Check camera permission denial and recovery, pairing, scanning with the viewfinder off, visible and hidden, cancellation, expiry, response replay rejection and fresh retry. Record frame collection and successful decryption separately. |

Follow the [recovery and feedback procedure](../scripts/p1/README.md#beta-7-recovery-and-feedback).
Only the known missing retry instructions in Shine 2.14.2 remain a
[Shine 3.x follow-up](#shine-3x-follow-up).

### Installer requirements

Both scripts install only the desktop plugin without administrator access.
Keep manual downloads available. Scripts fetched from a versioned GitHub
Release should default to that release, including betas and RCs. Use the
`latest` URLs for the default stable installation once v0.1.0 ships.
Support `AGE_PLUGIN_PHONE_VERSION` and `AGE_PLUGIN_PHONE_INSTALL_DIR`.

- Pin each download and its checksums to one version per install. Verify
  the archive before extraction and the executable before replacing an
  existing copy. Preserve the working installation on failure.
- Test repeated installs, upgrades, custom directories and conflicting
  copies on `PATH`. Report the installed path and version and check which
  copy `age` and Shine actually invoke.
- Leave keys, pairings and replay state untouched. Keep `setup`, installation
  of `age` and ADB, and phone updates separate.

### Device checks

Test the Windows and Apple Silicon builds with Android using disposable data and the
[exact candidate packages](release-signing.md#device-checks-by-release-scope).
Both platforms require hardware key custody, fresh native verification
for every unwrap and durable replay protection. Resolve security failures
before release.

| Check | Windows x64 | macOS ARM64 |
| --- | --- | --- |
| [Manual archive verification and scripted installation](rc-acceptance.md#a1-and-a3-desktop-distribution), fresh pairing, existing pairing after upgrade | Required | Required |
| Foreground Wi-Fi, retained and new `phone`, `p256tag` and `p256tagv2` files | Required | Required |
| Cancellation, timeout, disconnect, restart, replay rejection and fresh retry | Required | Required |
| Independent recovery with the phone offline | Required | Required |
| Shine | Required | Verify the advertised scope |
| Developer USB | Required | Verify the advertised scope |
| QR pairing, decryption and response replay rejection | Experimental checks | Experimental checks |

For RC and stable, additional desktop installation environments are conditional
coverage. Reproduce reported compatibility issues and track fixes. A known
widespread installation failure blocks approval. Repeat the mandatory checks
on each build without requiring a new machine for each environment.

On Intel Macs with T2, build the matching source with `MACOSX_DEPLOYMENT_TARGET=14.0`.
Check startup, Secure Enclave pairing, Wi-Fi decryption and independent recovery
separately from the Apple Silicon package.

Check both client pairs (`age` 1.3.1 with `rage` 0.12.1 and `age` 1.4.0 with
`rage` 0.13.0). Record phone-assisted decryption, offline recovery and
caller integration separately. Follow the [lifecycle and selection checks](rc-acceptance.md#lifecycle-and-selection)
for automated multi-identity, revocation, cleanup and replacement coverage.
Reuse physical pairing and recovery evidence from the same build. Keep
destructive drills and additional hardware conditional. Limit hardware claims
to verified devices.

### Upgrade and support policy

Through v0.1.0, verify [in-place upgrade](rc-acceptance.md#platform-and-upgrade-matrix)
from the immediately preceding published release only, including prereleases.
Keep the original identity, pairings and public stubs. Verify retained and new
files across all supported recipient formats and test independent recovery.
These checks make no compatibility commitment for older installations.

Define the supported uses for real secrets and the requirements for
independent recovery. State how long each version receives security fixes,
how to report issues and how deprecations work. Document known limits,
including the [desktop snapshot restore boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary).
Align the README, security policy, crate READMEs, package guides and both
manuals (English and Simplified Chinese) with the verified scope.

The following policy is proposed for stable and still needs a maintainer
decision. Keep all RC builds limited to disposable data.

- Allow personal secrets only on verified configurations with independent
  recovery tested offline. Exclude unattended decryption and sole-copy
  storage of irreplaceable credentials.
- Maintain the newest patch of the current stable minor series. Offer
  90 days of security fixes for the previous series after the next minor
  release. Use the [private reporting channel](../SECURITY.md#reporting-a-vulnerability).
- Announce normal deprecations at least one minor release and 90 days
  ahead. For urgent safety issues explain the immediate restriction,
  affected releases and recovery path. Preserve access to existing
  ciphertext and document transitions explicitly.

## RC 2 — Only if needed

If RC 1 exposes release blockers, fix them, add regression coverage and
repeat candidate acceptance on the new packages, with additional checks
for the affected paths. Add no features or platforms.
Proceed directly to the final candidate if RC 1 passes.

## v0.1.0 — Final release

1. Confirm the version and exact internal dependencies. Run full CI and
   [registry preflight](crates-io-release.md#dispatch-a-preflight) on the
   final protected `main` commit.
2. Build and audit the planned release assets below. Repeat [A1–A8](rc-acceptance.md#eight-carried-checks)
   against the final source and frozen packages, reassessing conditional coverage.
   Repeat the [device checks](#device-checks) and verify the
   [in-place upgrade](#upgrade-and-support-policy) on those packages before
   publication approval. RC results cannot substitute for final acceptance.
3. Verify the annotated tag, publish a stable GitHub Release and recheck
   remote digests and [versioned downloads](rc-acceptance.md#after-publication).
   [Publish and verify all four crates](crates-io-release.md#normal-publication)
   from the same commit, including a fresh install.
4. Verify that `releases/latest/download/install.ps1` and
   `releases/latest/download/install.sh` deliver the approved stable scripts.
   Publish both manual locales.

| Planned GitHub Release assets | Files |
| --- | --- |
| Desktop | `age-plugin-phone-0.1.0-windows-x64.zip`, `age-plugin-phone-0.1.0-darwin-arm64.tar.gz` |
| Installers | `install.ps1`, `install.sh` |
| Mobile | `age-plugin-phone-0.1.0-android-arm64.apk`, `android-signature-verification.txt` |
| Integrity and audit | `SHA256SUMS.txt`, `release-evidence.json` |

## Shipped in Beta 8

The [GitHub prerelease](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.8)
and [four crates](https://github.com/biulight/age-plugin-phone/actions/runs/50474816055)
share commit [`b510582`](https://github.com/biulight/age-plugin-phone/commit/b510582e3f2ea7b9d2f5da7d6c37ca5399fdaf98).
All eight public downloads matched the [frozen candidate](https://github.com/biulight/age-plugin-phone/actions/runs/50462055323)
byte for byte. All nine checksums matched, including both inner executables.
Fresh Cargo installs on Linux and Apple Silicon each passed 12 independent
recoveries and two expected rejections with age and rage.

- **Desktop distribution.** The new macOS 14+ ARM64 tar.gz for Apple Silicon
  uses a linker ad-hoc signature without Developer ID or notarization.
  `install.sh` defaults to `~/.local/bin/age-plugin-phone`. Both installers
  passed local download mapping tests for installation, upgrade and failure
  handling. The Mac had developer tools installed. During the desktop upgrade,
  age and Shine 2.14.2 text decryption used the verified binaries on both hosts.
- **Upgrade and recovery.** Signed Android build 1004 replaced 1003 in place,
  preserving the phone identity and both original pairings. The Windows PC and
  Apple Silicon Mac each opened four retained and four new files over
  Wi-Fi across all three formats. All 16 reads required separate approvals.
  With the phone disconnected, age and rage each recovered all 16 files using
  only the independent recovery identity.
- **New Apple Silicon pairing.** The packaged CLI created a separate Wi-Fi pairing.
  Two independent CLI processes reopened it and decrypted the same file with
  separate phone approvals. A native hardware test created, reopened and
  used distinct [Secure Enclave signing and selection keys](adr/0025-macos-secure-enclave-m0.md).
- **Intel Mac with T2.** A post-release build from the published crate with
  `MACOSX_DEPLOYMENT_TARGET=14.0` ran on macOS 15.7.7. A new pairing opened
  four files across all three formats in separate processes with fresh
  phone verification over Wi-Fi. Both age and rage recovered each file
  with the phone offline. The default deployment target on this host caused
  a `libswiftCore.dylib` load failure.
- **Android restart.** After cancellation and after verification timeout,
  the restarted app rejected four still-valid duplicate deliveries in total.
  Each rejection was confirmed on the phone with no new prompt or response.
  Both fresh recovery requests succeeded. Wi-Fi loss remains open for RC 1.
- **Mac replay storage.** [Workspace and packaged core tests](https://github.com/biulight/age-plugin-phone/actions/runs/50460619429/job/155699164048)
  passed under process contention and lock replacement. The cause of the
  [earlier intermittent failure](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#macos-desktop-replay-store-observation)
  remains unknown. If it recurs, record only the failing operation and OS
  error and verify that consumed responses stay rejected.

## Shipped in Beta 7

The [six release assets](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)
and four crates share commit `c41c21a`. The unsigned Windows ZIP and PowerShell
installer passed installation, upgrade and PATH checks. Android build 1003
replaced 1002 in place. The original pairing opened retained and new files
in all three formats. Independent recovery passed with age and rage.

On the signed APK, cancellation, verification timeout and Wi-Fi loss each
survived a process restart. Six still-valid duplicate deliveries were rejected
with phone-local confirmation and no new prompt or response. Fresh requests
succeeded. Foreground recovery included same-address reconnects and separate
30-minute and two-hour idle checks. These results apply to that candidate.

Remaining network and feedback cases, Developer USB and dedicated Shine
checks were waived for this release only. Beta 7 lacked hardware evidence for
persistent UDP faults, late callbacks, delivery deadlines, address changes,
roaming and subnet changes. See the current [A5 and A6 requirements](rc-acceptance.md#a5-and-a6-recovery-and-foreground-wi-fi).
Track [Shine 2.14.2 feedback](#shine-3x-follow-up) separately.

## Shipped in Beta 6

The [release packages](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)
were tested together on one Windows 11 x64 PC with TPM 2.0 and one
Samsung SM-F9660 with StrongBox. Testing used synthetic files and an
isolated caller environment with the released Windows executable.

- **Upgrade and recovery.** Installing Android build 1002 over Beta 5
  (1001) preserved the identity and pairing. With the original public stub,
  `age` opened retained and new `phone`, `p256tag` and `p256tagv2` files
  over foreground Wi-Fi. After the upgrade, `age` and `rage` also opened
  the files with an independent recovery key while the phone was offline.
  Phone-assisted decryption with `rage` was outside this check.
- **Shine 2.14.2.** Foreground Wi-Fi recovered after returning to the app
  and reconnecting to the same network. Cancellation, disconnection and
  timeout produced no plaintext. Developer USB distinguished cancellation
  from cable loss on the phone. Each successful retry required fresh
  native verification.
- **Pairing and cleanup.** Two temporary Wi-Fi pairings used full fingerprint
  comparison. Cancelling revocation preserved access. Confirmed revocation
  and exact desktop cleanup removed only the temporary pairings. A one-digit
  fingerprint mismatch blocked cleanup. The original pairing still worked.
  Separate Windows native tests from the release commit covered TPM key
  handling and cleanup. Shared desktop IDs and state paths were tested
  with fixtures.
- **QR decryption.** With the Samsung folded, `age` decrypted `phone` files
  with the Windows viewfinder off, visible and hidden. Cancellation and
  natural expiry produced no plaintext. Fresh requests succeeded after both.
  This check covered an existing pairing on one camera.

## Tagged recipient compatibility

Beta 4 added support for `p256tagv2` from age 1.4.0 and rage 0.13.0 on both
desktop and phone. Future releases must preserve access to these files, legacy
`p256tag` files and files encrypted to paired `phone` recipients.
See the [protocol](protocol.md) and [version guide](manual/reference/releases.md).

## After v0.1.0

### Before expanding support

- Apply the [device checks](release-signing.md#device-checks-by-release-scope)
  to each additional platform, hardware family, caller and transport.
  Expand test coverage across Mac models and macOS versions.
- Extend multiple-phone and lifecycle testing across more StrongBox families.
  Check QR pairing, decryption and response replay on the intended devices.

### QR response scanning on small screens

The [Windows and macOS viewfinder](development.md#desktop-qr-preview)
remains off by default. Repeat the folded-screen checks with other cameras,
screen sizes and desktop callers. Track frame detection, complete response
collection and successful decryption separately. Compare decoders on
[identical images](development.md#desktop-qr-response-comparison).

Keep [earlier camera measurements](qr-response-validation.md),
[MacBook receive-only checks](qr-response-validation.md#receive-only-comparison)
and the [iPhone development test](qr-response-validation.md#end-to-end-iphone-check)
separate from the Beta 6 Windows and Android results.

### Shine 3.x follow-up

Shine 2.14.2 is the final 2.x release. Defer the missing retry guidance
until Shine 3.x development on `next` is complete. Keep the limitation
visible in the [Beta 8 notes](releases/v0.1.0-beta.8.md). Record the
missing guidance separately when running the RC checks.

With progress off, Shine 2.14.2 suppresses the phone plugin's final
instructions for file groups and Hybrid over both Wi-Fi and Developer USB.
The [offline check](../scripts/p1/README.md#beta-7-recovery-and-feedback)
reproduced all four cases with age 1.4.0 on macOS. Direct age and ordinary
Shine text decryption retained the instructions. File export and Hybrid
file groups also reproduced the loss. These checks used synthetic failures.

When 3.x is ready, repeat the matrix against its actual CLI and inspect
how it handles [file diagnostics](https://github.com/biulight/shine/blob/v2.14.2/cli/src/secret/exec.rs#L27-L62),
[file errors](https://github.com/biulight/shine/blob/v2.14.2/cli/src/env/workspace/file_groups.rs#L614-L622)
and [Hybrid key unwrap](https://github.com/biulight/shine/blob/v2.14.2/cli/src/secret/exec.rs#L156-L209).
If the gap persists, preserve recognized retry instructions without
exposing arbitrary backend output, weakening output limits or switching
backends. Verify both transports on Windows before declaring it resolved.

### Platform issues to investigate

- Keep [Bonjour diagnostics and the macOS identity test](bonjour-diagnostics.md) separate from the
  Windows and Android broadcast path. On macOS and iOS, follow up on
  incomplete cold starts, first-run permission handling and live desktop
  route changes. With an existing pairing, the isolated app recovered
  after local network access was restored and after a cancelled unwrap.
  Defer Windows Bonjour integration until independent record confirmation
  is reliable on cold starts.
- The [iPhone follow-up](qr-response-validation.md#iphone-discovery-after-qr)
  did not reproduce the earlier discovery misses. Compare the same device
  and network with a build signed for [UDP broadcast reception](development.md#foreground-wi-fi-on-ios).
  Test both Wi-Fi pairing and paired discovery. If a miss recurs, compare
  broadcast and unicast probes with phone-side receive and send counts.
- Before expanding iOS support, verify file protection while locked, foreground
  scene changes and pairing retry on hardware. After a partial scan, check
  timeout without another frame after the 30-second assembly window, camera
  release and a fresh scan.
- **iOS launch with SDK 27.** The [scene configuration](development.md#mobile-development)
  is now part of the project. An isolated iPhone installation launched after an in-place
  upgrade and used its existing pairing over Wi-Fi. Verify the default bundle on a
  physical device and check iPad scene transitions separately.
  [Original observation](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#iphone-preflight--2026-11-07)

### Embedding in Tauri apps

Lumekey already uses a typed TypeScript interface to `tauri-plugin-phone-identity`.
Extract reusable components when a second host such as Shine Mobile needs them.
Keep key custody, request verification, biometric approval and destructive
confirmations in native code. Treat caller names and desktop labels as untrusted.

### Background delivery and coexistence

- Assess background request reception and notifications separately on Android
  and iOS. Measure delivery reliability and battery use with the phone locked
  and the app in the background. A notification cannot authorize an unwrap.
- Investigate how Lumekey and another host on the same phone could coexist.
  Address Wi-Fi port conflicts, Developer USB launch targeting and identity
  isolation before assuming both apps can receive requests.

### Deferred work

- Revisit standalone native SDKs if a concrete integration requires them.
- Hybrid tagged recipients require a separate design and compatibility decision.
- Evaluate Windows ARM64, Linux desktop key custody and external iOS distribution.
- Consider a dedicated USB transport only if Wi-Fi and BLE leave a required scenario
  uncovered and Android USB debugging prevents adoption. BLE itself requires a native
  design review before implementation.
- Windows and macOS can accept an older valid replay-store snapshot. Evaluate stronger
  freshness guarantees separately from recovery after an ordinary restart.
  See the [restore boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary).
