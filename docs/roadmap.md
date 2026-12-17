# Roadmap

[Beta 6](releases/v0.1.0-beta.6.md) shipped on December 16, 2026 as a
limited technical prerelease for synthetic or disposable data. See the
[device results](#shipped-in-beta-6), [current support](manual/support.md)
and [upgrade guide](manual/guides/recovery.md) for what is available today.

## Target scope for v0.1.0

The priority is everyday decryption with Shine on Windows and Lumekey in
the foreground on Android. The plan covers Windows distribution and Android
recovery in `beta.7`, then macOS distribution in `beta.8`. Freeze features
for `rc.1` and add `rc.2` only if fixes need another candidate.

| Platform | Planned support | Distribution |
| --- | --- | --- |
| Windows 11+ x64 with TPM 2.0 | Supported | Unsigned portable ZIP and `install.ps1` |
| Android ARM64 with StrongBox and strong biometrics | Supported on qualified devices | Signed Lumekey APK with the existing signing identity |
| macOS 14+ on Apple Silicon with Secure Enclave | Experimental | Precompiled ARM64 tar.gz and `install.sh` |
| iOS | Internal development testing | No public package |

Keep publishing all four crates and preserve the
[frozen protocol v2 baseline](protocol-v2-freeze-preparation.md).
Use `phone` by default and preserve access to both [tagged formats](#tagged-recipient-compatibility).
Foreground Wi-Fi with broadcast discovery is the primary route. Developer USB
remains an Android developer option. QR pairing and decryption stay experimental,
with the desktop viewfinder off by default. Bonjour stays opt-in for development.

## Beta 7 — Windows distribution and Android recovery

### Release workflow and Windows installer

- Replace Windows test signing with an unsigned portable ZIP. Remove the
  test certificate dependencies and explain possible SmartScreen warnings.
  Public Windows signing is no longer a prerequisite for v0.1.0. Keep
  historical releases intact. Retain APK signing and verify the Android
  signer against the registered certificate on every release.
- Extend candidate validation, packaging and device acceptance to support
  `0.1.0-beta.N`, `0.1.0-rc.N` and `0.1.0`. Publish betas and RCs as
  prereleases. Keep [full CI for the exact commit](crates-io-release.md#workflow-and-trust-boundary),
  separate publication approval and the link between the annotated tag,
  GitHub Release and four crates. Take the desktop archives, APK and their
  verification records from a single build workflow run and attempt.
- Record the commit, version, workflow, run and attempt, artifact and
  executable hashes, Android signer fingerprint and unsigned Windows
  status in `release-evidence.json`. Include installers in the audit.
  Compare uploaded assets with local SHA-256 digests before publishing.
  Evaluate GitHub artifact attestations for independent origin verification.
- Ship `install.ps1` for Windows x64. Default to
  `%LOCALAPPDATA%\Programs\age-plugin-phone`. Test fresh installation,
  upgrade and failed verification against the [installer requirements](#installer-requirements).

### Foreground Wi-Fi and recovery

- **P0 · Replay after restart remains unverified on the signed APK.**
  Wi-Fi loss during verification dismissed the prompt and Shine returned
  no plaintext. After an app process restart, no old prompt appeared and a
  new request succeeded with fresh verification. The device check skipped
  resubmitting the consumed request. JVM tests cover duplicate rejection
  after reopening the store. On hardware, verify that consumption survives
  cancellation, timeout and disconnection. After restart, a previously
  consumed request must be rejected while still within its validity window,
  without another prompt or response. Late callbacks must leave the next
  request untouched.
- Exercise persistent Android socket failures on hardware. JVM tests cover
  withdrawal of readiness and listener rebinding with bounded backoff.
  Only the listener may retry automatically. Keep requests single-use.
- Check long idle periods, foreground transitions, same-network reconnects,
  access point roaming and subnet changes separately. Verify reachability
  from the desktop after recovery.

### Feedback on both devices

- Distinguish delivery timeouts from verification timeouts. Check phone
  messages and retry guidance for each Android transport. Keep failures
  before verification out of the last request result. Only the desktop
  can confirm decryption.
- Check retry instructions with progress off and on. Record the
  [Shine 2.14.2 limitation](#shine-3x-follow-up) separately. Failed
  attempts must leave standard output empty in both modes. A closed
  connection alone cannot establish that the user cancelled.

**Beta 7 acceptance** requires the audited ZIP and installer to pass the
installation checks and the signed APK to pass the restart check. Upgrade
from Beta 6 in place, verify the original identity and pairing, open
retained files and confirm independent recovery. Repeat the Shine checks
for Wi-Fi and Developer USB with the candidate packages.

## Beta 8 — macOS ARM64 distribution and installation

- Build `aarch64-apple-darwin` for macOS 14+ and ship a precompiled
  `.tar.gz` and `install.sh` through the same approval and audit process.
  Default to `~/.local/bin/age-plugin-phone`. Decide the macOS signing and
  notarization policy separately. Check Gatekeeper and runtime dependencies
  on an actual download without Rust or Xcode installed.
- Test fresh setup and switching from a Cargo installation on Apple Silicon.
  Confirm the original pairing and public stub still work. Exercise
  [Secure Enclave key creation, reopening and use](adr/0025-macos-secure-enclave-m0.md)
  with the packaged CLI and Lumekey on Android.
- Verify Wi-Fi pairing and recovery. Check QR camera permissions, scanning
  and cancellation with the viewfinder on and off. Test the packaged CLI
  through `age` and Shine. Open retained files in all three formats and
  verify independent recovery offline.
- Investigate the intermittent macOS replay-store reopen failure in
  `replaced_lock_and_missing_state_cannot_commit`. Lock contention can
  reproduce the symptom. The cause of the [CI failure](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#macos-desktop-replay-store-observation)
  is unknown. On recurrence, record the failing operation and OS error
  without state contents. Verify that consumed responses stay rejected.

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

**Beta 8 acceptance** requires both desktop archives, both installers
and the signed APK to pass their checks before feature freeze. The Mac
package and physical Mac acceptance are required even with experimental support.

## RC 1 — Feature freeze and acceptance

Limit changes to fixes and documentation. Independently review changes
since the protocol freeze affecting pairing, fresh authorization, device
and request binding, durable replay consumption, identity selection,
revocation and cleanup. Include installer integrity and release provenance.

### Device checks

Test each desktop with Android using disposable data and the
[exact candidate packages](release-signing.md#device-checks-by-release-scope).
Both platforms require hardware key custody, fresh native verification
for every unwrap and durable replay protection. Resolve security failures
before release.

| Check | Windows x64 | macOS ARM64 |
| --- | --- | --- |
| Manual and scripted install, fresh pairing, existing pairing after upgrade | Required | Required |
| Foreground Wi-Fi, retained and new `phone`, `p256tag` and `p256tagv2` files | Required | Required |
| Cancellation, timeout, disconnect, restart, replay rejection and fresh retry | Required | Required |
| Independent recovery with the phone offline | Required | Required |
| Shine | Required | Verify the advertised scope |
| Developer USB | Required | Verify the advertised scope |
| QR pairing, decryption and response replay rejection | Experimental checks | Experimental checks |

Check both client pairs (`age` 1.3.1 with `rage` 0.12.1 and `age` 1.4.0 with
`rage` 0.13.0). Record phone-assisted decryption, offline recovery and
caller integration separately. Exercise wrong-phone and multiple-phone
selection, key invalidation, revocation, device replacement and recovery.
Aim to qualify a second StrongBox family. Limit claims to verified devices
if only one family is available.

### Upgrade and support policy

| Starting version | Target for v0.1.0 |
| --- | --- |
| Beta 6 and later prereleases | Verify direct in-place upgrades with the original keys, pairing and public stub. |
| Beta 4 and Beta 5 | Preserve format compatibility. Document the upgrade paths verified on devices. |
| Beta 3 | Preserve the frozen baseline and explain that `p256tagv2` requires Beta 4 or later on both devices. |
| Beta 2 and earlier | Make no automatic migration promise. Document independent recovery and re-encryption. |

Define the supported uses for real secrets and the requirements for
independent recovery. State how long each version receives security fixes,
how to report issues and how deprecations work. Document known limits,
including the [desktop snapshot restore boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary).
Align the README, security policy, crate READMEs, package guides and both
manuals (English and Simplified Chinese) with the verified scope.

## RC 2 — Only if needed

If RC 1 exposes release blockers, fix them, add regression coverage and
repeat the affected checks on the new packages. Add no features or platforms.
Proceed directly to the final candidate if RC 1 passes.

## v0.1.0 — Final release

1. Confirm the version and exact internal dependencies. Run full CI and
   [registry preflight](crates-io-release.md#dispatch-a-preflight) on the
   final protected `main` commit.
2. Build and audit the planned release assets below. Repeat the [device checks](#device-checks)
   and verify the promised [upgrade paths](#upgrade-and-support-policy) on
   these exact packages before publication approval. RC results cannot
   substitute for final package acceptance.
3. Verify the annotated tag, publish a stable GitHub Release and recheck
   remote digests. [Publish and verify all four crates](crates-io-release.md#normal-publication)
   from the same commit, including a fresh install.
4. Test the one-line installs from clean environments using
   `releases/latest/download/install.ps1` and `releases/latest/download/install.sh`.
   Publish both manual locales.

| Planned GitHub Release assets | Files |
| --- | --- |
| Desktop | `age-plugin-phone-0.1.0-windows-x64.zip`, `age-plugin-phone-0.1.0-darwin-arm64.tar.gz` |
| Installers | `install.ps1`, `install.sh` |
| Mobile | `age-plugin-phone-0.1.0-android-arm64.apk`, `android-signature-verification.txt` |
| Integrity and audit | `SHA256SUMS.txt`, `release-evidence.json` |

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
  Expand Apple Silicon and OS coverage before offering full macOS support.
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
visible in the [Beta 7 notes](releases/v0.1.0-beta.7.md). Continue the
other Beta 7 checks without counting missing guidance as a pass.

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
- Verify iOS file protection while locked and QR timeout feedback on hardware.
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
