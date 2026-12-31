# Security policy

## Supported versions

[RC 1](docs/releases/v0.1.0-rc.1.md) (`0.1.0-rc.1`) is the direct upgrade
source for [v0.1.0](docs/releases/v0.1.0.md). Both use frozen protocol v2,
suite 1, and require fresh native phone verification for every unwrap.
Always include a recovery recipient independent of
both the phone and the paired computer when encrypting, and verify recovery with
the phone offline before upgrading, replacing hardware, revoking a pairing, or
deleting an identity.

Only approve requests you initiated on a trusted computer. Software on a
compromised computer can read plaintext after approval. An independent
recovery key can decrypt the file without the phone, so keep it offline
and separate from both devices.

This is an independently maintained free open-source project provided as-is. It
has not undergone a third-party cryptography audit and has been verified on a
limited set of hardware configurations—see [supported configurations](docs/manual/support.md)
and [versions and known limitations](docs/manual/reference/releases.md).

Prerelease versions before protocol freeze do not promise cross-version compatibility, automatic
migration or downgrade support. Clearly announced breaking updates may require endpoint updates,
re-pairing and recovery-based re-encryption. See the [compatibility policy](docs/protocol.md#prerelease-compatibility-policy).
Unsupported state must fail closed, never become an empty replay store. Protocol freeze alone does
not establish platform support or production-secret readiness.

### Release candidates

Report issues against the exact version and platform tested. Fixes target
the current candidate. A blocker during final preparation requires a
corrected, freshly accepted final candidate. Earlier prereleases
have no ongoing patch commitment. Publishing a candidate does not start
the stable maintenance period.

### Stable policy from v0.1.0

This policy takes effect when v0.1.0 ships. Personal files and secrets are in
scope on verified configurations with a trusted computer, fresh native verification
for each phone unwrap and independently tested offline recovery. Unattended phone
decryption and reliance on one pairing as the sole way to recover irreplaceable
credentials are outside that scope.

- **Security maintenance.** Fixes target the latest stable release first.
  Backports of critical security fixes to older stable lines are decided
  individually based on impact, affected users and available safe upgrade paths.
  There is no fixed period of parallel maintenance or guaranteed response or
  resolution time. Use the [private reporting channel](#reporting-a-vulnerability).
- **Installation upgrades.** The direct upgrade target for v0.1.0 is RC 1 to
  final. Update all paired desktops first, then update the signed Android app
  in place. Keep the identity, original pairing and public stub. Do not assume
  that skipping releases, downgrading or copying private state is supported.
- **Existing ciphertext.** Retain access to existing `phone`, `p256tag` and
  `p256tagv2` files. Preserve the frozen v2 suite 1 semantics. An incompatible
  protocol needs a distinct version and a transition plan. A replacement pairing
  cannot open old paired v2 files. A surviving phone key may still open old tag
  files through a new pairing. To migrate, decrypt with the original pairing or
  independent recovery key, then encrypt to both the new pairing and a recovery
  recipient. Verify both reads before retiring the old state. See the
  [recovery guide](docs/manual/guides/recovery.md).
- **Deprecation.** Give at least one minor release of notice for normal removal.
  A deprecation announced in 0.2.0 may take effect in 0.3.0 at the earliest.
  Urgent security issues can require immediate restrictions. Explain affected
  versions and formats, update order, impact on existing ciphertext and recovery
  or migration steps with the announcement.

Windows and macOS cannot guarantee detection of an older valid desktop
replay snapshot. Never restore replay files to recover access. See the
[restore boundary](docs/threat-model.md#desktop-replay-persistence-and-restore-boundary).

## Reporting a vulnerability

Use GitHub's private security-advisory flow for this repository and include the affected version,
platform, security boundary, reproduction steps, and non-sensitive impact evidence. Do not include
private keys, file keys, decrypted plaintext, raw protocol payloads, QR contents, recovery material,
device serials, or private state paths.

If private vulnerability reporting is unavailable, open a public issue containing no vulnerability
details and ask the maintainer to establish a private channel. Do not publish an exploitable report
before a private channel is available.

Reports involving key custody, authorization freshness, request/response binding, replay state,
strict parsing, or transport independence are treated as release-blocking until resolved.
