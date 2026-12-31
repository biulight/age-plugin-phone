# Release builds and Android signing

The manual [binary workflow](../.github/workflows/alpha-release.yml) runs on protected
`main`. It produces an unsigned Windows x64 ZIP, a macOS ARM64 tar.gz,
both versioned installers and a signed Android ARM64 APK.
TPM and StrongBox operations still require the original keys and protocol checks.
Historical releases retain their original test-signature records.

Configure two separate environments restricted to protected `main`. Require
reviewers for both. Only the Android build uses `alpha-release`, which holds the
signing credentials. Only `publish` uses `alpha-release-publish`, which must have
**no signing secrets**. Confirm that both approval rules are actually enforced
before dispatch. Desktop and assembly jobs have read-only access.

Use a clean checkout. The binary and crates workflows reject staged,
unstaged and non-ignored untracked files. The binary workflow checks
before desktop compilation, after Android dependency installation and
before restoring the signing key. It checks again at packaging, assembly
and promotion. Keep build products in ignored paths or outside the checkout.
Stop on unexpected changes and investigate the generating step.

Both workflow modes require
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
configuration, and uploads a 90-day `age-plugin-phone-VERSION-android-acceptance-ATTEMPT` artifact. Desktop builds, assembly and
publication are skipped. No tag or Release is created. Never promote this
artifact or reuse its device results for a full candidate.

Verify the APK signature and compare its signer certificate with the installed APK before
`adb install -r`. Do not uninstall or substitute a debug signature to bypass a mismatch: that
would jeopardize the existing phone identity and pairings. Build success does not replace
physical acceptance or fresh native verification. Signing secrets remain in the CI environment.

## Windows distribution

From Beta 7, Windows builds require no PFX, SignTool, private root or Windows
signing configuration. The packager checks the PE machine, an exact
`NotSigned` status and the CLI version. Assembly and promotion also inspect
the ZIP member for an AMD64 PE32+ header and an empty certificate directory.
Windows may show a SmartScreen warning.
Keep security protections enabled. Verify the ZIP before opening it and the
extracted EXE before execution. SHA-256 checks detect differences from the
recorded bytes. They cannot authenticate the publisher if an entire release
and its published digests are replaced together.

### Windows installer

Use a standard user account on Windows 11 x64 with Windows PowerShell 5.1
or PowerShell 7. The [installer](../install.ps1) installs only the desktop
plugin. It leaves `age`, Shine, ADB, phone updates and `setup` to the user.
Manual installation from the [portable ZIP](windows-beta-quickstart.md)
remains available.

For example, the published Beta 8 entry point is

```powershell
irm -UseBasicParsing https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.ps1 | iex
```

Use the following stable entry point only after v0.1.0 is published as latest.

```powershell
irm -UseBasicParsing https://github.com/biulight/age-plugin-phone/releases/latest/download/install.ps1 | iex
```

These commands immediately execute the remote script. Use them only if you
trust the GitHub Release. For an independent check, save and inspect the
versioned script, compare its SHA-256 against the approved candidate record,
then run the saved script under your normal PowerShell policy. The script
cannot authenticate itself. Never disable SmartScreen or signature policy.

Each published script embeds its release version, including beta and RC
versions. In a fresh session, optional overrides look like this

```powershell
$env:AGE_PLUGIN_PHONE_VERSION = '0.1.0-beta.8'
$env:AGE_PLUGIN_PHONE_INSTALL_DIR = 'C:\Users\Example\Tools\phone'
.\install.ps1
```

An explicit version accepts an optional leading `v`. Supported releases are
`0.1.0-beta.N` starting at 7, `0.1.0-rc.N` starting at 1 and `0.1.0`.
An explicit `latest` resolves a published stable tag once and applies the
same version policy. The installer fetches the checksum list and ZIP from
the same versioned Release.
The repository template requires an explicit version until rendered.

The default directory is `%LOCALAPPDATA%\Programs\age-plugin-phone`. Use a
dedicated, writable local directory outside the default and overridden
configuration roots. Use absolute drive paths without symbolic links or
junctions. The installer checks the installation path and both configuration
paths, including existing parents, before downloading or creating directories.
Do not relocate an existing pairing to accommodate the installer. Use the
portable ZIP if the directory checks cannot establish separation.

The installer verifies the ZIP before reading it, extracts
only the EXE into a temporary directory on the destination volume, checks its
SHA-256 and runs that exact file with `--version` before replacement. Close
running plugin instances before upgrading. On failure, check the old executable
and retain any reported backup. Do not remove pairing or replay files.

The installer leaves PATH unchanged. It reports the first `age-plugin-phone.exe`
and the application PowerShell finds for `age-plugin-phone` without a suffix.
An earlier entry such as a `.cmd` wrapper can change the second result.
Check both paths and use `where.exe age-plugin-phone` in a new shell after
editing your user PATH. Resolve conflicting system or application paths
separately. Restart Shine.
During device acceptance, confirm the running plugin's image path for both
an `age` request and a Shine request while waiting for phone approval.
Compare its SHA-256 with the frozen EXE entry. Shell lookup alone cannot
establish which file another process launched.

## macOS installer

Use the [Mac installation guide](manual/installation/macos.md). The published
Beta 8 script URL is
`https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-beta.8/install.sh`.
Use `https://github.com/biulight/age-plugin-phone/releases/latest/download/install.sh`
only after stable publication. Verify and inspect a saved copy before running
`sh ./install.sh`. A direct pipe executes remote code before user inspection.

The release script embeds its version. Explicit `AGE_PLUGIN_PHONE_VERSION`
accepts the same series as Windows starting at Beta 8. An explicit `latest`
resolves the stable release once. All subsequent downloads use that tag.
Keep the local user-owned `AGE_PLUGIN_PHONE_INSTALL_DIR` separate from
Cargo and configuration. A bin directory below a root with `.crates.toml`
or `.crates2.json` stays reserved even after clearing Cargo environment
overrides. The installer uses system Perl for Unicode path comparisons and
rejects extra access grants, shared write permissions and special file modes.
The script locks a private staging directory, checks
the archive, executable, ad-hoc signature and version, then renames the
verified file on the same volume. It does not edit shell profiles.
On an interrupted installation confirm no installer is active before inspecting
a leftover `.age-plugin-phone.install` folder. Never touch the replay lock.

## Android signing key

Use the existing long-lived PKCS#12 key for every update. Rotating or
regenerating it can prevent an in-place update and jeopardize access to
the phone identity. Keep encrypted backups in separate custody.

The public certificate pin in [candidate.py](../scripts/release/candidate.py)
matches the single signer of the [Beta 6 APK](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6)
(build 1002). Review any pin change separately. Stop on a mismatch with the
registered certificate, installed APK or candidate APK.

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

After the secrets have been stored, securely delete the unencrypted Base64 transport file.
Retain the PKCS#12 file only in the approved offline backup locations.

After approval and dependency installation, both modes recheck the checkout,
protected `main` head, current build run and attempt, original CI and current
full CI before restoring the key. Full candidates also recheck registry
preflight. If the platform jobs need rebuilding, rerun the entire build
including metadata. A platform-only retry with old metadata will stop.
The workflow restores the key with owner-only permissions in runner-temporary
storage and removes it in an `always()` cleanup step.

Before building, the workflow exports the PKCS#12 public certificate and compares
it with both `ANDROID_CERTIFICATE_SHA256` and the public pin. At build, assembly
and promotion, Android SDK Build Tools 36.0.0 verify a single pinned signer,
the release package ID, version name, version code, ARM64 ABI and absence of
debug mode. A missing credential, malformed fingerprint, wrong PKCS#12 file, unexpected signer, or signature
verification failure stops the job without uploading an artifact.

If the application is later distributed through Google Play App Signing, document whether this
PKCS#12 key is the resettable upload key or the app signing key. Never assume that the upload APK
certificate and the certificate on a Play-delivered APK are identical.

## Device checks by release scope

For RC and stable use the [acceptance plan](rc-acceptance.md). Complete
the [independent review](rc-acceptance.md#source-review) before signing.
Keep the [public manual version](documentation-maintenance.md#publication)
on the last verified publication during candidate preparation.

For maintenance releases, verify the exact candidate artifacts together using disposable data.
Check the affected paths, including installation or in-place upgrade, preservation of
the pairing, decryption of retained and new files, cancellation with no output,
a fresh prompt on retry and independent recovery. When pairing or cleanup changes,
exercise the full fingerprint comparison and exact-target cleanup on a disposable pairing.
The [Windows/Android harness](../scripts/p1/README.md) covers a subset of these checks.

From Beta 7, block publication until the [signed Android restart checks](../scripts/g3/android-restart.md)
cover cancellation, verification timeout and Wi-Fi loss on this frozen candidate.
Review the candidate plugin fingerprint match, both phone-local rejection
observations per still-valid request and the fresh decrypt controls. Host
fixtures, a closed connection alone and a process restart without
resubmission leave this gate open.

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

### RC and stable checklist

**RC 1 environment branch restriction resolved on December 19, 2026.**
Independent readback confirmed that `alpha-release` and
`alpha-release-publish` each allow exactly one branch named `main` and
no tags. The existing reviewer and approval settings were preserved.
The environment rules match the branch name. GitHub protects `main`, and
the [binary workflow](../.github/workflows/alpha-release.yml) checks both
`refs/heads/main` and `github.ref_protected` before signing or promotion.

This configuration review did not run a deployment or approve signing.
Before each dispatch, recheck both allowlists, reviewer rules, branch
protection and the workflow guard. Record the results privately and stop
if any check fails. All other release and device checks still apply.

The [RC 1 notes](releases/v0.1.0-rc.1.md) identify `0.1.0-rc.1`.
The RC 1 Android manifest records build `1005`. The public
[RC 1 release evidence](https://github.com/biulight/age-plugin-phone/releases/download/v0.1.0-rc.1/release-evidence.json)
also reports `1005`.

The [v0.1.0 inputs](releases/v0.1.0.md) reserve Android build `1006`.
During preparation, 41 visible binary workflow runs, including failed and
acceptance runs, referenced 38 distinct commits through
[RC 1](https://github.com/biulight/age-plugin-phone/actions/runs/50509542888).
The highest explicit source versionCode was `1005`. Earlier manifests
without an explicit code used version-derived numbering. This inventory
does not establish the contents of every signed APK.

Before signing, refresh the run and attempt inventory. Reconcile all prior
signed builds, including acceptance-only and any separately signed builds,
and the intended installed versions. Stop on conflict or uncertainty.
The workflow floor of `1005` for final cannot prove the reservation is
unused. Keep the original single pinned certificate.

Use the exact candidate installers from the frozen inventory before
publication. For final, verify both scripts and archives at
`releases/download/v0.1.0/` after promotion and before proceeding to crates. Keep
`latest` reserved for stable. Leave both public manual locales on their
[published version](manual-release.json) until the public checks pass.

1. For each RC and final candidate through v0.1.0, record the
   [upgrade baseline](rc-acceptance.md#platform-and-upgrade-matrix) from the
   immediately preceding published release, including prereleases. Check the
   original pairings, old files and independent recovery before upgrading
   either endpoint. For final use RC 1 (1005) on Android and RC 1 on all
   three hosts, one original pairing each. Reserve these installations until
   the frozen packages have been verified. Keep the full signed-build history
   for versionCode checks.
2. Assemble and verify [one frozen inventory](rc-acceptance.md#candidate-and-evidence)
   for the exact protected commit. Apply [A1 and A3](rc-acceptance.md#a1-and-a3-desktop-distribution)
   separately. Record manual archive verification, offline installer and
   failure-preservation tests, and actual use of the installed frozen binaries.
   Keep additional installation environments conditional for RC and stable.
   Investigate reported failures without lowering system protections.
3. Complete the [sample sequence](rc-acceptance.md#samples-and-order),
   [lifecycle tests](rc-acceptance.md#lifecycle-and-selection) and
   [all eight carried checks](rc-acceptance.md#eight-carried-checks).
   Complete all three desktop transitions with the verified final programs
   before updating the shared Android phone in place. Review owner observations
   and machine evidence together before promotion.
   For [R1](rc-acceptance.md#native-pairing-regression), reuse signed Android
   observations and matching isolated test results. Keep optional live resizing
   and internal iOS hardware checks separate from the release decision.
   For R5 and R6, record [M1 and M2](../scripts/p1/README.md#offline-lifecycle-checks)
   alongside selection and storage regressions. Bind the tests to the candidate
   sources and executable. Distinguish simulated operations from hardware
   results and record any conditional checks left unrun.
   For [A5](rc-acceptance.md#a5-and-a6-recovery-and-foreground-wi-fi) and
   [A6](rc-acceptance.md#a6-foreground-wi-fi), require frozen-package observations
   and deterministic tests separately. Record the source and test revisions.
   Verify that later tests ran against unchanged candidate production sources.
   Review the disposition of each conditional A6 hardware case. Require
   the two [offline upgrade groups](../scripts/p1/README.md#offline-upgrade-matrix)
   and both hosts' [offline Shine checks](../scripts/p1/README.md#offline-shine-matrix)
   alongside the reduced [live matrix](rc-acceptance.md#a7-developer-usb-and-shine).
   Use the [final scheduling budget](rc-acceptance.md#final-scheduling-budget)
   for planning only. The historical Beta 8 checklist below does not set final scope.

   If applying a revised checklist after assembly, record maintainer approval
   for the specific checks, checklist revision, candidate SHA and frozen
   artifact ID. Approval for one check does not extend to another. Keep this
   decision separate from independent evidence review and publication approval.
   Keep [the protected commit fixed](#candidate-dispatch-device-checks-and-publication).
4. Follow the [post-publication checks](rc-acceptance.md#after-publication)
   in order. A new build requires fresh device acceptance, including for final.

### Beta 8 candidate checklist

Historical procedure for Beta 8 only. See the [recorded results](roadmap.md#shipped-in-beta-8)
for what was completed. The waiver expired with that prerelease.

Prepare the [versioned notes](releases/v0.1.0-beta.8.md), rendered installers
and eight-file inventory from the same checkout. Before signing, check build
`1004` against prior signed builds, including acceptance-only builds. The
local comparison with Beta 7 (`1003`) cannot establish that the number is
unused. Resolve any conflict in source before freezing the candidate.

Use one frozen artifact throughout. Record the commit, CI run and attempt,
binary run and build attempt, frozen artifact ID and outer SHA-256, evidence
SHA-256, both desktop hashes, APK hash and signer fingerprint. Record the client,
platform, route, expected result and observation per case. Mark unavailable
checks explicitly. Keep observations private and separate from the eight assets.

#### Apple Silicon distribution and physical acceptance

Use the Mac tar.gz with the linker ad-hoc signature. There is no Developer ID
or Apple notarization. No Apple signing credentials belong in CI. Test the
frozen archive, inner CLI and rendered script on a standard account without
Rust, Xcode or Command Line Tools. Include macOS 14 for the deployment floor.
Keep evidence of first-run behavior separate from a development host smoke test.

- Download the frozen candidate through a browser. Verify the independently
  approved digests. Test the manual download with normal quarantine and
  Archive Utility. Record the actual quarantine state and Gatekeeper result.
  An unquarantined transfer cannot close this check. Never remove quarantine,
  change system security policy or claim a local build passes this gate.
- Test the exact script via local download mapping before publication.
  Test fresh installation, repeat, upgrade and failed replacement, bad hashes,
  custom directories and Cargo precedence. Keep both copies. Verify the
  actual running image path and hash through age and Shine separately.
  After publication repeat both real download paths from the versioned Release
  on a clean system before crates publication. Check both stable latest URLs
  separately at 0.1.0.
- Before updating Android, test the original Beta 7 Cargo pairing with the new
  desktop. Establish this baseline on the Mac before either update if needed.
  Use a separate fresh pairing with full fingerprint confirmation on both ends.
  Exercise both Secure Enclave roles, process reopen, reboot and unlock,
  original stub, retained files and offline recovery. A status probe alone
  does not exercise keys. Run the native role tests on the candidate commit.
- Verify Wi-Fi pairing, authenticated discovery, foreground transitions and
  reconnect. Test camera permission denial and recovery in the actual caller.
  Pair and decrypt over QR with preview off, visible and hidden. Check window
  closure before fingerprint entry, Escape, expiry, old response rejection
  and fresh retry. Record frame collection and authenticated decryption separately.
- Run the Windows-hosted Android restart cases against this same APK. Also
  check Mac contention with the workspace and packaged core tests. On a
  recurrence preserve the failed operation and OS code only. Block on lost
  consumption, repeated response acceptance or output under uncertainty.
  Do not reset state to work around an error.

Both desktop archives and scripts, the signed APK and physical Mac checks are
mandatory before RC feature freeze. Do not carry over Beta 7 exceptions.

#### Prepare independent upgrade samples

Use different unarmored synthetic files for every cell below. Generate the
retained set **before** replacing either endpoint. Generate the new set only
after the in-place upgrade. Include exactly one phone recipient of the
specified format and one independent classic X25519 recovery recipient.
Use an existing test recovery key or generate one in a private directory
with `age-keygen -pq=false -o recovery.txt`. Keep it outside the evidence.
The tag address is the same for both tag revisions.
Check the actual stanza type. A matching tag takes precedence over a paired
phone stanza, so a mixed file cannot establish paired `phone` compatibility.

| Only phone stanza | Client pair (age / rage) | Retain from Beta 7 | Create with Beta 8 |
| --- | --- | --- | --- |
| `phone-p256-v2` | 1.3.1 / 0.12.1 | `old-phone-13` | `new-phone-13` |
| `phone-p256-v2` | 1.4.0 / 0.13.0 | `old-phone-14` | `new-phone-14` |
| `p256tag` | 1.3.1 / 0.12.1 | `old-tag` | `new-tag` |
| `p256tagv2` | 1.4.0 / 0.13.0 | `old-tag-v2` | `new-tag-v2` |

For each file record the sample ID, writer and version, stanza type,
ciphertext SHA-256 and synthetic original's SHA-256. Record the original
public stub's SHA-256 and compare it again after each endpoint update.
Use the [offline sample check](../scripts/p1/README.md#upgrade-samples)
on each input and compare with the original digest before each later read.
Never regenerate a retained file or reuse a successful result across cells.

#### Run the checks in order

For every phone-assisted read use the row's age client with **only** the
original stub and require a fresh phone prompt. For recovery disconnect
the phone and run both clients in the row separately with **only** the
independent identity. Use fresh output paths, require successful exit and
compare each output with the original bytes. Record each result separately.
Recovery with rage does not establish phone-assisted rage support.

| Stage | Required observations |
| --- | --- |
| Beta 7 baseline | On the original Windows TPM and Mac Secure Enclave pairings and signed Android build 1003, check the identity, device list, full pairing fingerprint and public stub. Open each retained file with the phone, then independently with the phone disconnected. Stop on any failure. |
| Windows only | Check manual ZIP and [installer](#windows-installer) paths, including clean install, upgrade, custom path, conflicts, interrupted download, bad digest and locked EXE. Use the [offline download mapping](../scripts/release/README.md) before publication. Verify the previous EXE survives failure and configuration remains intact. |
| Transition | With Beta 8 on each desktop and Beta 7 still on Android, check the live executable path and hash in age and Shine. Open retained files through the original pairing. Record this transitional check separately. |
| Android in place | Verify package, ARM64, build and the single signer against the installed APK and pinned certificate. Install over Beta 7. Compare the original identity, devices, all 64 fingerprint characters and unchanged stub. Never uninstall, clear data, re-pair or restore a replay snapshot to make a check pass. |
| Both endpoints | Open retained and newly encrypted files with the original pairing and fresh verification for each. Disconnect the phone and repeat independent recovery for every file. Compare bytes with the disposable originals. |
| Failure and recovery | Complete [restart rejection](../scripts/g3/android-restart.md) for cancellation, timeout and Wi-Fi loss. Repeat [foreground recovery and Shine](../scripts/p1/README.md#beta-7-recovery-and-feedback) with the frozen packages over Wi-Fi and Developer USB. Confirm failed operations release no plaintext, old callbacks cannot finish a replacement and retries require fresh approval. |

Block approval on missing required observations or mismatched evidence.
Check Shine text, file groups and Hybrid with progress off and on.
Record missing file-group and Hybrid retry instructions with progress off
on Shine 2.14.2 as a [known limitation deferred to Shine 3.x](roadmap.md#shine-3x-follow-up).
Keep the observation in the evidence. Only that display issue is deferred.
Missing device checks, other feedback regressions and failures of output
isolation, fresh authorization or single-attempt behavior still block approval.
Record AP roaming and subnet changes separately from same-network
reconnects. Do not claim untested
coverage. After publication, recheck the public installer and package URLs
against the approved digests before proceeding to the four crates.

## Windows ZIP contents

The ZIP contains the unsigned executable, `LICENSE`, `vVERSION.md`, the Windows quick start
and Wi-Fi guide, and both PowerShell helpers. Use absolute links to the published manual
in release notes so they also work from the extracted ZIP. Describe candidate-specific
compatibility and upgrade requirements in the versioned notes. The public manual tracks
published releases.

## Candidate dispatch, device checks and publication

1. Prepare the exact release versions, increase Android `versionCode` beyond
   the installed build and commit `docs/releases/vVERSION.md`. The full build
   also requires the [versioned installer template](../scripts/release/README.md#build-inputs).
   Check the ARM64 packaging CI and both installer templates before signing.
2. Merge into protected `main`. Keep the branch at that SHA through publication.
   Run full CI and the [registry preflight](crates-io-release.md#dispatch-a-preflight).
   The most recent matching preflight must pass on its first attempt.
3. Dispatch **Build and publish release candidate** with the full
   `expected_commit` on `main`, leaving `acceptance_only` off. Review the
   candidate and workflow before approving Android signing.
4. Wait for `assemble`. The job summary identifies the exact frozen Actions
   ZIP, its outer SHA-256 and the evidence digest. Download that artifact by
   ID, verify the outer ZIP, then check the internal `release-evidence.json`,
   `SHA256SUMS.txt`, desktop executable and Android signer. Verify the
   ZIP, tar.gz, both scripts and signed APK **together** on hardware. Record
   SHA, run, build attempt, artifact ID, digests and device observations
   separately. Never approve with missing [device checks](#device-checks-by-release-scope).
   For RC and stable require the [full checklist](#rc-and-stable-checklist).
5. Approve `alpha-release-publish` only for that frozen candidate. The job
   checks out the same commit, verifies the original and current CI, build
   attempts, source IDs and frozen contents, and verifies the APK again.
   It creates an annotated tag and a draft. It checks all remote asset names,
   sizes and SHA-256 digests before and after publication. Immediately before
   making the draft public, it rechecks the availability, names, IDs, sizes and
   digests of the original platform and frozen Actions artifacts. Beta and RC versions
   remain prereleases. Only the stable version can become latest.
6. After a successful workflow and public download checks, dispatch [crates publication](crates-io-release.md#normal-publication)
   for the same SHA and version. Retain the source and frozen artifacts
   through recovery. The workflow requests 90 days of retention.

### Interrupted publication

Before retrying, verify that the Release is still private and that the tag,
draft and existing assets belong to this candidate. Retry **only** the failed,
cancelled or timed-out `publish` job and repeat the approval. The job permits
an exact matching annotated tag and unfinished draft, uploads missing assets
only and never moves a tag. A rebuild requires another full candidate and
fresh device checks.

An [interrupted GitHub upload](https://docs.github.com/en/rest/releases/assets#upload-a-release-asset)
can leave a placeholder. After HTTP 502 the job rereads the tag and draft
without repeating the upload. On `draft-upload-uncertain`, reconcile the
existing assets before a publish-only retry. On `draft-empty-starter-manual-cleanup-required`,
stop retries and have an authorized maintainer inspect the private draft.

1. Recheck the annotated tag, SHA, draft ID, provenance marker and frozen
   candidate. Compare all other assets with the approved inventory.
2. Confirm that no upload is running. Check the exact asset ID and expected
   filename, state `starter`, size **0 bytes** and absence of a digest.
   Stop on any discrepancy, duplicate name or public Release.
3. Manually remove only that empty placeholder from the verified draft.
   Recheck the remaining assets, then repeat approval for a publish-only
   retry. The workflow never deletes assets or overwrites existing files.

If publication has already occurred and subsequent verification fails, stop
crates publication and reconcile the remote files independently. Do not rerun
promotion, replace public assets or move the tag.

The assembled evidence records the immutable commit, workflow run and attempt, signing certificate
identity, exact payload hashes and verification results. Release evidence must not contain private keys, passwords,
keystore contents, key aliases, raw protocol messages, QR contents, stanza bodies, file keys,
plaintext, device serials, or private state paths.
