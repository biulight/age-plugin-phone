# Roadmap

The first priority after Beta 4 is reliable everyday decryption over foreground
Wi-Fi. These priorities carry no release dates or version commitments. See
[current support](manual/support.md) for what users can rely on today.

## Tagged recipient compatibility

Beta 4 added support for `p256tagv2` from age 1.4.0 and rage 0.13.0 on both
desktop and phone. Future releases must preserve access to these files, legacy
`p256tag` files and files encrypted to paired `phone` recipients.
See the [protocol](protocol.md) and [version guide](manual/reference/releases.md).

## Now

### Foreground Wi-Fi and recovery

- Verify that auto-listen resumes after returning to the foreground or reconnecting
  to the same network. Report readiness only once the listener and discovery
  responder are running. Test roaming between access points and subnets separately.
- Test disconnection, cancellation and timeout separately during verification.
  In each case, check that the old prompt closes and an immediate retry from the
  desktop works without restarting the app or pairing again. A late callback
  from the first request must never affect the second.
- Restore the listener without resending a request or silently switching transports.
  Keep consumed requests rejected across failures and restarts. Every new unwrap
  requires fresh native phone verification.

### Feedback on both devices

- Distinguish identity readiness, listener availability and an active request on
  the phone. Show the outcome of automatic requests as well as manual ones.
  Sending a response does not establish that the desktop decrypted the file.
- Give the desktop user a next step based on where the attempt stopped, from
  discovery and connection through response verification. If the connection
  closes without a response, avoid guessing whether the user cancelled.
- Explain the [pairing order](manual/guides/transports.md) before the first
  connection attempt. Start on the desktop for Developer USB and on the phone
  for Wi-Fi. Keep full fingerprint comparison and native confirmation.

## Next

### Lumekey mobile app

- Adopt **Lumekey** as the name of the standalone app. Use the **Aurora Key**
  design (concept D), a teal-to-cyan ribbon that loops into the shape of a key.
  Carry the aurora motif into both light and dark themes.
  Keep the `age-plugin-phone` CLI name, app identifiers and in-place upgrade
  path. Verify that upgrades retain keys, pairings and access to existing files.
- Redesign the UI in React and TypeScript. Guide first-time users through identity
  creation and pairing. Once paired, lead with connection status and the current
  request. Keep desktop management, the public recipient and independent recovery
  guidance easy to find.

### Embedding in Tauri apps

- Build a typed TypeScript API and reusable React components around
  `tauri-plugin-phone-identity`. Use them in Lumekey first. Shine Mobile is a
  potential host for the same capabilities in a single install.
- Keep key custody, request verification, biometric approval and destructive
  confirmations in native code. Treat desktop labels and caller names as
  untrusted display hints in every host.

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
