# Public protocol and recipient vectors

The [frozen specification](../protocol-v2-spec.md) and its eleven baseline fixtures
are bound by the [freeze decision](../protocol-v2-freeze-preparation.md). The sole
source of fixture bytes is [crates/core/test-vectors](../../crates/core/test-vectors).

All scalars, file keys and ciphertexts in these fixtures are intentionally public synthetic values.
Never provision fixture keys into platform hardware or use fixed ephemeral inputs for real data.
JSON field order/whitespace is not a signed representation: signatures cover the canonical CBOR
payload bytes. The [manifest hashes](../protocol-v2-candidate-review-2026-10-31.md#public-vector-byte-manifest) pin the entire JSON artifact, including its formatting.

## Coverage and consumers

| Fixture | Expected coverage | Existing consumers | Limit |
| --- | --- | --- | --- |
| [pairing-transcript-v2.json](../../crates/core/test-vectors/pairing-transcript-v2.json) | Complete v2 signed offer/response, offer digest and full fingerprint | Rust protocol pairing_transcript; Kotlin OfflineEnvelopeCryptoTest and pairing confirmation/state tests; Swift production harness | Swift production harness now checks offer verification, response payload/signature and full fingerprint |
| [offline-envelope-v2.json](../../crates/core/test-vectors/offline-envelope-v2.json) | V2 signed request/response, digest and response opening; embedded stanza is phone-p256-v1 | Rust protocol round_trip_and_replay; Kotlin OfflineEnvelopeCryptoTest and state tests; Swift production harness | Not a full phone-p256-v2 stanza envelope despite filename |
| [p256-recipient-v1.json](../../crates/core/test-vectors/p256-recipient-v1.json) | Single-phone recipient, one-argument stanza and file-key unwrap | Rust public_vector; Kotlin TaggedRecipientCryptoTest | Legacy stanza construction, not protocol v1 compatibility |
| [p256-recipient-v2.json](../../crates/core/test-vectors/p256-recipient-v2.json) | 83-byte paired recipient, private selector and file-key body | Rust public_vector_v2; Kotlin TaggedRecipientCryptoTest | No complete signed request/response or public stub in this fixture |
| [p256tag.json](../../crates/core/test-vectors/p256tag.json) | Standard recipient/stanza and HPKE open | Rust p256tag; Kotlin TaggedRecipientCryptoTest; Swift PhoneIdentityTests (including CryptoKit HPKE comparison) | Public-key software fixtures do not prove fresh hardware authorization |
| [p256tag-collision.json](../../crates/core/test-vectors/p256tag-collision.json) | Two recipient keys with the same public tag, only one authenticating the body | Rust p256tag; Kotlin TaggedRecipientCryptoTest; Swift PhoneIdentityTests; desktop selection fixture | Collision proves public tag matching is not authorization |
| [p256tag-envelope-v2.json](../../crates/core/test-vectors/p256tag-envelope-v2.json) | Tag stanza inside v2 signed request/response and replay path | Rust p256tag_replay; Kotlin OfflineEnvelopeCryptoTest; Swift production harness | Swift production harness now verifies requests and compares response payload/AEAD bytes |

Additional D5 consumers:

| Fixture | Expected coverage | Consumers |
| --- | --- | --- |
| [phone-v2-envelope.json](../../crates/core/test-vectors/phone-v2-envelope.json) | Complete paired phone-v2 stanza, private selector, signed request/digest and signed encrypted response/file key | Rust `protocol_conformance`; Kotlin `OfflineEnvelopeCryptoTest`; Swift production conformance harness |
| [public-identity-stub-v2.json](../../crates/core/test-vectors/public-identity-stub-v2.json) | Canonical CBOR, uppercase plugin identity, identity-file text and derived phone/tag recipients, linked to the existing pairing transcript | Desktop `public_stub_vector` example checks its production serializer/parser; independent Python schema/Bech32 checker |
| [protocol-rejections-v2.json](../../crates/core/test-vectors/protocol-rejections-v2.json) | 39 cases covering version/suite/type, extra/trailing/nonminimal fields, high-S, reused roles, wrong bindings, malformed supported stanza and response ciphertext tampering | Rust and Kotlin check all 39. Swift checks 27 cases covering offers, pairing responses and unwrap requests. |

The offline-envelope fixture's v2 refers to the envelope, not its embedded stanza. Rust also has
`v2_two_argument_stanza_round_trips_canonically`, and now consumes the complete
shared phone-v2 envelope fixture as well. The pairing recipient is the single-phone key encoding;
it must not be confused with the paired recipient in `p256-recipient-v2.json`.

## D3 boundary corpus

[protocol-boundaries-v2.json](../../crates/core/test-vectors/protocol-boundaries-v2.json) records
portable time/creation expectations and malformed CBOR inputs. Rust protocol tests, Kotlin
`ProtocolBoundsTest`, Swift `ProtocolBoundsTests` and the
[Swift production request harness](../../scripts/test-ios-protocol-boundaries.py) consume it.
The harness compiles production envelope code with synthetic public metadata; it does not exercise
hardware keys or replace D5 full pairing/response coverage. Run it with
`python3 scripts/test-ios-protocol-boundaries.py` on macOS. Decimal strings in this fixture represent
test integers beyond host-language ranges; they are not allowed on the protocol wire.

## D5 scope and reproduction

The Swift phone verifies the signed offer and its own signed pairing response before
presenting the fingerprint. The [production conformance harness](../../scripts/fixtures/ios-protocol-conformance.swift)
checks the full fingerprint, all six pairs of long-term key roles, the offer digest and
the binding to the local phone identity. It also checks the request digest, opens legacy,
phone-v2 and both tagged stanzas with the production post-ECDH primitives, and compares
the generated response payload and ciphertext against all four envelope fixtures.
Rust and Kotlin cover unwrap response rejection and opening. The Swift harness uses
public fixtures. For pairing writes the macOS harness checks the requested protection
class and file mode, and simulates a failure of the iOS file protection call. It uses
the real store for replacement, reopening and replay checks. Data Protection, hardware
signing and fresh native verification require device tests.

Run from the repository root:

```console
python3 scripts/check-package-layout.py
cargo test -p age-plugin-phone-core --locked --test protocol_conformance
cargo run --locked -p age-plugin-phone --example public_stub_vector -- crates/core/test-vectors/pairing-transcript-v2.json crates/core/test-vectors/public-identity-stub-v2.json
python3 scripts/check-public-stub-vector.py
python3 scripts/test-ios-protocol-conformance.py
```

The last command requires macOS/CryptoKit. Kotlin's regular plugin unit suite consumes the same
files from core test resources. CI runs the Swift harness and runs both stub checks in the Rust
OS matrix. The Python checker uses only the standard library and independently reconstructs the
specified CBOR/Bech32 and public recipients; it does not call the desktop encoder. Generators
`public_phone_v2_envelope`, `public_protocol_rejections` (core) and `public_stub_vector` (desktop,
with only the pairing input argument) emit deterministic public JSON. Regenerate into temporary
files for comparison; do not overwrite the seven original fixtures.

Rejection cases are re-signed after payload mutation to test semantic rejection independently of
signature corruption. High-S cases use the equivalent malleated signature; trailing-byte cases
retain the original signed message. Rust and Swift/CryptoKit also check mathematical signature
validity for all 39 cases (normalizing only high-S cases), so semantic rejection cannot be credited
to a broken fixture signature. Rust additionally asserts each expected local error category; those
categories are regression evidence, not a cross-language diagnostic contract. The explicit stanza
fields are checked against the signed request, and the envelope recipient is tied to the public
stub's paired recipient. D3 time/size cases remain a separate shared corpus. This is a
finite conformance matrix, not exhaustive malformed-input coverage. Stateful cancellation, replay,
timeout, uncertain persistence and native authorization remain separate acceptance evidence.

## Reproduction and packaging

Source consumers:

- [Rust protocol tests](../../crates/core/src/protocol/mod.rs),
  [recipient v1](../../crates/core/tests/public_vector.rs),
  [recipient v2](../../crates/core/tests/public_vector_v2.rs),
  [tag tests](../../crates/core/tests/p256tag.rs) and
  [tag envelope/replay tests](../../crates/core/tests/p256tag_replay.rs).
- [Kotlin envelope tests](../../plugins/tauri-plugin-phone-identity/android/src/test/java/io/github/biulight/phone_identity/OfflineEnvelopeCryptoTest.kt)
  and [recipient tests](../../plugins/tauri-plugin-phone-identity/android/src/test/java/io/github/biulight/phone_identity/TaggedRecipientCryptoTest.kt).
  Gradle maps core's vector directory into test resources and instrumentation assets.
- [Swift core tests](../../plugins/tauri-plugin-phone-identity/ios/Core/Tests/PhoneIdentityCoreTests/PhoneIdentityTests.swift)
  load the tag and collision files. The production Swift envelope lives outside the Core test module;
  the separate production conformance harness supplies pairing/envelope evidence; a build alone does not.

Run `cargo test -p age-plugin-phone-core --locked` for the Rust suite. The
[client matrix](../../.github/workflows/ci.yml) also runs the external-client tests
with pinned age and rage releases. [Package validation](../../scripts/check-package-layout.py)
checks the frozen specification and eleven fixture hashes.

## Post-freeze tagged recipient extension

The additive [p256tagv2 stanza](../../crates/core/test-vectors/p256tagv2.json) uses the same
public fixture keys and file key as the legacy vector, with the full recipient hash and v2
HPKE domain. The [signed envelope](../../crates/core/test-vectors/p256tagv2-envelope-v2.json)
exercises the existing request and response bindings in Rust, Kotlin and Swift. Regenerate the
envelope with `cargo run -p age-plugin-phone-core --example public_tag_envelope -- p256tagv2`.
These fixtures are outside the eleven-vector freeze record.
