# Roadmap

[RC 1](releases/v0.1.0-rc.1.md) shipped on December 21, 2026.
Include an independent recovery recipient when encrypting and verify
recovery with the phone offline. See
[what shipped](#shipped-in-rc-1), [supported devices](manual/support.md)
and the [upgrade guide](manual/guides/recovery.md).

Features are frozen. Prepare [v0.1.0](#v010--final-release) and settle the
[stable support policy](#upgrade-and-support-policy). Cut [RC 2](#rc-2--only-if-needed)
only if a release blocker requires a corrected candidate.

## Target scope for v0.1.0

The priority is everyday decryption with Shine on Windows and Lumekey in
the foreground on Android. Windows and macOS packages are now available.
Limit work before stable to fixes, regression tests, acceptance and documentation.

| Platform | Planned support | Distribution |
| --- | --- | --- |
| Windows 11+ x64 with TPM 2.0 | Supported | Unsigned portable ZIP and `install.ps1` |
| Android ARM64 with StrongBox and strong biometrics | Supported on qualified devices | Signed Lumekey APK with the existing signing identity |
| macOS 14+ on Apple Silicon | Supported | Precompiled ARM64 tar.gz, `install.sh` or source build |
| macOS 14+ on Intel with the Apple T2 Security Chip | Supported | [Source build only](https://biulight.github.io/age-plugin-phone/installation/macos#build-from-source) |
| iOS | Internal development testing | No public package |

Keep publishing all four crates and preserve the
[frozen protocol v2 baseline](protocol-v2-freeze-preparation.md).
Use `phone` by default and preserve access to both [tagged formats](#tagged-recipient-compatibility).
Foreground Wi-Fi with broadcast discovery is the primary route. Developer USB
remains an Android developer option. QR pairing and decryption stay experimental,
with the desktop viewfinder off by default. Bonjour stays opt-in for development.

<a name="rc-1--feature-freeze-and-acceptance"></a>

## Shipped in RC 1

[GitHub prerelease](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-rc.1)
and [all four crates](https://github.com/biulight/age-plugin-phone/actions/runs/50759956545)
shipped from `9bf87ac`. The [frozen build](https://github.com/biulight/age-plugin-phone/actions/runs/50509542888)
included both desktop packages, their installers and the signed Android APK.
Public digests and a clean CLI install from crates.io on Ubuntu were verified.

Feature work stopped at `b9adb61`. The [independent source review](independent-rc1-review-2026-12-19.md)
and follow-up checks covered changes since protocol freeze. RC 1 updated native
pairing confirmation, identity deletion and QR feedback. The in-place upgrade
from Beta 8 kept the phone identity and original pairings. Windows, Apple
Silicon and Intel T2 opened retained and new files in all three formats and
recovered them independently with the phone offline. Lifecycle checks combined
automated identity selection, revocation and cleanup with pairing and recovery
on hardware.

### Checks carried into RC 1

All eight [acceptance checks](rc-acceptance.md#eight-carried-checks) passed for
RC 1 within the approved scope. Conditional hardware cases remain separate
from the checks performed on these devices.

| Check | RC 1 result |
| --- | --- |
| A1 · macOS distribution | Verified the Apple Silicon archive, installer protections and installed plugin through age and Shine. Tested Intel T2 separately from source. |
| A2 · Secure Enclave | Reopened the original pairings and decrypted after reboot and unlock on both Macs. The Windows TPM checks also passed after reboot. |
| A3 · Windows distribution | Verified the x64 ZIP, installer protections and installed plugin through age and Shine. |
| A4 · Android restart | After cancellation, verification timeout and Wi-Fi loss during verification, the restarted app rejected both replay attempts in each case and accepted a fresh request. |
| A5 · Recovery and feedback | Checked invalid input, cancellation, timeouts, disconnects and fresh retries without restarting. Automation covered callback ordering, delivery deadlines and signed expiry. |
| A6 · Foreground Wi-Fi | Verified separate 30-minute and two-hour idle periods, repeated foreground transitions and same-address reconnection. Automation covered address changes and persistent discovery faults. |
| A7 · Developer USB and Shine | Tested Wi-Fi and USB with direct callers and Shine on Windows and Apple Silicon. The [Shine 2.14.2 retry guidance issue](#shine-3x-follow-up) remains open. |
| A8 · Experimental QR | Both desktop packages passed pairing and decryption with preview off, visible and hidden using the Samsung cover screen. Camera permission recovery, cancellation, expiry, old-response rejection and fresh retry also passed. |

## Requirements for the next candidate

### Installer requirements

Keep versioned manual downloads and per-user installers. Verify the archive
before extraction and the executable before replacement. Preserve the working
copy on failure, leave keys and pairings untouched and verify which executable
age and Shine invoke. Keep version and directory overrides. Reserve `latest`
for stable releases. See [distribution checks](rc-acceptance.md#a1-and-a3-desktop-distribution).

### Device checks

Use the [candidate matrix](rc-acceptance.md#platform-and-upgrade-matrix)
and [release procedure](release-signing.md#device-checks-by-release-scope)
on each new build. Verify Windows x64 and Apple Silicon packages with Android.
Check Intel T2 separately from source with `MACOSX_DEPLOYMENT_TARGET=14.0`.
Require hardware key custody, fresh native verification, replay rejection
and offline recovery. Check `phone` with both client pairs. Check `p256tag`
with age 1.3.1 and rage 0.12.1 and `p256tagv2` with age 1.4.0 and rage 0.13.0.

Follow the [native pairing](rc-acceptance.md#native-pairing-regression)
and [lifecycle checks](rc-acceptance.md#lifecycle-and-selection).
Reuse observations from the same frozen build where applicable. Keep
additional installation environments and destructive drills conditional.
A widespread installation failure or a security failure blocks approval.

### Upgrade and support policy

Through v0.1.0, verify [in-place upgrade](rc-acceptance.md#platform-and-upgrade-matrix)
from the immediately preceding published release only. For the final candidate,
start from RC 1 unless another candidate ships first.
Keep the original identity, pairings and public stubs. Verify retained and new
files across all supported recipient formats and test independent recovery.
These checks make no compatibility commitment for older installations.

RC 1 follows the [public security policy](../SECURITY.md#supported-versions).
For personal files and secrets, use a trusted computer and keep an independent
recovery key separate from both devices. Each use of the phone identity
requires fresh verification. After approval, the computer can read the plaintext.
Keep acceptance samples synthetic so no secrets enter test records.

Before v0.1.0, confirm the supported configurations and document known limits,
including the [desktop snapshot restore boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary).
Keep the README, security policy, crate READMEs, package guides and both
manuals aligned with the verified scope.

The following policy is proposed for stable and still needs a maintainer
decision.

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

Proceed directly to the final candidate unless a release blocker requires
a fix. In that case, add regression coverage and repeat acceptance on the
new RC packages, with additional checks for the affected paths. Add no
features or platforms.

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
- **Upgrade and recovery.** The signed Android APK replaced Beta 7 in place,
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
  Both fresh recovery requests succeeded. The [RC 1 checks](#checks-carried-into-rc-1) later covered Wi-Fi loss.
- **Mac replay storage.** [Workspace and packaged core tests](https://github.com/biulight/age-plugin-phone/actions/runs/50460619429/job/155699164048)
  passed under process contention and lock replacement. The cause of the
  [earlier intermittent failure](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#macos-desktop-replay-store-observation)
  remains unknown. If it recurs, record only the failing operation and OS
  error and verify that consumed responses stay rejected.

## Shipped in Beta 7

The [six release assets](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.7)
and four crates share commit `c41c21a`. The unsigned Windows ZIP and PowerShell
installer passed installation, upgrade and PATH checks. The Android APK
replaced Beta 6 in place. The original pairing opened retained and new files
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

- **Upgrade and recovery.** Installing the Android APK over Beta 5
  preserved the identity and pairing. With the original public stub,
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

### v0.2.0 — Unified automatic transport selection

Use the same `auto` policy on Windows and macOS for pairing and decryption.
[Explicit transport choices](manual/guides/transports.md#automatic-routing-and-manual-overrides)
and route hints continue to take precedence over automatic selection.

1. Prefer foreground Wi-Fi when discovery finds one matching listener.
2. If none responds, check whether ADB is available and exactly one eligible
   Android device is online and authorized. For decryption, confirm that the
   device matches the existing pairing. Skip ADB for iPhone.
3. Offer QR when neither Wi-Fi nor Developer USB is available.

Report the selected route or explain why selection stopped. Stop on discovery
errors or a device mismatch. If multiple devices match, ask the user to choose.
Finish selection before creating a pairing offer or unwrap request. Never
switch routes or silently retry after that point.

Verify upgrades with existing `auto` pairings on both desktop platforms.
Preserve identities, pairings and access to existing ciphertext. Each unwrap
still requires fresh native verification on the phone.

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
visible in the [RC 1 notes](releases/v0.1.0-rc.1.md) and the user manual.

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
