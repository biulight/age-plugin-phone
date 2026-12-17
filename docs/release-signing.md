# Prerelease signing setup

This runbook configures the credentials consumed by
`.github/workflows/alpha-release.yml`. Distribution signing is separate from the protocol key
boundary: Windows release signing never substitutes for the desktop TPM keys, and Android APK
signing never substitutes for the phone StrongBox identity and response-signing keys.

The workflow uses two protected GitHub environments. `alpha-release` contains the signing
configuration and is used only by the Windows and Android signing jobs. `alpha-release-publish`
has the same required-reviewer protection but **no signing secrets or variables**; it is used only
to promote a physically verified candidate. Configure both environments before dispatching a
candidate. Both signing modes require a protected `main` dispatch and
[successful full CI for the exact checkout](crates-io-release.md#workflow-and-trust-boundary).
Require every mandatory CI job to pass in **one attempt**. If the successful
push checked only documentation or the last successful attempt reran only
failed jobs, dispatch **CI** on `main` with that full `expected_commit`.
Wait for all platform checks and record the CI run ID and attempt before
signing. A missing or failed push still blocks release.

## Signed Android acceptance build

For an in-place phone acceptance update, dispatch `alpha-release.yml` on `main`
with its full `expected_commit` and `acceptance_only=true`. This mode validates the checkout
SHA and manifest versions, builds only Android using the existing `alpha-release` signing
configuration, and uploads a 30-day `android-acceptance` Actions artifact. Windows and publication
jobs are skipped; no tag or GitHub release is created. The default remains the existing release
mode. Environment protection rules still apply.

Verify the APK signature and compare its signer certificate with the installed APK before
`adb install -r`. Do not uninstall or substitute a debug signature to bypass a mismatch: that
would jeopardize the existing phone identity and pairings. Build success does not replace
physical acceptance or fresh native verification. Signing secrets remain in the CI environment.

## Windows test signing certificate chain

The pre-commercial RC workflow uses a private test root CA and one persistent code-signing leaf
certificate. It proves that the selected executable was signed by the configured test key and was
not modified afterward. Windows does not trust this private root on an ordinary user machine, so
these packages must be labeled test-signed and must not claim a publicly trusted publisher or
warning-free installation.

Generate the certificate on a controlled Windows workstation with PowerShell. Replace the example
subject with a stable test-only project name; do not use a personal email address or private host
name.

```powershell
$root = New-SelfSignedCertificate `
  -Type Custom `
  -Subject "CN=age-plugin-phone Alpha Test Root" `
  -CertStoreLocation "Cert:\CurrentUser\My" `
  -KeyAlgorithm RSA `
  -KeyLength 3072 `
  -HashAlgorithm SHA256 `
  -KeyExportPolicy Exportable `
  -KeyUsage CertSign,CRLSign,DigitalSignature `
  -TextExtension @("2.5.29.19={critical}{text}ca=1&pathlength=0") `
  -NotAfter (Get-Date).AddYears(5)

$certificate = New-SelfSignedCertificate `
  -Type CodeSigningCert `
  -Subject "CN=age-plugin-phone Alpha Test Signing" `
  -Signer $root `
  -CertStoreLocation "Cert:\CurrentUser\My" `
  -KeyAlgorithm RSA `
  -KeyLength 3072 `
  -HashAlgorithm SHA256 `
  -KeyExportPolicy Exportable `
  -NotAfter (Get-Date).AddYears(2)

$password = Read-Host "PFX password" -AsSecureString
Export-PfxCertificate `
  -Cert $certificate `
  -FilePath ".\age-plugin-phone-alpha-test.pfx" `
  -Password $password `
  -ChainOption EndEntityCertOnly
Export-Certificate `
  -Cert $root `
  -FilePath ".\age-plugin-phone-alpha-test-root.cer"
Export-PfxCertificate `
  -Cert $root `
  -FilePath ".\age-plugin-phone-alpha-test-root-private.pfx" `
  -Password $password `
  -ChainOption EndEntityCertOnly
```

Generate a random PFX password of at least 24 characters in the organization password manager. Do
not pass it as a literal command-line argument or commit it to a script. Back up the root private
key separately so the leaf can be renewed, but never upload the root private key to GitHub. Record
the leaf and root public-certificate SHA-256 fingerprints:

```powershell
$certificateSha256 = [BitConverter]::ToString(
  [Security.Cryptography.SHA256]::Create().ComputeHash($certificate.RawData)
).Replace("-", "")
$certificateSha256
$rootCertificateSha256 = [BitConverter]::ToString(
  [Security.Cryptography.SHA256]::Create().ComputeHash($root.RawData)
).Replace("-", "")
$rootCertificateSha256
```

Encode the PFX without printing it to a shared terminal log:

```powershell
[Convert]::ToBase64String(
  [IO.File]::ReadAllBytes(".\age-plugin-phone-alpha-test.pfx")
) | Set-Content -NoNewline ".\age-plugin-phone-alpha-test.pfx.base64"
[Convert]::ToBase64String(
  [IO.File]::ReadAllBytes(".\age-plugin-phone-alpha-test-root.cer")
) | Set-Content -NoNewline ".\age-plugin-phone-alpha-test-root.cer.base64"
```

Add these values to the protected GitHub `alpha-release` environment:

| Type | Name | Value |
| --- | --- | --- |
| Secret | `WINDOWS_TEST_CERTIFICATE_BASE64` | Contents of the one-line PFX Base64 file |
| Secret | `WINDOWS_TEST_CERTIFICATE_PASSWORD` | PFX password |
| Variable | `WINDOWS_TEST_CERTIFICATE_SHA256` | Registered leaf-certificate SHA-256 fingerprint |
| Variable | `WINDOWS_TEST_ROOT_CERTIFICATE_BASE64` | Contents of the one-line public root CER Base64 file |
| Variable | `WINDOWS_TEST_ROOT_CERTIFICATE_SHA256` | Registered root-certificate SHA-256 fingerprint |

Delete both Base64 transport files after provisioning. Keep the root-private PFX only in the
encrypted recovery backup; the workflow never needs it.

The workflow validates that the PFX contains exactly one currently valid code-signing certificate
with a private key, binds both certificates to their registered SHA-256 fingerprints, and requires
the leaf to form an exact two-certificate chain to the configured private root. It signs by
certificate thumbprint, not by putting the PFX password on the `signtool` command line. The root is
used only with .NET's in-memory custom-root validation and is never installed in a Windows trust
store. An unconditional cleanup removes the imported leaf certificate and temporary files.

Release verification requires SignTool to validate the Authenticode content and signature and to
reject only the untrusted private root, then separately validates the complete chain against that
root in memory. Release evidence records this limited trust scope. A user who has not explicitly
installed the public test root still sees the normal Windows warning for an untrusted publisher.

After the first public test-signed GitHub prerelease, apply to
[SignPath Foundation](https://signpath.org/) for the free open-source program. Its current terms
require an actively maintained, documented, already released project whose components use
OSI-approved licenses and contain no proprietary code. If accepted, the signing certificate is
issued to SignPath Foundation and its private key remains in their HSM-backed service. Follow their
required attribution, team-role, privacy, and code-signing-policy documentation before replacing
the test-signing steps. Do not silently treat a SignPath application as approval.

## Android signing key

For direct APK distribution, generate the long-lived app signing key on a controlled workstation.
The same key must sign future APK updates. Do not reuse the Android debug keystore.

```console
keytool -genkeypair \
  -keystore age-plugin-phone-alpha.p12 \
  -storetype PKCS12 \
  -alias age-plugin-phone-alpha \
  -keyalg RSA \
  -keysize 3072 \
  -sigalg SHA256withRSA \
  -validity 10000
```

Generate one random password of at least 24 characters in the organization password manager and use
it for both the PKCS#12 store and key-entry prompts. The workflow keeps separate Gradle variables
because both fields are mandatory, but both secrets contain this same value. Keep at least two
encrypted offline backups of the PKCS#12 file under separate custody. Losing this key prevents
normal upgrades of directly distributed APKs; disclosure permits malicious updates signed as this
application.

Inspect the public certificate and copy its SHA-256 fingerprint into the release credential record:

```console
keytool -list -v \
  -keystore age-plugin-phone-alpha.p12 \
  -storetype PKCS12 \
  -alias age-plugin-phone-alpha
```

Encode the binary PKCS#12 file as one Base64 line without printing it to a shared terminal log:

```console
openssl base64 -A \
  -in age-plugin-phone-alpha.p12 \
  -out age-plugin-phone-alpha.p12.base64
```

Add these secrets to the GitHub `alpha-release` environment:

| Secret | Value |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | Contents of the one-line Base64 file |
| `ANDROID_STORE_PASSWORD` | PKCS#12 store password |
| `ANDROID_KEY_ALIAS` | Alias selected during key generation |
| `ANDROID_KEY_PASSWORD` | Same password, supplied separately to Gradle for the key entry |
| `ANDROID_CERTIFICATE_SHA256` | Pre-registered SHA-256 certificate fingerprint, with or without colons |

After the secrets have been stored, securely delete the unencrypted Base64 transport file. Retain
the PKCS#12 file only in the approved offline backup locations. The workflow restores it with
owner-only permissions in runner-temporary storage and removes it in an `always()` cleanup step.

Before building, the workflow exports the PKCS#12 public certificate and requires its SHA-256
fingerprint to match `ANDROID_CERTIFICATE_SHA256`. After building, it requires exactly one APK
signer and compares the APK signer's certificate fingerprint with the same registered value. A
missing credential, malformed fingerprint, wrong PKCS#12 file, unexpected signer, or signature
verification failure stops the job without uploading an artifact.

If the application is later distributed through Google Play App Signing, document whether this
PKCS#12 key is the resettable upload key or the app signing key. Never assume that the upload APK
certificate and the certificate on a Play-delivered APK are identical.

## Device checks by release scope

For maintenance releases, verify the signed artifacts together using disposable data.
Check the affected paths, including installation or in-place upgrade, preservation of
the pairing, decryption of retained and new files, cancellation with no output,
a fresh prompt on retry and independent recovery. When pairing or cleanup changes,
exercise the full fingerprint comparison and exact-target cleanup on a disposable pairing.
The [Windows/Android harness](../scripts/p1/README.md) covers a subset of these checks.

For tagged recipients, coordinate compatible desktop and mobile builds. Check the
default `phone` path, legacy `p256tag` and any newly supported format with the
appropriate age and rage clients. Before broadening tag support, verify fresh
authorization on Android StrongBox and iOS Secure Enclave separately. Include
timeouts, backgrounding, wrong-device rejection, restart and replay, and mixed
phone/SE identities where only the matching plugin should prompt.

Client interoperability, native device behavior and caller integration are distinct
claims. Test each advertised integration through that caller. Limit release notes to
the verified scope and document user-facing restrictions. See the
[roadmap](roadmap.md#before-expanding-support) for wider rollout criteria.

## Windows ZIP contents

The ZIP contains the signed executable, `LICENSE`, `vVERSION.md`, the Windows quick start
and Wi-Fi guide, and both PowerShell helpers. Use absolute links to the published manual
in release notes so they also work from the extracted ZIP. Describe candidate-specific
compatibility and upgrade requirements in the versioned notes. The public manual tracks
published releases.

## Candidate dispatch, device checks and publication

From Beta 4 onward, use one full commit SHA for signing, the annotated tag, the
GitHub prerelease and all four crates. Keep `main` at that commit until publication
finishes. Do not carry over artifacts or device results from another build.

1. Prepare the version and user-facing `docs/releases/vVERSION.md` on `dev`.
   Merge into protected `main` and verify full CI for that commit.
   Record the resulting `main` SHA. Run the [registry preflight](crates-io-release.md#dispatch-a-preflight)
   with that SHA and version before publication.
2. On `main`, manually dispatch `Publish test-signed prerelease`, supplying the
   same full SHA in `expected_commit`. The preflight rejects a branch snapshot that is not that SHA,
   inconsistent manifests, a missing release note, or an existing tag or GitHub release.
3. Approve the `alpha-release` signing jobs only after reviewing the candidate and workflow.
   Require both signing jobs to pass. Their versioned packages and four versioned evidence records
   are retained for 30 days.
4. While the `alpha-release-publish` job waits for its separate approval, download the Windows and
   Android artifacts from **that same workflow run**. Independently check the hashes and recorded
   certificate identities, label the Windows package test-signed, and complete the applicable
   [device checks](#device-checks-by-release-scope) against those exact packages.
5. Only after the physical regression passes, approve `alpha-release-publish`. That job has only
   `contents: write` and `actions: read`. It rechecks the candidate commit, full CI,
   version, run/attempt agreement, APK/ZIP hashes, certificate fingerprints,
   ZIP integrity, the executable hash and the Windows in-memory private-root-only
   trust record. It then creates the annotated `vVERSION` tag,
   creates a draft prerelease, uploads the six verified assets, rechecks their remote SHA-256
   digests, and only then makes the prerelease public.
6. After the signing workflow completes successfully, use the same SHA and version
   for [crates.io publication](crates-io-release.md#normal-publication). If `main`
   has moved, stop and resolve the mismatch before proceeding.

Do not manually create or move the final tag, create a release, upload release assets, or mix
packages/evidence from different workflow runs or attempts. A failure before public release remains
fail-closed. A run may only resume a matching, unpublished draft whose provenance marker binds it
to the same candidate and workflow run; never replace an asset or modify a public release.

Each job records the immutable commit, workflow run and attempt, signing certificate identity, exact
artifact hashes, and verification output. Release evidence must not contain private keys, passwords,
keystore contents, key aliases, raw protocol messages, QR contents, stanza bodies, file keys,
plaintext, device serials, or private state paths.
