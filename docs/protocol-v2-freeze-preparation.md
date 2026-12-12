# Protocol v2 freeze decision

## Freeze assessment — 2026-11-07

The compatibility commitment for protocol v2, suite 1, starts at implementation
`41dd48d79bd7497f72ac1e7e3d63ffe97d4462d1`. Earlier prereleases retain their
[prerelease compatibility policy](protocol.md#prerelease-compatibility-policy).

The [normative specification](protocol-v2-spec.md) has SHA-256
`061e13025115bd22c1110fa37b445c88e5a360b79235b1f792893c3a9b75ee8d`.
The [public vector manifest](protocol-v2-candidate-review-2026-10-31.md#public-vector-byte-manifest)
identifies the eleven frozen fixtures. CI verifies the exact bytes of both the specification
and the fixtures. Incompatible changes require a distinct version and a transition policy.

The decision incorporated the [independent increment review](independent-protocol-v2-review-2026-10-31.md)
and its clock-fix follow-up. The scoped device inputs were the
[Android session](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/evidence/protocol-v2-g3-2026-11-07/android-owner-session.json),
[iOS session](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/evidence/protocol-v2-g3-2026-11-07/ios-owner-session.json) and
[Alpha 5 upgrade exercise](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/evidence/protocol-v2-g4-2026-11-07/android-upgrade-session.json).
The original [assessment and exclusions](https://github.com/biulight/age-plugin-phone/blob/6d88143bff0a5913057a55f279dd467377e44472/docs/protocol-v2-freeze-preparation.md#freeze-assessment--2026-11-07)
identify the exact candidates and limits of those checks.

## Accepted freeze scope

| Include in the v2 baseline | Keep separately versioned or outside this freeze |
| --- | --- |
| Signed pairing/unwrap layouts; suites; domain separation; canonical parsing; key roles and bindings | Private hardware metadata, pairing/locator/journal/replay file byte layouts and migration tooling |
| Recipient/stanza formats and selection semantics for the explicitly selected capability set | CLI/API stability, setup JSON schema, packaging, OS/device support and installation UX |
| Public identity stub schema and its validation/binding semantics | QR framing, common stream envelope and discovery wire formats unless separately accepted |
| Fresh per-operation authorization, durable consumption and terminal-failure requirements | Specific storage capacities, UI deadlines and native implementation details, subject to safety invariants |

Transport exclusion means no wire-stability promise for that framing; it does not exempt a transport
from signature verification, bounded parsing, fresh authorization or replay rules. Private storage
exclusion similarly does not permit state loss, uncertain replay reset or weaker key custody.
