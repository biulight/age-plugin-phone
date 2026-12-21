# Security policy

## Supported versions

[RC 1](docs/releases/v0.1.0-rc.1.md) (`0.1.0-rc.1`) is the current public release
candidate. It uses frozen protocol v2, suite 1, and requires fresh native phone
verification for every unwrap. Always include a recovery recipient independent of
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

### Release candidates and maintenance

Report issues against the exact version and platform tested. Fixes target
the current candidate. A release blocker found after RC 1 publication
requires a corrected candidate and new acceptance. Earlier prereleases
have no ongoing patch commitment. Publishing a candidate does not start
the stable maintenance period.

Keep access to existing ciphertext and document any deprecation, affected
versions, update order and recovery steps before withdrawing support. An
incompatible protocol change needs a distinct version and transition plan.
Stable support periods and maintenance commitments will be confirmed with
`v0.1.0`. See the [release criteria](docs/roadmap.md#upgrade-and-support-policy).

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
