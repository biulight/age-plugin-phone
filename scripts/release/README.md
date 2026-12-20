# Binary release evidence

The [binary workflow](../../.github/workflows/alpha-release.yml) calls
[binary.py](binary.py). Only the separately approved promotion job may write
to GitHub. Historical Beta 6 staging remains isolated in legacy fixtures.

## Build inputs

1. Use [candidate.py](candidate.py) to validate the manifests and select
   the channel and exact payload names. Only stable goes to a regular Release.
   Beta 7 uses schema 1. Beta 8, RC and stable require schema 2 with a
   macOS source, the ARM64 executable digest, deployment target, linker
   ad-hoc signature, no notarization and Rust, Swift, Xcode and SDK versions.
   [macos.py](macos.py) writes a bounded four-member USTAR archive, verifies
   the signature on the Mac and checks the load commands, deployment target
   and signature structure again during assembly and frozen ZIP verification.
2. Build the expected context with `evidence.context` from the protected
   checkout, the build run ID and attempt, and the successful `ci_gate` result.
   All required CI jobs must pass in one attempt. A green partial rerun needs
   a new [full CI dispatch](../../docs/crates-io-release.md#workflow-and-trust-boundary).
   Pass the context unchanged to each platform job. Keep the build attempt fixed across
   a publish-only retry. After approval, `before-sign` checks the current
   attempt and CI again before the Android job restores any signing material.
3. Each platform produces a private record with `candidate` (the context),
   `assets` (each filename mapped to byte size and lowercase SHA-256) and
   `verification` (platform fields and tool versions). Use
   [the synthetic fixture](test_candidate.py) for the exact fields.
   Each desktop job includes its versioned installer.
   Each root template (`install.ps1` and `install.sh`) must contain exactly one
   `__AGE_PLUGIN_PHONE_VERSION__` token. Each desktop job replaces the token
   with the exact version without a leading `v` and normalizes CRLF to LF.
   Assembly and promotion compare the resulting bytes with the checkout.
   Apply the [desktop installation checks](../../docs/rc-acceptance.md#a1-and-a3-desktop-distribution)
   to each RC and stable candidate. Android-only acceptance uses a separate
   artifact name. The Windows job must check the EXE is unsigned.
   The Android job must verify the APK with
   apksigner and check its single signer, package, ABI and version before
   generating the fixed-field `android_report`. The receipt alone cannot
   authenticate an APK.
4. Upload each platform under `artifact_name(context, platform)`. Collect
   artifact IDs from the upload steps independently of the records.
   The `assemble` job verifies the source IDs and attempt, then calls
   `evidence.assemble` with the flat payload directory, expected context,
   platform records, IDs, registered certificate digest and manifest version
   code. Supply both Android expectations independently of the artifacts.

## Freeze and verify

Write both returned byte strings unchanged beside the payloads. Evidence covers
the payloads, source IDs, build and CI. Checksums cover the payloads, evidence
and inner executables. Neither file hashes itself. Publish the exact bytes used
in device acceptance. Keep the approval and device reports separate.

Upload exactly one flat ZIP of the delivery files under
`frozen_name(context, evidence_bytes)`. Record its Actions artifact ID and
outer ZIP SHA-256 from the upload step. Use
`marker(context, evidence_bytes, frozen_id, frozen_sha256)` exactly once in
the release body and as the annotated tag message. Supply lowercase hex without the API's `sha256:` prefix.
The crates gate downloads the artifact by ID, verifies the outer digest and
checks every inner file against the public Release inventory, including the
checksums and evidence. Before making the draft public, compare live platform
and frozen artifact metadata with the snapshot taken before uploading.
Retain all platform and candidate artifacts through
crates publication and recovery.

The build attempt must include the platform jobs, `assemble` and one
`publish` job. After a failed, cancelled or timed-out publication, each retry
may run only `publish`. A successful publication blocks further promotion.
The read-only gate keeps that unique successful attempt across subsequent
[rejected reruns](../../docs/crates-io-release.md#failure-and-recovery).
A rebuild requires new acceptance.
Schema 2 of the crates report pins both attempt numbers and the frozen
artifact identity across [recovery](../../docs/crates-io-release.md#failure-and-recovery).

Run offline checks from the repository root with Python 3.11 or newer.

```console
scripts/test-validate-alpha-release-candidate.sh
scripts/test-prepare-alpha-release-publish.sh
python3 -B -m unittest discover -s scripts/release -p 'test_*.py'
```

On Windows, run the [offline installer tests](../test-install-windows.py)
with Python 3.11+, Rust and both PowerShell hosts. They use the rendered
script, local HTTP command doubles, disposable directories and a synthetic
executable. No GitHub downloads or real configuration files are required.

```powershell
python -B scripts/test-install-windows.py -v
$env:TEST_POWERSHELL = 'powershell.exe'
python -B scripts/test-install-windows.py -v
```

The Windows tests exercise junctions on both sides of the directory check,
locked executables and PATH conflicts with a `.cmd` file. The Windows
PowerShell run also loads the oldest available PSReadLine assembly before
parsing the installer and exercises the 32-bit host on x64 Windows.
Keep both PowerShell runs in CI. Interactive combinations, including
Windows PowerShell 5.1 with inbox PSReadLine 2.0.0, are conditional for
[RC and stable](../../docs/rc-acceptance.md#a1-and-a3-desktop-distribution).

Other hosts use symbolic links and a bare command in place of junctions
and Windows command extensions. They substitute the host, drive-root and
executable permission checks for the Windows success paths. Before
publication, verify a real Windows installation using the unchanged frozen
script, ZIP and checksum list. Download commands may map to those exact
local files. Record the installed program used by age and Shine. Verify
the [public downloads](../../docs/rc-acceptance.md#after-publication)
separately after publication.

## Apple Silicon offline regression

On a Mac with Rust 1.88.0 and Xcode, from the repository root:

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --locked --release --target aarch64-apple-darwin -p age-plugin-phone
python3 -B scripts/test-install-macos.py -v
```

The test maps downloads to local files in an isolated home. It uses the actual
CLI and rendered script. Also verify installation and use of the frozen
ARM64 package under [A1](../../docs/rc-acceptance.md#a1-and-a3-desktop-distribution).
Local mapping provides no evidence of browser quarantine or Gatekeeper
first launch. Record those observations only when exercised.
