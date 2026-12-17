# Binary release evidence v1

This is the integration contract for Beta 7. The current Beta 6 workflow still
uses the historical staging script. The new model has no publishing permissions
and the workflow does not yet produce its inputs.

## Build inputs

1. Use [candidate.py](candidate.py) to validate the manifests and select
   the channel and exact payload names. Only stable goes to a regular Release.
   Beta 8, RC and stable also require macOS. Local assembly stops until the
   macOS archive verifier is implemented.
2. Build the expected context with `evidence.context` from the protected
   checkout, the build run ID and attempt, and the successful `ci_gate` result.
   All required CI jobs must pass in one attempt. A green partial rerun needs
   a new [full CI dispatch](../../docs/crates-io-release.md#workflow-and-trust-boundary).
   Pass the context unchanged to each platform job. Keep the build attempt fixed across
   a publish-only retry.
3. Each platform produces a private record with `candidate` (the context),
   `assets` (each filename mapped to byte size and lowercase SHA-256) and
   `verification` (platform fields and tool versions). Use
   [the synthetic fixture](test_candidate.py) for the exact fields.
   Each desktop job includes its versioned installer. The Windows job must
   check the EXE is unsigned. The Android job must verify the APK with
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
the release body. Supply lowercase hex without the API's `sha256:` prefix.
The crates gate downloads the artifact by ID, verifies the outer digest and
checks every inner file against the public Release inventory, including the
checksums and evidence. Retain all platform and candidate artifacts through
crates publication and recovery.

The build attempt must include the platform jobs, `assemble` and one
`publish` job. After a failed, cancelled or timed-out publication, each retry
may run only `publish`. The final attempt must succeed. A previous successful
publication blocks further promotion. A rebuild requires new acceptance.
Schema 2 of the crates report pins both attempt numbers and the frozen
artifact identity across [recovery](../../docs/crates-io-release.md#failure-and-recovery).

Run offline checks from the repository root with Python 3.11 or newer.

```console
scripts/test-validate-alpha-release-candidate.sh
scripts/test-prepare-alpha-release-publish.sh
python3 -B -m unittest discover -s scripts/release -p 'test_*.py'
```
