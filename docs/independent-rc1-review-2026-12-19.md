# RC 1 preparation review — 2026-12-19

Three independent read-only agent reviews compared the [v2 freeze](protocol-v2-freeze-preparation.md)
implementation `41dd48d79bd7497f72ac1e7e3d63ffe97d4462d1` through
`30fcbd13fef2d1d3b90e37a760ba8738dc394579`. Reviewers also examined the
delta since [Beta 8](releases/v0.1.0-beta.8.md) at
`b510582e3f2ea7b9d2f5da7d6c37ca5399fdaf98`. The coordinator implemented
the follow-up changes and ran host tests. The local Xcode project edit and
startup profile were excluded. This records source conformance and regression
coverage only. No device or publication approval follows from this review.

## Findings and disposition

| Scope | Checks and changes |
| --- | --- |
| R1 pairing | Reviewed desktop and native confirmation, transcript verification, displayed digits, UI ownership, interruption and retry. Android QR acquisition and assembly timeouts reached the generic fingerprint failure. Both now select the timeout guidance. Leaving the foreground interrupts the scanner separately from the cancel button. |
| R2 authorization | Traced authorization to the per-operation StrongBox agreement and fresh iOS LAContext, including lifecycle cancellation. No changes to hardware custody, authentication or authorization reuse. |
| R3 binding | Checked core protocol and desktop unwrap, paired roles, request digest, nonce, session and expiry, including the additive tag revision. The specification from `6206d79` and the original eleven vectors match the freeze manifest. Two additive tag fixtures remain separate. |
| R4 replay | Reviewed native pairing stores, desktop response consumption, macOS lock replacement, reopening, capacity, clock and failure tests. Ordinary restart and [restoring an older valid desktop snapshot](threat-model.md#desktop-replay-persistence-and-restore-boundary) remain distinct. No persistence changes. |
| R5 selection | [Grouped v2 selection](../crates/desktop/src/age_identity.rs) follows the [frozen rule](protocol-v2-spec.md#selection-and-age-boundary). Added a missing-locator regression covering a valid match and a second file with no available match. The latter reports the collected identity error without another exchange. Tag priority and legacy selection are unchanged. |
| R6 lifecycle | Reviewed locator ownership, setup, cleanup journals and native revocation. Both deletion dialogs lacked the full scope and explicit independent recovery acknowledgement required by [ADR 0017](adr/0017-lifecycle-and-recovery.md#identity-deletion). They now use native identity and pairing metadata, warn that encrypted files remain and distinguish pending cleanup. Android compares the target again before deletion. |
| R7 transport | Reviewed one selected route, discovery, USB cleanup, scanner, foreground ownership, deadlines and feedback. CLI QR timeout and invalid fragments now have distinct errors. QR permission denial points to settings before verification. iOS pairing distinguishes stream timeout, malformed framing and connection failure. |
| R8 distribution | Reviewed installer version selection, archive and executable verification, signing, CI, promotion and registry recovery. The Mac latest test treated the current version as an invalid tag even when it was stable. It now checks three rendered versions without a package, with a separate real stable binary test for stable CI. |

## Host evidence

- The new CLI error test and three mobile assertions failed before the
  feedback fixes. The new grouped v2 test passed on the existing selection
  implementation. The fixed tree passed formatting, workspace Clippy with
  warnings denied and offline workspace tests on the CI toolchain (Rust 1.88).
  Hardware and other ignored tests were not enabled. Rust 1.99 initially
  reported seven lints in scanner and discovery code. Formatting and Clippy
  passed on both toolchains after preserving single-feed polling and keeping
  assertion diagnostics limited to counts or booleans.
- The package graph, frozen vector hashes and independent public stub checks
  passed. Swift host checks covered production envelope boundaries, pairing
  persistence, four envelopes and 27 rejection cases, stream lifecycle and
  offline Bonjour. Swift Core passed 20 tests. Swift parsing of the plugin
  does not establish that UIKit integration runs on iOS.
- All 132 Android JVM tests, mobile TypeScript checks and 32 Bun tests passed.
  These cover presentation logic and WebView guidance. The Swift stream harness also
  tested deletion prompts in English and Simplified Chinese.
- The [Mac version fixture](../scripts/test-install-macos.py) used shell-local
  download doubles. A valid stable lookup reached the pinned checksum and
  archive URLs and stopped at an intentionally missing archive. It did not
  build or install a candidate. First-batch release workflow fixtures were
  unchanged.

## Independent follow-up

A reviewer who did not participate in the implementation or initial review
checked the working-tree fixes against the source baseline. The desktop
reviewer also rechecked the CLI, preview, redacted assertions and installer
fixtures. No blocking regression was reported in those changes.

The follow-up identified an additional iOS internal issue. After accepting a
partial QR sequence, the scanner waited for another candidate frame to notice
expiry. Late frames were rejected but an idle screen kept the partial state.
The scanner now schedules a check from the first fragment using the same
monotonic deadline as frame processing. The host regression covers duplicate
frames, idle expiry, rejection until reset and completion at the inclusive
30-second boundary. Independent re-review found the source issue resolved.
Verify native dismissal, camera release and retry on the internal app.

## Remaining work

Reconcile the reviewed fixes and any later changes against the protected
commit. Keep the [owner checks](rc-acceptance.md#eight-carried-checks) open.
In particular, verify real native dialogs, camera permissions, hardware
authorization, replay after restart, selected devices, direct upgrades and
recovery, both desktop downloads and the actual stable latest installation.
Use only disposable identities for [deletion checks](rc-acceptance.md#lifecycle-and-selection).
