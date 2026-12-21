# RC and final acceptance

**Freeze preparation only.** Apply all eight [carried checks](roadmap.md#checks-carried-into-rc-1)
to each RC and final candidate. [Beta 8](roadmap.md#shipped-in-beta-8) shipped at `b510582`.
The support update at `be11146` and native pairing changes at `b9adb61`
followed that tag. Neither is covered by the Beta 8 device results.
No Beta waiver carries forward.

## Decisions and owners

| Decision | Who verifies it | Required evidence |
| --- | --- | --- |
| Stop feature work | Maintainer | Fixes, regression tests, acceptance tooling and documentation only. Keep the [target scope](roadmap.md#target-scope-for-v010). No new platforms, routes or protocol capabilities. |
| Assemble a candidate | Independent reviewer and release operator | Complete the [source review](#source-review), resolve blockers and recheck fixes. Prepare matching versions and exact internal dependencies, a new Android build number, versioned notes and package guides. Follow the [protected build procedure](release-signing.md#candidate-dispatch-device-checks-and-publication) through assembly only. |
| Confirm feature freeze and approve RC publication | Device owners, independent evidence reviewer and publication approver | Match the frozen inventory, both archives, both installers and signed APK. Complete physical Mac, upgrade, lifecycle and A1–A8 checks on that build. Reconcile every required observation before approving promotion. RC stays a prerelease. |
| Approve v0.1.0 | Maintainer and publication approver | Resolve RC blockers. Confirm supported devices and uses, independent recovery, security maintenance, reporting and deprecation policy. Repeat **all** build, review of changes, device and in-place upgrade checks using the final commit and final packages. Only stable may become latest. |

After each public promotion complete the [public download and registry checks](#after-publication).
Keep Beta and RC use limited to disposable or synthetic data with independent recovery.
The freeze does not authorize production use. Before stable publication, document the
[desktop snapshot restore limit](threat-model.md#desktop-replay-persistence-and-restore-boundary)
and align SECURITY, README, crate READMEs and package guides with verified claims.
Review proposed changes for both manual locales separately. Keep the public
pin and manuals unchanged until the [post-publication checks](#after-publication) pass.

## Source review

The [preparation review](independent-rc1-review-2026-12-19.md) records
the implementation baseline and follow-up. Review any subsequent changes
through the protected release commit before signing.

An independent reviewer records the full target SHA, changed paths, affected callers,
tests and observations, exclusions and disposition of each finding. Compare the
[frozen v2 implementation](protocol-v2-freeze-preparation.md) at
`41dd48d79bd7497f72ac1e7e3d63ffe97d4462d1` through the proposed source.
Check the accepted specification and eleven fixtures against the freeze manifest.
Review the additive tag revision separately. Then inspect the delta since Beta 8,
including fixes made during review. Reconcile the reviewed tree with protected
`main` before signing. Earlier review, CI or this plan cannot sign off a new tree.

Before assembly, review the implementation, run automated regressions and
identify the outstanding owner checks in each row. After assembly, complete
those checks on the frozen packages, including Android pairing. Combine them
with the [lifecycle evidence](#lifecycle-and-selection) before approving promotion.
Keep these two decisions separate.

| ID | Review boundary | Required regression evidence |
| --- | --- | --- |
| R1 | Desktop pairing and native Android/iOS confirmation | Verify both signed messages, offer and full transcript before confirmation. Reject mismatch, duplicate commit, stale session, timeout and failed persistence. Run the UI checks below. |
| R2 | Hardware custody and fresh authorization | Separate non-exportable roles. Each unwrap requires its own StrongBox agreement and matching native biometric operation or fresh iOS LAContext. No reuse after lifecycle loss or fallback to software. |
| R3 | Core and native envelope processing | Enforce version, suite, canonical structure, paired device and identity, request digest, nonce, one-time session, signature and expiry. Reject wrong-device, malformed and late responses. |
| R4 | Native stores, desktop replay and platform storage | Consume durably before phone verification and before desktop key release. Cancellation and failure retain consumption. Test reopen, missing/corrupt/full state, contention, replacement failure and clock uncertainty. Never initialize uncertain state as empty. |
| R5 | Desktop identity selection and recipient parsers | At identity-v1 ignore unknown stanzas, reject malformed supported ones before private work. Check ordered misses, ambiguous tags, duplicate pairings, tag precedence and no second private attempt after selection. |
| R6 | Hardware roles, revocation, setup and cleanup journals | Verify resource ownership, exact target, interrupted cleanup, shared paths and unaffected peers. Exercise the [lifecycle cases](#lifecycle-and-selection). |
| R7 | Wi-Fi, Developer USB, QR and feedback | A route never authorizes unwrap. Check a single selected session, bounded deadlines, operation ownership, cancellation, resource release and no fallback after sending. |
| R8 | Installers, packaging and publication | Check version pinning, failure preservation, script rendering, signer continuity, protected jobs, CI and preflight attempts, artifact provenance, promotion and registry recovery. |

### Native pairing regression

For each RC and final build, combine owner observations on the signed Android
package with isolated tests of the matching sources. Reuse evidence from the
same candidate across checks. Only native controls can confirm. The WebView
may suggest a theme. Treat desktop names as untrusted hints.

- **Signed Android.** Check Wi-Fi pairing and retry. Open the Developer USB
  confirmation dialog and cancel or let it expire. Check full-screen QR pairing
  and decryption on a narrow screen. Compare all 64 hex digits on both
  devices before confirming either end. Cancel on any discrepancy.
  Check that back, backgrounding,
  lock and timeout leave no new pairing or reusable confirmation. Cover both
  languages and themes, long names and large text across representative cases.
- **Isolated regression.** Record actual runs of the TS bridge and presentation
  tests, Android `PairingViewsDeviceTest` and iOS `PairingConfirmationTests`.
  Check grouped digits, mismatch, the five-minute deadline, late and duplicate
  taps, dismissal and stale callbacks. An interrupted attempt cannot commit or
  replace another session. Test whole-sequence QR sizing in automation.
  When only the last frame fits, disable confirmation, allow cancellation and
  restore confirmation when all frames fit. Live resizing and folding are
  optional. Record only what ran.
- **Internal iOS.** Keep UIKit coverage of interrupted presentation, full-screen
  cover, single completion and retry without dismissing the replacement.
  Keep Swift Core coverage of partial QR expiry without another frame and
  reset. Track physical scene changes, scanner timeout, camera release and
  rescan before expanding iOS support. These hardware checks do not gate
  Android and desktop releases.

Block on missing required evidence, broken pairing or any violation of the
confirmation or persistence rules. Track other presentation issues with
reproduction steps. Do not count optional observations as completed by automation.

## Candidate and evidence

Use a clean checkout. Verify protected main, one full successful CI attempt and
the most recent matching [first-attempt registry preflight](crates-io-release.md#dispatch-a-preflight).
Check the new Android versionCode against **all** prior signed builds, including
acceptance-only builds. Verify separate signing and promotion approvals.
Use `acceptance_only=false`. Download the intact frozen Actions ZIP by ID and
compare its digest and the evidence digest with the trusted assembly summary.

Substitute the exact version without the leading `v` for `V` (initially
`0.1.0-rc.1`). Require exactly these eight files for each candidate.

- `age-plugin-phone-V-windows-x64.zip`, `age-plugin-phone-V-darwin-arm64.tar.gz`,
  `install.ps1` and `install.sh`.
- `age-plugin-phone-V-android-arm64.apk` and `android-signature-verification.txt`.
- `release-evidence.json` (schema 2) and `SHA256SUMS.txt` with exactly nine
  entries covering the other seven assets and both inner executables.

Verify the [build records](../scripts/release/README.md#freeze-and-verify),
source IDs, sizes and hashes. Inspect both archives before use. Verify the
non-debug ARM64 APK with apksigner, package ID, version, build and single
certificate against the pin and installed signer. A receipt alone is insufficient.

Keep one private record per candidate with full SHA, CI and build runs and attempts,
source and frozen IDs, outer and evidence SHA-256, payload and inner hashes,
APK signer and installed build. Keep promotion retries distinct from the build attempt.
For each case record its ID, anonymous host and phone, OS, client and version,
route, sample, start and duration, expected result, tool outcome, owner observation
and review decision. Keep failed runs. Never record keys, plaintext, protocol or
QR contents, recovery material, private paths, device serials or raw diagnostics.

| Result | Meaning |
| --- | --- |
| PASS | All required machine checks and owner observations match this candidate. |
| FAIL | An observed result violates a requirement. Stop and investigate. |
| BLOCKED | Equipment, valid timing, direct upgrade source or reliable observation is missing. Keep open. |
| N/A | Outside the declared scope, with reason, such as an Intel prebuilt installer. |

A missing, failed or blocked required row prevents approval. Keep optional coverage
separate and limit claims to verified devices. Never combine attempts or use an
Android-only build. A rebuild restarts acceptance. A publish-only retry may retain
evidence for identical frozen bytes under the [interrupted publication rules](release-signing.md#interrupted-publication).

## Platform and upgrade matrix

Use the same signed Android ARM64 candidate with StrongBox and strong biometrics.
Reserve test devices and old installations **before** updating either endpoint.

| Host | Install and custody | Required scope |
| --- | --- | --- |
| Windows 11+ x64 | Unsigned ZIP, install.ps1, TPM 2.0 and Microsoft Platform Crypto Provider | Fresh pairing, upgrades, all sample rows, Wi-Fi, restart driver, direct callers, Shine, Developer USB and experimental QR. |
| Apple Silicon macOS 14+ | ARM64 tar.gz, install.sh and separate source check, Secure Enclave | Fresh pairing, upgrades, all sample rows, Wi-Fi, reboot, failure and replay checks, experimental QR. Run Shine and Developer USB for the advertised scope. Plan the full caller matrix. |
| Intel T2 macOS 14+ | Matching locked source only with `MACOSX_DEPLOYMENT_TARGET=14.0` | Record toolchain, x86_64 binary digest, startup, Secure Enclave pairing and reopen, Wi-Fi reads across formats and independent recovery. Check retained pairings during the upgrade. Keep results separate from ARM64. |

For each RC and the final v0.1.0 candidate, require one in-place upgrade
origin per host. Use the immediately preceding published release, including
prereleases. Exclude drafts, unpromoted candidates and acceptance-only builds.
Record the source version and installed build before changing either endpoint.
For RC 1 this is Beta 8 (Android 1004) to RC 1 (1005). For final, repeat
the sequence with the last published release and the exact final packages.
Do not reserve older starting states or infer support for older upgrade paths
from retained files. Keep all recipient formats and recovery checks below.

### Samples and order

Prepare a distinct retained and new sample per row and host.
Record the writer and version. Exercise both writers for interoperability.
Use unarmored synthetic files with exactly one phone-related stanza and one
independent classic X25519 recovery recipient. Keep the recovery key separate
from both endpoints' hardware and all reports. Check [stanza and digest](../scripts/p1/README.md#upgrade-samples)
before each read. Never regenerate a retained sample or mix phone and tag in it.

| Row | age / rage | Required stanza |
| --- | --- | --- |
| P13 | 1.3.1 / 0.12.1 | `phone-p256-v2` |
| P14 | 1.4.0 / 0.13.0 | `phone-p256-v2` |
| T1 | 1.3.1 / 0.12.1 | `p256tag` |
| T2 | 1.4.0 / 0.13.0 | `p256tagv2` |

1. On each original pairing record the identity and device list match, privately
   compare the full fingerprint and record stub, ciphertext and original digests.
   Read retained samples with the phone and independently offline. Stop on failure.
2. Upgrade each desktop first. Skip setup. Check version, status, unchanged stub,
   live age and Shine image paths and hashes. Read retained files with the old
   phone app before updating a phone shared by the desktops.
3. Update Android in place with the verified APK. Check the installed bytes,
   About version, original identity, devices, full fingerprints and unchanged stubs.
   Stop on signer conflict or identity change. Never downgrade, uninstall, clear
   data, restore replay snapshots or re-pair to pass an upgrade.
4. Create the new samples. For every retained and new file record age and rage
   phone-assisted reads separately with only the original stub and fresh native
   verification each time. Disconnect the phone and run each client again with
   only the independent recovery identity. Use new output paths and require
   successful exit and byte equality. Offline recovery cannot establish phone
   support. Record actual caller integration separately.
5. Use separate disposable pairings for fresh setup and any physical lifecycle
   drills. Keep the original upgrade control intact throughout.

### Lifecycle and selection

For each RC and final build, combine the following automated evidence with
existing hardware observations from the same candidate. Keep the
[lifecycle invariants](adr/0017-lifecycle-and-recovery.md#invariants) in force.

**Selection.** Use distinct test identities for wrong-phone and multi-phone
checks. A second pairing to the same phone key also matches its tag. An ordinary
miss must not prompt. After a miss, only a matching identity may prompt.
For paired v2 stanzas in one identity-v1 invocation, a valid match among
opened identities still works if another locator is unavailable. Without
a match, report the state error instead of an ordinary miss. A client that
invokes the plugin separately for each identity can stop at that first error.
Once selected, cancellation or failure must end the attempt. Test distinct-key
ambiguity and same-key ordering separately.

**Revocation and deletion.** Use native store and desktop journal tests to
verify denial after revocation, rejection of pending or unusable state, exact
fingerprint matching, interrupted cleanup and preservation of unrelated
pairings. Check both languages for the full recipient, affected count,
retained ciphertext warning and explicit recovery acknowledgement. An
unreadable list cannot imply zero pairings. Cancelling or backgrounding pending
cleanup must leave it pending.
Run [M1](../scripts/p1/README.md#offline-lifecycle-checks) against the candidate
callbacks. Cancellation, dismissal, backgrounding and stale actions must not
commit. Recheck the deletion target and require a fresh native confirmation
for each destructive operation. Repeated clicks must commit at most once.

**Recovery.** Reuse real pairing, hardware reopen, fresh authorization and
offline recovery from the upgrade and hardware checks. Run
[M2](../scripts/p1/README.md#offline-lifecycle-checks) once with the frozen
plugin and synthetic pairs. Recover a paired v2 file independently, encrypt
to the replacement pair and recovery recipient, and verify both reads.
Reject cross-pair use and require zero output on failed recovery without the
recovery stanza. A new pairing with the same surviving phone key can still
read old tag files. Revocation does not erase past data.

**Conditional hardware coverage.** When a reported failure, native change or
support expansion raises a hardware-specific question, run only the relevant
drill. Examples include a second phone, real revocation or cleanup, identity
deletion, key invalidation, reinstallation and physical replacement.
Use disposable targets and separate
owner confirmation. Preserve all upgrade controls. Record skipped cases and
limit claims to tested hardware. Missing required evidence or a known failure
of selection, consent, isolation or recovery blocks approval.

## Eight carried checks

Keep subcases separate and use synthetic data. Historical results below guide
retesting and confer no pass. When equipment for a required check is missing,
mark that row BLOCKED and continue independent work.

### A1 and A3. Desktop distribution

For each RC and final build, decide A1 (Apple Silicon) and A3 (Windows x64)
separately. Require all three checks below for each package.

1. **Distribution integrity.** Verify the [frozen inventory](#candidate-and-evidence),
   including both scripts rendered from the candidate commit. Check the manual
   archive layout, version, architecture and inner program digest. Verify the
   ARM64 deployment target, runtime dependencies and linker ad-hoc signature
   (no Developer ID or notarization), or the unsigned Windows x64 PE. Keep
   Intel T2 source checks separate.
2. **Installer protections.** Require the candidate commit's
   [offline installer tests](../scripts/release/README.md#freeze-and-verify).
   Cover fresh install, repeat, upgrade, version and directory overrides, PATH
   conflicts including Cargo or wrappers, bad or duplicate checksums,
   failed or interrupted downloads and failed replacement. Check the archive before
   extraction and the program before replacement. Preserve the working copy
   on failure. Leave PATH, configuration, pairings, keys and replay state
   untouched. Use isolated fixtures for failure cases.
3. **Installed program.** Exercise the unchanged frozen installer with the
   matching archive and checksums on the target platform. Local download
   mapping is valid. Record installation and version, then the actual plugin
   path match, digest and successful output through age and Shine separately.
   Reuse verified upgrade and caller records for those same bytes. A shell
   lookup or source build alone cannot establish this result.

**Conditional compatibility coverage.** For both RC and stable, use additional
machines and interactive sessions when investigating a reported issue or
extending support. Examples include a standard macOS 14 account without Rust,
Xcode or CLT, Archive Utility, browser provenance marks and first launch under
Gatekeeper or SmartScreen, and interactive Windows PowerShell 5.1 (including
inbox PSReadLine 2.0.0) or PowerShell 7. These combinations are optional at
both stages. Record actual environments and any unrun cases privately. Do not
count untested combinations as passes or carry them forward as mandatory
final checks. Keep Gatekeeper, quarantine, SmartScreen and execution policy
intact throughout.

Track reported compatibility problems in issues with reproduction steps.
Block approval on missing required evidence, integrity or preservation
failures, or a known widespread failure of a supported installation path
under normal protections. Do not reclassify a failed check as untested.
Keep [public asset verification](#after-publication) mandatory.

### A2. Secure Enclave

Beta 8 verified key roles and separate CLI processes. Run native role checks
on the candidate commit. On physical Apple Silicon reboot macOS, unlock,
reopen the same pairing and decrypt retained data using the original stub
and both hardware roles with fresh phone verification. Check independent
recovery. Record Intel T2 separately. Process restart and status alone are
insufficient. Recheck Mac replay contention and lock replacement in workspace
and packaged core tests. If the intermittent failure recurs retain only the
operation and OS error, and verify consumption survives. Stop on uncertainty.

### A4. Signed Android process restart

Beta 8 covered cancellation and verification timeout. Beta 7 also covered
Wi-Fi loss. Run [all three restart cases](../scripts/g3/android-restart.md)
on one frozen candidate from Windows. Use the offline driver fixtures and JVM
tests first. Require three distinct reports, matching request fingerprints,
exit 1 with empty stdout, changed PID and unchanged boot count. For each
still-valid request require **two** phone-local rejections, original and fresh
outer ID, before expiry without a prompt, response or replaced result, then
a successful fresh approval. Review six observations and three recoveries.
Loss of focus during the Wi-Fi interruption invalidates that case.

### A5 and A6. Recovery and foreground Wi-Fi

Beta 7 checked same-address recovery and both idle intervals. Supplement clock,
listener ownership and fault fixtures with the [live recovery procedure](../scripts/p1/README.md#beta-7-recovery-and-feedback).

- **A5** — Require both sets of evidence below. Record them separately and
  reconcile them in independent review. Missing evidence in either set blocks
  approval. Any observed safety failure stops acceptance.
  - **Frozen packages on hardware.** Keep the app process alive on Wi-Fi and
    Developer USB. Check cancellation, verification timeout, connection loss
    during verification and a fresh request after each. Check both languages,
    the verification countdown, the final `response_sent` indication and retry
    guidance. Input rejected before verification must cause no prompt or
    response and preserve the last result. Require empty stdout on failure, fresh native
    verification on each retry and byte equality on the desktop. Check that
    old results never replace new ones.
  - **Deterministic tests against candidate source.** Check that rejected
    input, including expiry before acceptance, preserves the last transport,
    outcome and completion time. Exercise late callbacks while a replacement
    is active. Require a single terminal result per accepted operation.
    Distinguish verification timeout, response delivery timeout, signed
    expiry after acceptance and disconnect. Check deadline precedence across
    stages, expired response rejection, both countdowns and bilingual feedback.
    Review how the candidate plugin connects these components. Ordinary
    retries do not establish overlapping callbacks. Record simulated timing
    separately from outcomes observed on the phone.

#### A6. Foreground Wi-Fi

Review both required evidence sets independently for each RC and final candidate.
Keep conditional hardware observations separate.

- **Required on frozen packages.** Measure separate uninterrupted 30-minute
  and two-hour foreground idle periods, repeated background and foreground
  transitions, and a same-network reconnect that preserves the phone's
  IPv4 address.
  Keep the same app process and pairings. After each idle period or recovery,
  require both Windows and Apple Silicon to find exactly one signed match
  without an address override and decrypt a new sample with fresh native
  verification. Compare bytes on each desktop.
- **Required against candidate source.** Test same-subnet address changes,
  prefix and subnet changes, duplicate notifications, network replacement
  and stale callbacks. Check that a network change invalidates old operations.
  Exercise persistent discovery receive and send errors separately. Verify
  resource release and bounded backoff. Once the fault clears, passive
  listening must resume automatically. Old callbacks must leave the
  replacement listener intact.
  Review how the plugin uses these components. If either the TCP listener
  or UDP responder fails, the phone must stop reporting that listener as
  ready. A replacement needs both endpoints to be live. Only passive
  listening may restart. Never retry an accepted request or reuse approval.
  Check phone feedback and desktop rejection of invalid or ambiguous discovery.
- **Conditional on hardware.** Track a same-network reconnect that changes
  the phone's IPv4 address, AP roaming, subnet changes and persistent discovery
  receive and send faults as five distinct cases. Run them when a suitable setup is
  available. Reassess affected cases after implementation changes or reported
  problems. Require a live check when needed to verify a support claim or
  resolve a regression. If required evidence is unavailable, mark it BLOCKED.
  For each remaining unrun case, record the reason and residual risk as
  conditional coverage. Do not claim a pass or use N/A for missing equipment.
  Stop and investigate any failure, including in conditional cases. Never
  reclassify a failure as missing equipment. Unresolved safety failures or
  regressions in supported behavior block approval.

### A7. Developer USB and Shine

Beta 8 checked text invocation during upgrade. Run the
[offline feedback fixture and physical matrix](../scripts/p1/README.md#beta-7-recovery-and-feedback).
For direct age, Shine 2.14.2 text, file groups and Hybrid, cross Wi-Fi and
Developer USB with progress off and on (16 combinations per full host).
Record success, direct failure and fresh retry separately. Check USB device
selection, wake, cable loss, pre-existing reverse rules and exact cleanup.
Require byte-identical success, empty failure output, no dependent command
on failure, no backend change and only one attempt.

Only the [known Shine 2.14.2 missing retry instructions](roadmap.md#shine-3x-follow-up)
for file groups and Hybrid with progress off on both routes are deferred to
Shine 3.x. Record each omission, including offline exit 3. Preserve default
progress settings. Additional missing feedback or any failed safety check blocks.

### A8. Experimental QR

Earlier folded-screen Windows checks, Mac receive tests and internal iPhone
results cover different combinations. Run scanner, framing and window fixtures,
then test both desktop packages with Android cameras and actual callers. Deny and
restore permission, pair, decrypt with preview off (default), visible and hidden,
check small screens and window closure before fingerprint input. Exercise Escape,
close, cancellation, natural expiry, previously used response rejection and fresh
retry. Distinguish detection, complete assembly, authenticated response handling
and byte-identical decryption. Keep QR experimental even after these checks.

## After publication

Approve only the reviewed frozen artifact. Check the annotated tag, provenance,
public inventory and digests. Before crates publication fetch both archives,
both installers and the checksum list from the versioned Release URLs. Match
their bytes and both inner program digests to the approved inventory. Keep
the [same compatibility policy](#a1-and-a3-desktop-distribution) after
publication. On failure stop downstream publication and follow the
[recovery procedure](release-signing.md#interrupted-publication). Never move
a public tag or replace public assets.

[Publish and verify all four crates](crates-io-release.md#normal-publication)
from the same commit and check fresh installs, including Intel T2 source use.
For stable also check that both `releases/latest/download/` installer URLs
return the approved stable scripts. This check supersedes the stable `latest`
installation step in the [preparation review](independent-rc1-review-2026-12-19.md#remaining-work).
Only then [advance both public manuals](documentation-maintenance.md#publication).

If published RC 1 exposes a blocker, fix it, add regression coverage and
repeat acceptance on RC 2. Add no new features. If RC 1 passes, proceed
directly to a separate final candidate. Never promote RC results to final.
