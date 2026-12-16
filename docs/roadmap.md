# Roadmap

[Beta 6](releases/v0.1.0-beta.6.md) shipped on December 16, 2026 as a
limited technical prerelease. The priority remains everyday decryption
with Shine on Windows x64 and Lumekey in the foreground on Android.
See [current support](manual/support.md) and the
[upgrade guide](manual/guides/recovery.md).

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

## Now

### Foreground Wi-Fi and recovery

- **P0 · Replay after restart remains unverified on the signed APK.**
  Wi-Fi loss during verification dismissed the prompt and Shine returned
  no plaintext. After an app process restart, no old prompt appeared and a
  new request succeeded with fresh verification. The device check skipped
  resubmitting the consumed request. JVM tests cover duplicate rejection
  after reopening the store. Verify rejection on hardware and keep late
  callbacks from affecting a new request.
- Exercise persistent Android socket failures on hardware. JVM tests cover
  withdrawal of readiness and listener rebinding with bounded backoff.
  Only the listener may retry automatically. Keep requests single-use.
- Test roaming and changes of subnet separately. Local readiness alone
  cannot establish network reachability.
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

### Feedback on both devices

- Check response delivery timeouts separately from verification timeouts.
  Verify the exact phone messages and retry guidance on each transport,
  including QR on iOS. Keep failures before verification out of the last
  request result. Only the desktop can confirm decryption.
- Preserve retry instructions in Shine with diagnostics off. Check that
  enabling progress messages leaves standard output clean on failure.
  A closed connection alone cannot establish that the user cancelled.

### QR response scanning on small screens

The [Windows and macOS viewfinder](development.md#desktop-qr-preview)
remains off by default. Repeat the folded-screen checks with other cameras,
screen sizes and desktop callers. Track frame detection, complete response
collection and successful decryption separately. Compare decoders on
[identical images](development.md#desktop-qr-response-comparison).

Keep [earlier camera measurements](qr-response-validation.md),
[MacBook receive-only checks](qr-response-validation.md#receive-only-comparison)
and the [iPhone development test](qr-response-validation.md#end-to-end-iphone-check)
separate from the signed Windows and Android results.

## Next

### Platform checks

Verify iOS file protection while locked on a physical device, the default
iOS bundle and iPad scene transitions. Investigate macOS
replay-store contention as described [below](#platform-issues-to-investigate).

### Embedding in Tauri apps

Lumekey already uses a typed TypeScript interface to `tauri-plugin-phone-identity`.
Extract reusable components when a second host such as Shine Mobile needs them.
Keep key custody, request verification, biometric approval and destructive
confirmations in native code. Treat caller names and desktop labels as untrusted.

## Explore

- Assess background request reception and notifications separately on Android
  and iOS. Measure delivery reliability and battery use with the phone locked
  and the app in the background. A notification cannot authorize an unwrap.
- Investigate how Lumekey and another host on the same phone could coexist.
  Address Wi-Fi port conflicts, Developer USB launch targeting and identity
  isolation before assuming both apps can receive requests.

### Platform issues to investigate

- **iOS launch with SDK 27.** The [scene configuration](development.md#mobile-development)
  is now part of the project. An isolated iPhone installation launched after an in-place
  upgrade and used its existing pairing over Wi-Fi. Verify the default bundle on a
  physical device and check iPad scene transitions separately.
  [Original observation](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#iphone-preflight--2026-11-07)
- **macOS replay storage.** Investigate the intermittent reopen failure in
  `replaced_lock_and_missing_state_cannot_commit`. Lock contention can reproduce
  the symptom. The CI cause is unknown. On recurrence, capture the failing operation
  and OS error without state contents. Check that consumed responses stay rejected.
  [Original observation](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#macos-desktop-replay-store-observation)

## Later

### Before expanding support

- For more device families, qualify a second StrongBox family and exercise wrong-phone
  and multiple-phone selection, invalidation, replacement and recovery.
- Check QR pairing and unwrap, and injected response replay on the intended devices.
- Before external testing, address public trust for Windows signing. Apply the
  [release checks](release-signing.md#device-checks-by-release-scope) to each
  platform and transport included in a support claim.

### Deferred work

- Revisit standalone native SDKs if a concrete integration requires them.
- Hybrid tagged recipients require a separate design and compatibility decision.
- Expanding desktop or phone support requires checking the additional hardware and caller
  environment. See [current support](manual/support.md) before proposing a new combination.
- Evaluate Windows ARM64, Linux desktop key custody, macOS binary packages and external
  iOS distribution when broadening platform support.
- Consider a dedicated USB transport only if Wi-Fi and BLE leave a required scenario
  uncovered and Android USB debugging prevents adoption. BLE itself requires a native
  design review before implementation.
- Before general availability, define supported update paths, support lifetime and
  deprecation policy.
- Windows and macOS can accept an older valid replay-store snapshot. Evaluate stronger
  freshness guarantees separately from recovery after an ordinary restart.
  See the [restore boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary).
