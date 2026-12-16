import CryptoKit
import Foundation

// Public metadata only; no hardware operation or production software-key fallback.
struct IdentityPublicMetadata {
    let identityId: Data
    let recipient: String
    let identityPublicKey: Data
    let signingPublicKey: Data
}

// The macOS runner may reject iOS Data Protection even on a new private file.
// Only substitute the device attribute call. Keep the store's real file I/O.
enum DeviceFileProtection {
    static var failNextWrite = false

    static func apply(_ protection: FileProtectionType, to url: URL) throws {
        precondition(protection == .complete)
        let attributes = try FileManager.default.attributesOfItem(atPath: url.path)
        precondition(attributes[.posixPermissions] as? Int == 0o600)
        if failNextWrite {
            failNextWrite = false
            throw CocoaError(.fileWriteNoPermission)
        }
    }
}

@main struct Harness {
    static func checkStoredPairing(_ transcript: VerifiedPairingTranscript, signedRequest: Data, now: UInt64) throws {
        let offer = transcript.offer
        let identity = transcript.identity
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        // Exercise the production store in a temporary host directory. Device file
        // protection and native confirmation UI still need physical acceptance.
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let request = try OfflineEnvelopeCrypto.verifyRequest(signedRequest,
            desktopId: offer.desktopId, identityId: identity.identityId,
            desktopSigningKey: offer.desktopSigningPublicKey, nowUnix: now)
        let scope = Data("age-plugin-phone/ios-pairing-state-scope/v2".utf8)
            + Data([0]) + offer.desktopId + identity.identityId
        let file = root.appendingPathComponent(Data(SHA256.hash(data: scope)).hex + ".cbor")
        let store = PairingStateStore(root: root)
        var confirmation = NativeConfirmation()
        var cancelled = false
        let token = confirmation.begin { accepted in
            guard accepted else { cancelled = true; return }
            _ = try! store.create(transcript: transcript, nowUnix: now)
        }!
        confirmation.cancel()?()
        confirmation.take(token)?(true)
        precondition(cancelled && !confirmation.owns(token) && !FileManager.default.fileExists(atPath: file.path))

        let consumed = try StrictCBOR.encode(.array([
            .unsigned(2), .bytes(offer.desktopId), .bytes(identity.identityId),
            .text(offer.desktopLabel), .text(identity.recipient),
            .bytes(try TaggedRecipientCrypto.compressedSigning(offer.desktopSigningPublicKey)),
            .bytes(try RecipientEncoding.compressed(offer.desktopSelectionPublicKey)),
            .bytes(identity.signingPublicKey), .bytes(offer.digest), .bytes(transcript.fingerprint),
            .unsigned(now), .unsigned(now), .unsigned(1_024),
            .array([.array([.bytes(request.requestId), .bytes(request.nonce), .unsigned(request.expiresAtUnix)])])
        ]))
        let handle = try store.create(transcript: transcript, nowUnix: now)
        let fresh = PairingStateStore(root: root)
        let saved = try fresh.record(desktopId: offer.desktopId, identityId: identity.identityId)
        precondition(saved.transcriptFingerprint == transcript.fingerprint)
        precondition(saved.offerDigest == offer.digest && saved.recipient == identity.recipient)
        let items = try fresh.summaries(identityId: identity.identityId)
        precondition(items.count == 1 && items[0].handle == handle)
        let first = try fresh.verifyAndConsume(signedRequest, nowUnix: now)
        precondition(first.request.digest == request.digest)
        let persisted = try Data(contentsOf: file)
        precondition(persisted == consumed)
        var fields = try StrictCBOR.decode(persisted).exactArray(14)
        let reopened = PairingStateStore(root: root)
        do {
            _ = try reopened.create(transcript: transcript, nowUnix: now)
            preconditionFailure("duplicate confirmation replaced a pairing")
        } catch PairingStoreError.exists {}
        do {
            _ = try reopened.verifyAndConsume(signedRequest, nowUnix: request.expiresAtUnix + 1)
            preconditionFailure("expired request reached replay consumption")
        } catch OfflineProtocolError.expired {}
        let unchanged = try Data(contentsOf: file)
        precondition(unchanged == consumed)
        // A retry must be fresh on both axes. Reopen the store for every
        // attempt, including collisions on just one field of a consumed entry.
        var otherId = request.requestId
        var otherNonce = request.nonce
        otherId[otherId.startIndex] ^= 1
        otherNonce[otherNonce.startIndex] ^= 1
        for (id, nonce) in [(request.requestId, request.nonce), (otherId, request.nonce),
                            (request.requestId, otherNonce)] {
            var stored = fields
            stored[13] = .array([.array([.bytes(id), .bytes(nonce), .unsigned(request.expiresAtUnix)])])
            let before = try StrictCBOR.encode(.array(stored))
            try before.write(to: file)
            do {
                _ = try PairingStateStore(root: root).verifyAndConsume(signedRequest, nowUnix: now)
                preconditionFailure("consumed request ID or nonce accepted")
            } catch PairingStoreError.replay {}
            let afterReplay = try Data(contentsOf: file)
            precondition(afterReplay == before, "consumed record was replaced")
        }
        for capacity: UInt64 in [0, 16_385, UInt64(Int.max) + 1, UInt64.max] {
            fields[12] = .unsigned(capacity)
            let corrupt = try StrictCBOR.encode(.array(fields))
            try corrupt.write(to: file)
            let reopened = PairingStateStore(root: root)
            do {
                _ = try reopened.verifyAndConsume(signedRequest, nowUnix: now)
                preconditionFailure("corrupt capacity accepted")
            } catch PairingStoreError.malformed {}
            let after = try Data(contentsOf: file)
            precondition(after == corrupt, "corrupt record was replaced")
        }
        // Protection runs after rename. Neither operation may report success
        // on failure, nor may reopening forget an already consumed request.
        let faultRoot = root.appendingPathComponent("protection-failure", isDirectory: true)
        try FileManager.default.createDirectory(at: faultRoot, withIntermediateDirectories: true)
        let faultStore = PairingStateStore(root: faultRoot)
        _ = try faultStore.create(transcript: transcript, nowUnix: now)
        DeviceFileProtection.failNextWrite = true
        do {
            let newRoot = root.appendingPathComponent("new-pairing", isDirectory: true)
            try FileManager.default.createDirectory(at: newRoot, withIntermediateDirectories: true)
            _ = try PairingStateStore(root: newRoot).create(transcript: transcript, nowUnix: now)
            preconditionFailure("pairing succeeded despite protection failure")
        } catch PairingStoreError.storage {}
        precondition(!DeviceFileProtection.failNextWrite)
        DeviceFileProtection.failNextWrite = true
        do {
            _ = try faultStore.verifyAndConsume(signedRequest, nowUnix: now)
            preconditionFailure("request returned despite protection failure")
        } catch PairingStoreError.storage {}
        precondition(!DeviceFileProtection.failNextWrite)
        do {
            _ = try PairingStateStore(root: faultRoot).verifyAndConsume(signedRequest, nowUnix: now)
            preconditionFailure("replayed request accepted after protection failure")
        } catch PairingStoreError.replay {}
        print("Swift pairing store round trip, protection failure, duplicate confirmation, expiry and replay checks passed")
    }

    static func main() throws {
        let root = URL(fileURLWithPath: CommandLine.arguments[1])
        func json(_ name: String) throws -> [String: Any] {
            try JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent(name))) as! [String: Any]
        }
        func b64(_ text: String) -> Data { Data(base64Encoded: text + String(repeating: "=", count: (4-text.count%4)%4))! }
        func hex(_ text: String) -> Data {
            let chars = Array(text)
            return Data(stride(from: 0, to: chars.count, by: 2).map { UInt8(String(chars[$0...$0+1]), radix: 16)! })
        }
        func scalar(_ n: Int) -> Data { Data(repeating: 0, count: 31) + Data([UInt8(n)]) }
        func equal(_ left: Data, _ right: Data, _ label: String) {
            precondition(left == right, label)
        }
        func signature(_ bytes: Data, key: P256.Signing.PublicKey, domain: String) throws -> Data {
            let (payload, sig) = try ProtocolBounds.decodeEnvelope(bytes)
            equal(try OfflineEnvelopeCrypto.encodeSigned(payload, signature: sig), bytes, "signed envelope bytes")
            try OfflineEnvelopeCrypto.verify(key: key, domain: Data(domain.utf8), payload: payload, signature: sig)
            return payload
        }
        let pairing = try json("pairing-transcript-v2.json")
        let offer = try OfflineEnvelopeCrypto.verifyPairingOffer(b64(pairing["signed_offer_base64"] as! String))
        equal(offer.digest, b64(pairing["offer_digest_base64"] as! String), "offer digest")
        equal(try TaggedRecipientCrypto.compressedSigning(offer.desktopSigningPublicKey), b64(pairing["desktop_signing_public_key_base64"] as! String), "desktop signing role")
        equal(try RecipientEncoding.compressed(offer.desktopSelectionPublicKey), b64(pairing["desktop_selection_public_key_base64"] as! String), "desktop selection role")
        let phoneSigning = try P256.Signing.PrivateKey(rawRepresentation: scalar(2)).publicKey
        let identity = try P256.KeyAgreement.PrivateKey(rawRepresentation: scalar(3))
        let identityText = try RecipientEncoding.encode(identity.publicKey)
        precondition(identityText == pairing["recipient"] as! String)
        let metadata = IdentityPublicMetadata(identityId: hex(pairing["identity_id_hex"] as! String),
            recipient: identityText, identityPublicKey: try RecipientEncoding.compressed(identity.publicKey),
            signingPublicKey: try TaggedRecipientCrypto.compressedSigning(phoneSigning))
        let pairingBytes = b64(pairing["signed_response_base64"] as! String)
        let pairingPayload = try signature(pairingBytes, key: phoneSigning, domain: "age-plugin-phone/pairing-response-signature/v2")
        equal(try OfflineEnvelopeCrypto.pairingResponsePayload(offer: offer, identity: metadata,
            nonce: hex(pairing["response_nonce_hex"] as! String)), pairingPayload, "pairing response bytes")
        // The offer fixture already covers equal desktop roles. Exercise all other
        // collisions with valid points and matching canonical identity recipients.
        let desktopSigning = try TaggedRecipientCrypto.compressedSigning(offer.desktopSigningPublicKey)
        let desktopSelection = try RecipientEncoding.compressed(offer.desktopSelectionPublicKey)
        let collisions = [
            (desktopSigning, metadata.signingPublicKey), (desktopSelection, metadata.signingPublicKey),
            (metadata.identityPublicKey, desktopSigning), (metadata.identityPublicKey, desktopSelection),
            (metadata.identityPublicKey, metadata.identityPublicKey)
        ]
        for (agreement, signing) in collisions {
            let conflicting = IdentityPublicMetadata(identityId: metadata.identityId,
                recipient: try RecipientEncoding.encode(TaggedRecipientCrypto.publicKey(agreement)),
                identityPublicKey: agreement, signingPublicKey: signing)
            do {
                _ = try OfflineEnvelopeCrypto.pairingResponsePayload(offer: offer, identity: conflicting,
                    nonce: hex(pairing["response_nonce_hex"] as! String))
                preconditionFailure("pairing response accepted overlapping long-term key roles")
            } catch OfflineProtocolError.malformed {}
        }
        let otherKey = try P256.KeyAgreement.PrivateKey(rawRepresentation: scalar(9)).publicKey
        let otherBytes = try RecipientEncoding.compressed(otherKey)
        for other in [
            IdentityPublicMetadata(identityId: Data(repeating: 0, count: 16), recipient: identityText,
                identityPublicKey: metadata.identityPublicKey, signingPublicKey: metadata.signingPublicKey),
            IdentityPublicMetadata(identityId: metadata.identityId, recipient: identityText,
                identityPublicKey: otherBytes, signingPublicKey: metadata.signingPublicKey),
            IdentityPublicMetadata(identityId: metadata.identityId, recipient: identityText,
                identityPublicKey: metadata.identityPublicKey, signingPublicKey: otherBytes)
        ] {
            do {
                _ = try OfflineEnvelopeCrypto.verifyPairingTranscript(offer: offer, identity: other, response: pairingBytes)
                preconditionFailure("accepted a response for different phone metadata")
            } catch {}
        }
        let otherSignature = try OfflineEnvelopeCrypto.lowSSignature(
            P256.Signing.PrivateKey(rawRepresentation: scalar(9)).signature(
                for: Data("age-plugin-phone/pairing-response-signature/v2".utf8) + Data([0]) + pairingPayload
            ).rawRepresentation)
        let wrongSigner = try OfflineEnvelopeCrypto.encodeSigned(pairingPayload, signature: otherSignature)
        do {
            _ = try OfflineEnvelopeCrypto.verifyPairingTranscript(offer: offer, identity: metadata, response: wrongSigner)
            preconditionFailure("accepted another phone's signature over the expected payload")
        } catch OfflineProtocolError.signature {}
        let paired = try OfflineEnvelopeCrypto.verifyPairingTranscript(offer: offer, identity: metadata, response: pairingBytes)
        equal(paired.fingerprint, b64(pairing["fingerprint_base64"] as! String), "transcript fingerprint")
        equal(paired.response, pairingBytes, "verified pairing response")
        let offline = try json("offline-envelope-v2.json")
        try checkStoredPairing(paired,
            signedRequest: b64(offline["signed_request_base64"] as! String),
            now: (offline["now_unix"] as! NSNumber).uint64Value)

        for name in ["offline-envelope-v2.json", "p256tag-envelope-v2.json", "p256tagv2-envelope-v2.json", "phone-v2-envelope.json"] {
            let vector = try json(name)
            let request = try OfflineEnvelopeCrypto.verifyRequest(b64(vector["signed_request_base64"] as! String),
                desktopId: offer.desktopId, identityId: metadata.identityId,
                desktopSigningKey: offer.desktopSigningPublicKey, nowUnix: (vector["now_unix"] as! NSNumber).uint64Value)
            equal(request.digest, b64(vector["request_digest_base64"] as! String), "request digest " + name)
            let (version, ephemeral, _) = try TaggedRecipientCrypto.parse(request.stanza)
            let secret = try identity.sharedSecretFromKeyAgreement(with: ephemeral)
            let opened: Data
            if let tagVersion = P256Tag.Version(rawValue: request.stanza.tag) {
                opened = try P256Tag.open(version: tagVersion, secret: secret, recipient: identity.publicKey,
                    arguments: request.stanza.arguments, body: request.stanza.body)
            } else {
                opened = try TaggedRecipientCrypto.openPhone(stanza: request.stanza, secret: secret, recipient: identity.publicKey)
            }
            equal(opened, hex(vector["file_key_hex"] as! String), "recipient opening " + name)
            if version != 3 {
                var body = request.stanza.body; body[0] ^= 1
                let tampered = RecipientStanza(tag: request.stanza.tag, arguments: request.stanza.arguments, body: body)
                var rejected = false
                do { _ = try TaggedRecipientCrypto.openPhone(stanza: tampered, secret: secret, recipient: identity.publicKey) }
                catch { rejected = true }
                precondition(rejected, "tampered file-key AEAD")
            }
            let responsePayload = try signature(b64(vector["signed_response_base64"] as! String), key: phoneSigning,
                domain: "age-plugin-phone/unwrap-response-signature/v2")
            equal(try OfflineEnvelopeCrypto.responsePayload(request: request, fileKey: opened,
                session: P256.KeyAgreement.PrivateKey(rawRepresentation: scalar(vector["phone_session_scalar"] as! Int)),
                responseNonce: hex(vector["response_nonce_hex"] as! String)), responsePayload, "response AEAD and payload " + name)
        }
        // The phone also verifies its own signed pairing response before confirmation.
        let negatives = try json("protocol-rejections-v2.json")
        var count = 0
        let rejectionCases = negatives["cases"] as! [[String: Any]]
        precondition(rejectionCases.count == 39)
        for test in rejectionCases {
            let target = test["target"] as! String
            precondition(["offer", "pairing_response", "request", "response"].contains(target))
            // Validate the corpus independently of production protocol rejection. High-S
            // cases must normalize to valid signatures; semantic mutations stay correctly signed.
            let name = test["name"] as! String
            var encoded = b64(test["encoded_base64"] as! String)
            if name.hasSuffix("_trailing") { encoded.removeLast() }
            let (payload, rawSignature) = try ProtocolBounds.decodeEnvelope(encoded)
            let normalized = try OfflineEnvelopeCrypto.lowSSignature(rawSignature)
            precondition((normalized != rawSignature) == name.hasSuffix("_high_s"))
            let domains = ["offer": "pairing-offer", "pairing_response": "pairing-response",
                           "request": "unwrap-request", "response": "unwrap-response"]
            let signer = target == "offer" || target == "request" ? 1 : (name == "pairing_response_reused_roles" ? 7 : 2)
            let key = try P256.Signing.PrivateKey(rawRepresentation: scalar(signer)).publicKey
            let domain = Data(("age-plugin-phone/" + domains[target]! + "-signature/v2").utf8) + Data([0])
            let sig = try P256.Signing.ECDSASignature(rawRepresentation: normalized)
            precondition(key.isValidSignature(sig, for: domain + payload), name)
            guard target != "response" else { continue }
            precondition(test["accept"] as! Bool == false)
            var rejected = false
            do {
                let bytes = b64(test["encoded_base64"] as! String)
                if target == "offer" { _ = try OfflineEnvelopeCrypto.verifyPairingOffer(bytes) }
                else if target == "pairing_response" {
                    _ = try OfflineEnvelopeCrypto.verifyPairingTranscript(offer: offer, identity: metadata, response: bytes)
                }
                else { _ = try OfflineEnvelopeCrypto.verifyRequest(bytes, desktopId: offer.desktopId,
                    identityId: metadata.identityId, desktopSigningKey: offer.desktopSigningPublicKey, nowUnix: 1_000_000) }
            } catch { rejected = true }
            precondition(rejected, test["name"] as! String)
            count += 1
        }
        precondition(count == 27)
        print("Swift production pairing, four envelope fixtures and \(count) rejection cases passed")
    }
}
