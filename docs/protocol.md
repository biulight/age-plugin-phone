# Offline protocol v2

**Status: frozen on 2026-11-07.** The [normative specification](protocol-v2-spec.md) defines
version 2, suite 1, at source `41dd48d79bd7497f72ac1e7e3d63ffe97d4462d1`. The
[freeze decision](protocol-v2-freeze-preparation.md#freeze-assessment--2026-11-07) binds its
exact bytes, eleven public vectors, independent review and scoped device/upgrade evidence.
The compatibility commitment begins at this baseline. Published Betas retain their limited
technical-testing status.

The [public-vector catalog](test-vectors/README.md) inventories the seven original fixtures and additive D3/D5
corpora with hashes and consumer coverage. ADRs [0001](adr/0001-experimental-p256-recipient.md),
[0002](adr/0002-experimental-offline-envelope.md), [0012](adr/0012-private-stanza-selection.md),
[0014](adr/0014-split-desktop-key-protocol-v2.md) and [0026](adr/0026-native-tagged-recipients.md)
retain historical rationale and amendments. Do not apply their superseded v1 message layouts or
combined desktop key roles to the current v2 implementation.

## Pairing

Pairing exchanges two signed messages over an available transport to authenticate the desktop and
phone static public keys. The user compares the complete transcript fingerprint on both screens
before either endpoint persists the peer.

On Android and iOS, a one-shot native confirmation session strictly verifies both signed messages
before returning the untrusted desktop label and canonical full transcript fingerprint. The
native controller may persist only when the compared fingerprint exactly matches that transcript.
Cancellation, mismatch, duplicate confirmation, lifecycle loss, or a storage error terminates the
session. A retry requires a fresh exchange and re-verification of the complete transcript.

The public desktop identity stub contains only public identity and pairing metadata, with no private
keys or filesystem paths. Separate desktop state provides access to distinct signing and selection
keys, private locators, and response-replay state; Windows keys remain non-exportable in the TPM.
The experimental macOS implementation uses separate Secure Enclave roles and stores hardware-wrapped
references rather than software private keys. Local reference deletion is not irreversible key
destruction. Windows and macOS do not guarantee freshness after an older valid desktop
replay snapshot is restored; see the [common boundary](threat-model.md#desktop-replay-persistence-and-restore-boundary). Session binding, durable consumption
and fresh phone verification remain required. These decisions do not change protocol v2.
Phone identity and signing keys remain in secure hardware, while paired desktop public keys,
request-replay state, and revocation state use protected native storage.

The phone signs the response with its persistent hardware-backed signing key bound to committed
public identity metadata and keeps response QR frames in native memory. The desktop uses its own
persistent signing key, rejects responses bound to any other offer, and writes the canonical public
identity stub only after exact full-fingerprint confirmation. Existing state is never silently
overwritten.

## Unwrap request

Each version 2 pairing offer binds distinct desktop ECDSA signing and ECDH private-selection public
keys. The response's offer digest and full transcript fingerprint therefore cover both roles. Old
experimental messages and state are not migrated.

Each request contains:

- protocol version and algorithm suite;
- paired desktop and phone identity identifiers;
- a random request identifier and nonce;
- a one-time desktop session public key;
- the complete age recipient stanza;
- a short absolute expiry;
- an optional, explicitly untrusted caller label; and
- a desktop signature over the canonical request.

The phone hashes the canonical request, displays its paired device and request fingerprint, and
durably consumes its request ID and nonce before requiring a fresh system user-verification
gesture. Approval is never cached. Missing, corrupt, full, mismatched, or unavailable replay state
fails closed before a prompt appears.

## Unwrap response

The response contains the request identifier and digest, a fresh nonce, and only the age file key
encrypted to the request's one-time session public key. It is signed by the paired phone key.

The desktop rejects invalid bindings, signatures, suite/version, identities, request digests or AEAD
authentication, and checks the pending request's expiry. The fresh response nonce is authenticated
by the signature, KDF and AAD; it is not required to equal the request nonce. After authenticating
the ciphertext it durably consumes the response digest before returning the file key. A response is consumed at most once.

The one-shot native implementation is recorded in
[`ADR 0009`](adr/0009-one-shot-qr-unwrap.md). Android prepares a new auth-per-use StrongBox
`KeyAgreement` only after durable request consumption and accepts only that exact object back from
`BiometricPrompt`. Cancellation never restores the consumed request. The signed encrypted response
is converted to native QR frames before all transient secret buffers are cleared.

## Replay state

Persistent consumption is specified in
[`ADR 0003`](adr/0003-persistent-replay-state.md). State is bound to one pairing and endpoint role,
has a clock high-water mark and hard capacity, and stores only request IDs/nonces or response
digests through the request expiry. Opening missing state never silently creates an empty store.
The in-memory guard is for deterministic tests only.

On Android, [`ADR 0004`](adr/0004-android-pairing-state.md) makes the verified public pairing record
and phone request-replay state one atomic, non-backed-up app-private storage unit. Native request
verification uses the identifiers and desktop signing key loaded from that record, then durably
consumes the request before returning it to any authorization path. Pairing deletion makes the
scope unavailable; it never recreates an empty replay set.

On iOS, [`ADR 0023`](adr/0023-ios-pairing-replay-lifecycle.md) applies the same verify-before-consume
rule to strict canonical-CBOR state with exclusive locking, full persistence, and atomic
replacement. Consumption remains durable after cancellation, authentication failure,
backgrounding, disconnect, or response loss.

## Encoding

Protocol payloads use fixed-length canonical CBOR arrays and reject unknown or extra fields. Signed
envelopes contain the canonical payload bytes and a fixed-width low-S P-256 ECDSA signature. JSON
exists only as a public test-vector container and is never signed.

QR transport framing is specified by [`ADR 0005`](adr/0005-qr-framing.md). Each textual frame has a
strict prefix and unpadded base64url canonical-CBOR body binding a random transfer ID, complete
message digest, index, count, total length, and chunk. Assemblies are bounded to 65,536 bytes, 128
frames, 600 bytes per chunk, and 30 seconds from the first accepted frame. Identical duplicates and
out-of-order frames are accepted; conflicting duplicates, timeout, clock rollback, invalid layout,
length mismatch, or digest mismatch poison the assembly until explicit reset. Framing integrity is
not authentication; the completed message still passes the strict signed protocol parser.

On Android, CameraX and the bundled ML Kit QR detector feed candidate strings directly to the native
reassembler. Unrelated codes are ignored. A different valid transfer cannot evict the active one;
malformed candidate frames, timeout, cancellation, lifecycle loss, or protocol verification failure
close the scan and clear partial or completed buffers. The capture prototype accepts only a complete
canonical signed pairing offer and returns no protocol bytes to Rust or JavaScript.

On iOS, AVFoundation feeds candidates to the same framing and canonical-message validation and
Core Image renders responses. Candidates and decoded protocol messages remain native and never
become Tauri command values.

The response file key is encrypted to the request's one-time P-256 session key with a fresh phone
session key, HKDF-SHA256, and ChaCha20-Poly1305. Its AEAD context and phone signature bind both
paired identifiers, request ID and digest, response nonce, and both session participants.

## Standard age integration

[`ADR 0010`](adr/0010-reference-age-state-machines.md) maps `age1phone` recipients to the standard
`recipient-v1` plugin state machine and maps public phone identity stubs to `identity-v1`. Unknown
stanza tags are ignored at the `identity-v1` input boundary; malformed supported stanzas are rejected.
`recipient-v1` wraps file keys using public keys only. `identity-v1` returns a file key only after
fresh phone authorization and durable response consumption. Protocol payloads and stanza bodies
never appear as raw content in age callback messages; the QR request callback displays only the
rendered QR and its public digest.

New pairing-specific recipients use the v2 private selector specified by
[`ADR 0012`](adr/0012-private-stanza-selection.md). The recipient payload binds the phone identity,
paired desktop selection public key, and identity ID. Each v2 stanza carries a second authenticated ciphertext
that the paired desktop can open to select the correct identity and stanza before any QR or phone
authorization. The selection HKDF/AEAD domain is independent from the phone file-key domain and the
selector is bound to the complete encrypted file-key body. Legacy v1 stanzas remain supported only
when exactly one phone identity and one v1 stanza are present.

## Standard p256tag extension

[ADR 0026](adr/0026-native-tagged-recipients.md) adds `p256tag` to the supported stanza allowlist;
protocol version 2, algorithm suite 1, canonical arrays, signatures and replay scopes do not change.
The complete standard stanza (two arguments, canonical 4-byte selector and 65-byte uncompressed
P-256 enc, 32-byte body) is signed inside the existing request. Structural rejection precedes any
private state, network or biometric operation. Unknown age stanza tags remain ignored.

HPKE base mode uses DHKEM(P-256, HKDF-SHA256), HKDF-SHA256, ChaCha20-Poly1305,
`info = age-encryption.org/p256tag`, empty AAD and the derived sequence-zero nonce. The public tag
is HKDF-Extract-SHA256(`salt = info`, `ikm = enc || SHA256(compressed recipient)[:4]`)[:4].
The phone uses its hardware ECDH identity and fresh native authorization; a short tag match never
replaces HPKE authentication. Old mobile parsers strictly reject this new stanza without fallback.

Tag ciphertext binds the phone public key, while each unwrap still binds its current authorized
pairing and one-time response session. A new pairing to the same surviving phone identity can
therefore access old tag ciphertext; the phone v2 replacement restriction below applies to phone
v2 ciphertext. No automatic migration or state re-encoding occurs.

### Additive P-256 tag revision (Beta 4)

The desktop and mobile endpoints also accept `p256tagv2` under the existing pairing and
suite 1 envelope. The stanza name is signed along with both arguments and the body. Use
`age-encryption.org/p256tagv2` for both the selector's HKDF-Extract salt and HPKE info.
Append the full 32-byte SHA-256 digest of the compressed P-256 recipient to `enc` for
extraction. The selector is still the first four output bytes. All other structural and
HPKE parameters are as above. Dispatch exclusively on the stanza name. The frozen
`p256tag` format and its eleven-vector baseline retain their original semantics.

This extension follows the released [age 1.4.0](https://github.com/FiloSottile/age/blob/v1.4.0/tag/tag.go)
and [rage 0.13.0](https://github.com/str4d/rage/blob/v0.13.0/age/src/native/tag.rs)
implementations. The corresponding [C2SP revision](https://github.com/C2SP/C2SP/pull/402) is a proposal.

Both the desktop plugin and phone app need Beta 4 to open `p256tagv2`. Beta 3 supports only
`p256tag` for tag recipients. Its desktop ignores the new stanza name at the age boundary,
and its phone rejects it inside a signed request. The new format requires no change to the
address, keys, public identity stub or pairing. Existing ciphertext needs no conversion. Every successful
phone unwrap still requires fresh native verification.

The separate `age1tagpq1…` recipient requires an ML-KEM-768 key as well as P-256 and hybrid
decapsulation. Current identity provisioning and hardware operations supply only P-256.
Neither hybrid stanza revision is an endpoint capability.

## BLE

BLE remains unavailable pending a separately reviewed native implementation. The intended transport
carries the same application messages after mutually authenticated ephemeral key agreement.
Advertisements, OS-level BLE pairing, device names, and MAC addresses remain discovery hints, never
authentication inputs.

## Common stream transport

[`ADR 0016`](adr/0016-common-transport-and-adb-alpha.md) defines a protocol-independent, one-shot
stream envelope for ADB and other byte streams. The owner-only foreground Wi-Fi experiment in
[`ADR 0018`](adr/0018-owner-only-foreground-wifi-poc.md) carries unwrap through the same envelope
without changing any signed message. Its random session ID, purpose, direction, and
length fields prevent accidental stream confusion and bound allocation; they are not signed peer
identity. Pairing offers, pairing responses, unwrap requests, and unwrap responses remain unchanged
canonical signed messages. A transport failure never permits replay rollback, cached authorization,
or a weaker cryptographic path.

[`ADR 0021`](adr/0021-wifi-discovery-and-pairing.md) adds a separate fixed-width UDP discovery
exchange that completes before the common stream session and before a signed offer or request is
created. Existing-pairing discovery responses are signed by the paired phone key; pairing discovery
is an untrusted route hint because no phone key is trusted yet. Neither form changes or authorizes
the application protocol.

## Lifecycle and compatibility

The experimental version 2 paired recipient binds the phone identity and desktop selection public
key. Phone replacement, TPM invalidation, desktop revocation, and re-pairing therefore do not make
old ciphertext usable through the new pairing. [`ADR 0017`](adr/0017-lifecycle-and-recovery.md)
requires an independent recipient to recover and re-encrypt retained data; it never migrates a
private key or replay scope.

Beta 3 and Beta 4 target the frozen baseline. Beta 1 (`c73b289`) and Beta 2 (`e08d631`) predate it.
Both earlier releases use protocol v2, suite 1. Beta 2 did not change the protocol.
All four releases are for **limited technical testing**.
The policy below applies to **prerelease versions before protocol freeze**;
it does not relabel Beta as Alpha or establish production-secret support.

### Prerelease compatibility policy

Before an explicitly declared freeze baseline, cross-version interoperability, automatic state
migration, downgrade compatibility and continued access through old pairings are not promised.
Clearly announced breaking updates may require updating both endpoints, re-pairing and independent
recovery followed by re-encryption. A release must identify affected versions and formats, required
update order, effects on retained ciphertext and recovery steps before upgrade. Verify independent
recovery before deleting required keys or state; explicitly disposable data may instead be discarded.

Unsupported messages and state must fail closed without silent reinterpretation, empty replay-store
replacement, authorization caching or weaker key custody. Incompatible wire or state semantics
require a distinguishable version identifier. A breaking-update notice never replaces full pairing
fingerprint comparison, fresh phone verification or native destructive-action confirmation.

Version 1 protocol messages and state remain rejected without migration as specified by
[ADR 0014](adr/0014-split-desktop-key-protocol-v2.md). This is separate from the restricted legacy
phone v1 stanza support above and from the standard age interface named `identity-v1`. No published
Beta requires a protocol-v1-to-v2 migration. Existing rejection behavior is retained; this policy
neither adds migration code nor removes legacy stanza support.

### Freeze scope and future changes

The freeze record identifies the immutable source, normative specification and public-vector set.
Stable commitments start at that baseline. The following table defines their scope.

| Surface | Freeze commitment |
| --- | --- |
| Signed pairing, request and response messages | Canonical encoding, field types and bounds, suites, key roles, signature/digest domains, binding, expiry and rejection semantics |
| Recipient and stanza formats | Encodings, cryptographic contexts, selection/ambiguity rules and the explicit supported set, including the policy for legacy phone stanzas and `p256tag` |
| Public identity stub | Public schema, key-role binding and validation; it does not guarantee private state portability |
| Private pairing, key metadata, locator, journal and replay storage | Separate format/version decisions; byte layouts are not implicitly frozen by wire v2. Durable consumption, fail-closed uncertainty and key-custody invariants remain mandatory |
| QR/stream framing and discovery | Separate specifications and version identifiers; freeze only when explicitly included. Transport changes never authorize unwrap or weaken signed-message validation |
| Product CLI, setup JSON and packaging | Separate product contracts; no stability or platform-support promise follows solely from protocol freeze |

The baseline must specify the supported endpoint/recipient capabilities: the same protocol number
does not imply support for every stanza extension. Old mobile parsers reject `p256tag` even though
its introduction did not change protocol v2. No capability-negotiation mechanism is required by
this policy. After freeze, preserve the frozen semantics; incompatible revisions use a new version
identifier and an explicit transition policy rather than redefining the frozen version.

### Completed freeze acceptance

The [decision record](protocol-v2-freeze-preparation.md#freeze-assessment--2026-11-07) accepts
G1–G5. It binds the independent source review and O1 closure, D1–D5 specification and vectors,
Android and iPhone cancellation/replay evidence, and the Alpha 5 upgrade and recovery case.
The tested update preserved the existing pairing. Deliberate replacement of that pairing
required independent recovery and re-encryption of retained phone-format ciphertext.

Protocol freeze commits to format and semantics, not production readiness. New release artifacts
still require source/signature/hash binding and scoped exact-package acceptance. Second-device-family,
AP-roaming, broad multi-device lifecycle, QR transport, public signing and external-user readiness
remain platform or distribution gates in the [roadmap](roadmap.md#before-expanding-support). Missing coverage alone does not
block wire freeze; a discovered defect in binding, authorization, parsing or durable consumption
must still be resolved before freezing the affected semantics or releasing the affected path.
