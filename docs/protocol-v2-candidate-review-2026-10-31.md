# Protocol v2 baseline and public vector manifest

## Successor candidate — 2026-11-02

The freeze uses implementation `41dd48d79bd7497f72ac1e7e3d63ffe97d4462d1`.
Its runtime and test sources match `431cf9f`, where the iOS clock fix received
[independent re-verification](independent-protocol-v2-review-2026-10-31.md#o1-independent-re-verification--2026-11-01).
The [freeze decision](protocol-v2-freeze-preparation.md) identifies the final specification.

## Public-vector byte manifest

All values are public synthetic fixtures. Never provision their keys into production hardware.
The original seven files and the D3 corpus are unchanged; D5 adds three files. Hashes pin complete
JSON bytes, not just decoded fields. Keep one source of fixture bytes in core.

| File in `crates/core/test-vectors` | SHA-256 |
| --- | --- |
| `offline-envelope-v2.json` | `5e1cca6da4f06ce1f1c0e3f19b42908871a3710e84fee6ff38af41e9da90699b` |
| `p256-recipient-v1.json` | `6028deb7ae9122407214d1e8d6c3bdeb8d53c33f85340c499568ac1ac969d1e6` |
| `p256-recipient-v2.json` | `3765db88b82b8f3ec9710a22090f09826502602d2be90611cbbadbc85ad3c48c` |
| `p256tag-collision.json` | `9dad2c42a5e26819a7ef8f7a935f95fd6a07f2b7d9b3099157bb9db34d2b3e62` |
| `p256tag-envelope-v2.json` | `832e81cece94cd848d4350ff2af8a95947a006ba235e6e9fec8d502e88432f04` |
| `p256tag.json` | `d298ccda3620109a1f593af956910ef96bdbdbd848e014ce6694a09d25ea7b09` |
| `pairing-transcript-v2.json` | `baaa4289a6ca0eb7f6c3876ff0a0eb1074cde98eb5b158b2ae870ca9a80e18bd` |
| `phone-v2-envelope.json` | `adcc6d11df6dd0912a1e73718c6a9efe3b933ec82fa2b0c4a28700a8f203d343` |
| `protocol-boundaries-v2.json` | `09475ec03003ab22653596ad279027d458e2644a3d299f34541b079f2c1ad1aa` |
| `protocol-rejections-v2.json` | `61b352d605259bb9194e299348f0b26bd8c8fe275f76c40ad7dabfe1da3104a3` |
| `public-identity-stub-v2.json` | `d98dd78d8fcf5c946f8c9f036a5f486ded5258844bfa14df05ef232de8171496` |
