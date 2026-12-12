# ADR 0025: macOS desktop Secure Enclave and storage boundary

The desktop CLI is distributed through Cargo. The Data Protection Keychain experiment
required an entitlement unavailable to that source-installed binary. The platform
keys crate therefore uses a statically linked Swift bridge to CryptoKit. The
deployment floor is macOS 14. See the [support page](../manual/support.md) for the
hardware used for testing.

Create separate Secure Enclave P-256 keys for signing and selection. Operation-specific
wrappers enforce role separation. The keys use `WhenUnlockedThisDeviceOnly` and
`privateKeyUsage`. Desktop Touch ID is not required. Each phone unwrap still requires
fresh native phone verification.

Store the encrypted Secure Enclave references and both public keys in signed `APSE2`
metadata. On reopen, validate the references, public keys, desktop binding and
private operations. Fail on partial state. A copied reference can still work on the
same Mac; phone-side revocation is authoritative. Local cleanup removes the exact
references owned by the pairing.

Private state belongs under the protected application support directory. Descriptor-relative
file operations, exclusive locking and durable pending markers protect state changes.
See the [desktop restore boundary](../threat-model.md#desktop-replay-persistence-and-restore-boundary)
for the limits of same-machine snapshot freshness.

Old `APDK2` software keys cannot be imported into Secure Enclave. Recover retained
files using the old path or an independent recovery recipient, pair the new hardware,
then re-encrypt and verify recovery before revoking the old pairing.

## Primary references

- [Apple: Protecting keys with the Secure Enclave](https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave)
- [Apple: TN3137, On Mac keychains](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains)
- [Apple: Sharing access to keychain items](https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps)
- [Apple: Storing CryptoKit keys, encrypted Secure Enclave representations](https://developer.apple.com/documentation/cryptokit/storing-cryptokit-keys-in-the-keychain)
- [Apple: Secure Enclave key reconstruction](https://developer.apple.com/documentation/cryptokit/secureenclave/p256/keyagreement/privatekey/init%28datarepresentation%3A%29)
