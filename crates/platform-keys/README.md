# age-plugin-phone-platform-keys

Windows TPM and macOS CryptoKit Secure Enclave desktop key custody.

Always include a verified independent recovery recipient when encrypting;
this project is provided as-is without a third-party security audit.
TPM and Secure Enclave key custody
do not guarantee desktop replay snapshot freshness on either platform.

On macOS 14 or later, the desktop plugin uses Secure Enclave on Apple Silicon
and Intel Macs with the Apple T2 Security Chip. Only Apple Silicon has a
prebuilt package. Cargo builds `native/Keys.swift` into a static bridge with
`xcrun swiftc` (Xcode or Command Line Tools required). On Intel, set
`MACOSX_DEPLOYMENT_TARGET=14.0` for the build so the executable loads the
system Swift runtime. See the [tested configurations](https://biulight.github.io/age-plugin-phone/support).

`MacosSigner` and `MacosKeyAgreement` expose separate operation interfaces, generated
only through CryptoKit Secure Enclave types with `WhenUnlockedThisDeviceOnly` and
`privateKeyUsage`. They have no software fallback. Their opaque encrypted references
must be kept in protected local metadata and must not be logged. References are
not exportable private scalars. Removing a reference is local cleanup, not destruction
of all copies or phone-side revocation. Phone unwrap always needs fresh phone verification.

Ordinary tests do not generate hardware keys. The ignored native test can be run
explicitly on real hardware with `cargo test -p age-plugin-phone-platform-keys
native_roles_prehash_ecdh_and_reopen --locked -- --ignored`.
The separate `macos-key-probe` example and `scripts/macos-cargo-probe` remain M0
research tools, never product operation interfaces.

See [the repository](https://github.com/biulight/age-plugin-phone) for architecture,
installation and hardware test evidence.
