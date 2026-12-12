# Roadmap

## Tagged recipient compatibility

The next release needs coordinated desktop and phone support for `p256tagv2`, used by
age 1.4 and rage 0.13. Existing `p256tag` files and paired `phone` recipients must
remain usable after upgrading. See the [protocol](protocol.md) for the extension and
the [version guide](manual/reference/releases.md) for released client compatibility.

## Platform issues to investigate

- **iOS launch with SDK 27.** Recheck the stock build on a physical device. An earlier
  SDK 27 build crashed at launch without a scene declaration. The working iPhone test
  package used a separate scene configuration. Verify the default package before
  relying on that result for device testing. [Original observation](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#iphone-preflight--2026-11-07)
- **macOS replay storage.** Investigate the intermittent reopen failure in
  `replaced_lock_and_missing_state_cannot_commit`. Lock contention can reproduce
  the symptom. The CI cause is unknown. On recurrence, capture the failing operation
  and OS error without state contents. Check that consumed responses stay rejected.
  [Original observation](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-g3-acceptance-plan.md#macos-desktop-replay-store-observation)

## Before expanding support

- For more device families, qualify a second StrongBox family and exercise wrong-phone
  and multiple-phone selection, invalidation, replacement and recovery.
- Check Wi-Fi roaming between access points and subnets separately from reconnecting
  to the same network. Check QR pairing and unwrap, and injected response replay on
  the intended devices.
- Before external testing, address public trust for Windows signing. Apply the
  [release checks](release-signing.md#device-checks-by-release-scope) to each
  platform and transport included in a support claim.

## Deferred work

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
