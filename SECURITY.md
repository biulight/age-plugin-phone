# Security policy

## Supported versions

The published [Beta 8](docs/releases/v0.1.0-beta.8.md) and the
[RC 1 candidate](docs/releases/v0.1.0-rc.1.md) are for owner-only testing
with synthetic or disposable data. Do not use prereleases to protect real
secrets. Include a recovery recipient independent of both the phone and the
paired computer when encrypting. Verify it with the phone offline before
upgrading, replacing hardware, revoking a pairing or deleting an identity.
Both versions target frozen protocol v2, suite 1.
For supported platforms and upgrade limitations, see the [version guide](docs/manual/reference/releases.md).
Beta 1 and Beta 2 predate the freeze. Beta 3 was the first release targeting that baseline.
For [`p256tagv2`](docs/protocol.md#additive-p-256-tag-revision-beta-4), both the desktop
plugin and phone app require Beta 4 or later. Each unwrap still requires fresh native phone verification.

Prerelease versions before protocol freeze do not promise cross-version compatibility, automatic
migration or downgrade support. Clearly announced breaking updates may require endpoint updates,
re-pairing and recovery-based re-encryption. See the [compatibility policy](docs/protocol.md#prerelease-compatibility-policy).
Unsupported state must fail closed, never become an empty replay store. Protocol freeze alone does
not establish platform support or production-secret readiness.

### Release candidates and maintenance

Report issues against the exact version and platform tested. Fixes target
the current candidate. A release blocker found after RC 1 publication
requires a corrected candidate and new acceptance. Earlier prereleases
have no ongoing patch commitment. Publishing a candidate does not start
the stable maintenance period.

Keep access to existing ciphertext and document any deprecation, affected
versions, update order and recovery steps before withdrawing support. An
incompatible protocol change needs a distinct version and transition plan.
Stable support periods and permitted uses for real secrets will be confirmed
before v0.1.0. See the [release criteria](docs/roadmap.md#upgrade-and-support-policy).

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
