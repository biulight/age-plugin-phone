# Roadmap

The priority after [Beta 5](releases/v0.1.0-beta.5.md) is everyday decryption
with Shine on Windows and Lumekey in the foreground on Android. The
[Beta 6 candidate](releases/v0.1.0-beta.6.md) still needs
[signed-package checks](release-signing.md#device-checks-by-release-scope)
on Windows x64 and Samsung. See [current support](manual/support.md) for
released behavior.

## Shipped in Beta 5

- Lumekey adopted the Aurora Key design, light and dark themes, English and
  Simplified Chinese, and a guided React and TypeScript interface. The desktop
  command and mobile identifiers stayed the same.
- The phone separates Wi-Fi readiness, the active request and the last outcome.
  The desktop distinguishes discovery, connection and response failures.
  [Pairing instructions](manual/guides/transports.md) explain which device starts
  first. Both sides still require full fingerprint comparison and confirmation.
- The signed Windows and Android packages were tested together with age on
  one Windows x64 PC and one Samsung phone. The retained pairing opened
  historical phone, p256tag and p256tagv2 files. Tests covered independent
  recovery, fresh verification after cancellation, disconnect and timeout,
  and revocation of a separate disposable pairing.
- An isolated iPhone development build passed foreground Wi-Fi retry checks.
  Public iOS distribution remains out of scope.

## Tagged recipient compatibility

Beta 4 added support for `p256tagv2` from age 1.4.0 and rage 0.13.0 on both
desktop and phone. Future releases must preserve access to these files, legacy
`p256tag` files and files encrypted to paired `phone` recipients.
See the [protocol](protocol.md) and [version guide](manual/reference/releases.md).

## Now

### Foreground Wi-Fi and recovery

The signed Beta 5 packages passed a foreground Wi-Fi check with Shine 2.14.1
on one Windows x64 PC and one Samsung phone. The isolated caller used the
verified plugin and a synthetic `phone` file. Cancellation, disconnection and
timeout produced no plaintext. Each retry required fresh phone verification
and returned the expected content. Independent recovery also passed.

On the same Samsung phone, an isolated Android build resumed signed discovery
after foreground return and a same-network reconnect. Losing Wi-Fi during
verification dismissed the prompt. Shine waited for its response timeout and
received no plaintext. A new request succeeded after fresh verification.

- Repeat the Shine check with the next candidate. Verify the actual plugin
  path, prompt dismissal, retry without restarting or pairing again, and
  recovery with the phone unavailable.
- Check discovery after idle periods. Repeat foreground return and same-network
  reconnect on the candidate. Test roaming and changes of subnet separately.
  Local readiness alone cannot establish network reachability.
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
- Check Android discovery recovery on hardware. JVM tests cover persistent
  socket failures, withdrawal of readiness and rebinding. Retry only listener
  setup with bounded backoff.
- Check rejection of consumed requests after interruption and process restart.
  Reject late callbacks from earlier operations. Never resend an unwrap,
  switch transports mid-request or cache authorization.

### Feedback on both devices

- Verify current and last request feedback on devices with Developer USB on
  Android and QR on both platforms. Identify the transport and distinguish
  displaying a QR response from sending one. Only the desktop can confirm
  decryption.
- Keep failures before request verification out of the last request result.
  Check that retry instructions match the connection used.
- Preserve retry instructions in Shine with diagnostics off. Check that
  enabling progress messages leaves standard output clean on failure.
  A closed connection alone cannot establish that the user cancelled.

### QR response scanning on small screens

Keep Android's 120-byte chunks at 250 ms and the default single-frame
iOS response. Both layouts use the available short side and retain four
white modules around the code. The desktop tries a second decoder on
the original image, then expands contrast near white on a miss.

In the initial stationary tests, the Windows NUC decrypted the expected
file on all three attempts with each phone (folded Samsung and iPhone).
The MacBook collected three complete responses from each phone in
receive-only tests. After review, the NUC completed only two of three
folded Samsung requests with the camera fixed and phone position adjusted.
With distance and angle held steady, two of three further requests
completed within one second of first detection. Only frame 3 appeared in
the incomplete run's snapshots. A closer static test read all 445
samples with gamma 4 across one long idle and two short restarts.
At the same closer position, the NUC collected all three fresh rotating
responses and each decryption matched the expected file. Median time from the
first valid frame to completion was 596 ms. See
[device results and limitations](qr-response-validation.md) for timings,
early failures and experimental builds.

Repeat on other cameras. Use the
[synthetic comparison](development.md#desktop-qr-response-comparison)
to compare decoders on identical pixels. Track complete responses
separately from successful decryptions.

The development build includes an [opt-in Windows and macOS viewfinder](development.md#desktop-qr-preview)
with a fixed guide and frame counts. The [borderless window](qr-response-validation.md#borderless-window)
passed two visible scans and one hidden scan on the NUC with the folded
Samsung, plus a cancellation check. A synthetic test verifies that expanding
the compact window above the taskbar keeps the preview in view.
The [MacBook receive-only checks](qr-response-validation.md#receive-only-comparison)
collected three responses each from the iPhone and folded Samsung.
In a separate [end-to-end iPhone check](qr-response-validation.md#end-to-end-iphone-check),
the Mac paired over QR and decrypted the expected data three times,
including a fresh retry after cancellation and a scan with the preview
hidden. Desktop cancellation produced no plaintext.
Check positioning with other screen sizes and desktop callers before
considering a default change.

## Next

### Platform checks

Verify the default iOS bundle and iPad scene transitions, and investigate macOS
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
