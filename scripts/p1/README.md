# Windows and Android device checks

Use PowerShell 7.2+ and the EXE and APK from the same release candidate.
For RC and stable use the [full acceptance matrix](../../docs/rc-acceptance.md).
This minimal harness covers only part of it. It requires a distinct valid
nonmatching stub for Beta, RC and stable. Run the [offline installer tests](../release/README.md#freeze-and-verify)
separately from this PowerShell 7 harness. For RC and stable, follow
[A3](../../docs/rc-acceptance.md#a1-and-a3-desktop-distribution) for the
installed binary and conditional interactive coverage.
From Beta 7, verify the unsigned Windows EXE against the frozen candidate and
check the Android signature and installed APK. Run the separate
[Android restart checks](../g3/android-restart.md) for all three interruption cases.
Complete pairing with a full fingerprint comparison and use only disposable files.
Supply a valid matching identity and a valid nonmatching identity with available private
state. For tag mode, another pairing to the same phone key also matches.

```powershell
$parameters = @{
    PluginExe = '<absolute verified age-plugin-phone.exe>'
    Apk = '<absolute verified candidate APK>'
    ExpectedExeSha256 = '<64 lowercase hex from verified EXE evidence>'
    ExpectedApkSha256 = '<64 lowercase hex from verified APK evidence>'
    Commit = '<candidate commit>'
    WorkflowRun = '<workflow run>'
    WorkflowAttempt = '<build attempt, independent of promotion retries>'
    Version = '<exact version without v, for example 0.1.0-rc.1>'
    IdentityStub = '<absolute matching public stub>'
    NonmatchingIdentityStub = '<absolute valid nonmatching public stub>'
    RecipientMode = 'phone'
    PhoneRecipient = '<matching age1phone recipient>'
    ConfigRoot = '<absolute configuration root used for setup>'
    AdbSerial = '<locally selected ADB device>'
    ReportPath = '<absolute NEW report.json path>'
}
& .\scripts\windows-minimal-acceptance.ps1 @parameters
```

Run separately for each affected recipient mode. During an upgrade, retain a file
from the previous version and its independent recovery identity. After the in-place
update check the old file, a newly encrypted file and independent recovery.
Cancel a phone request and check for no output, then start a new request and confirm
a fresh native prompt. A nonmatching identity alone must produce an ordinary identity
miss. A tool failure or missing observation leaves the case unverified.

If a check fails, inspect the reported stage and error category, verify the candidate
and device selection, then use a new report path. Preserve the pairing and replay
state. See [device checks by release scope](../../docs/release-signing.md#device-checks-by-release-scope)
for the manual checks outside this script.

## Upgrade samples

The minimal harness creates fresh disposable files. Its result cannot cover
the [retained files for each direct upgrade](../../docs/rc-acceptance.md#samples-and-order).
Use the following read-only check from the repository root with Python 3.11+
on each unarmored synthetic file. Use the exact format from the matrix.

```powershell
python -B scripts/p1/check_upgrade_file.py phone-p256-v2 .\old-phone-13.age
```

Record the printed ciphertext SHA-256 in the private baseline. On every
subsequent check supply that same digest as the final argument.

```powershell
python -B scripts/p1/check_upgrade_file.py phone-p256-v2 .\old-phone-13.age '<original ciphertext SHA-256>'
```

Stop on a nonzero exit. This checks the header's recipient types and
whole-file digest only. It ignores non-recipient `-grease` stanzas.
It cannot authenticate a header, check which keys match or demonstrate
decryption. Never pass a key or stub to this tool. Complete each phone
and recovery read separately. Keep all private material and outputs local.

## Offline upgrade matrix

Run both groups against the candidate sources before relying on the
[rotated device reads](../../docs/rc-acceptance.md#samples-and-order).
Use Python 3.11+, Cargo and the trusted client paths. CI runs the two groups
with the registry-installed test plugin. Use a matching public encryption
binary for a local repeat. Neither call opens a real phone identity.

```sh
python3 -B scripts/p1/upgrade_matrix.py --group 13 --age /path/to/age-1.3.1 --keygen /path/to/age-keygen --rage /path/to/rage-0.12.1 --plugin /path/to/age-plugin-phone
python3 -B scripts/p1/upgrade_matrix.py --group 14 --age /path/to/age-1.4.0 --keygen /path/to/age-keygen --rage /path/to/rage-0.13.0 --plugin /path/to/age-plugin-phone
```

For each row, each client writes a separate synthetic file and both clients
read each file. Only paired v2 encryption uses the supplied plugin. Tag
encryption runs without it. For identity-v1 the isolated test executable uses
a public test vector. Check a wrong test key and empty output for each reader.
Both clients also recover every file without the test plugin, using a fresh
classic X25519 key passed by pipe. Check the two expected stanzas and unchanged
file digest before reading. Keep these results separate from real upgrade,
physical key selection, original-pairing continuity and native authorization.

## Offline lifecycle checks

Use a checkout of the candidate sources with only the reviewed test additions.
Run from the repository root on a Unix host. Neither check uses ADB or a phone.

**M1** compiles the Android plugin's confirmation methods and prompt logic
with JVM doubles for the dialog, storage and bridge. It checks callback
ownership and counts simulated writes. It does not render Android UI or
delete hardware keys. Use JDK 17 and Kotlin 2, or supply the local Gradle
8.14.3 distribution with `--gradle-home` for its bundled compiler.

```sh
python3 -B scripts/p1/test_lifecycle.py
```

**M2** uses age 1.4, age-keygen and a verified `age-plugin-phone` executable
in an isolated directory. Set the three variables to absolute paths. The
plugin encrypts to synthetic paired v2 recipients. The test uses the core
library with temporary software keys to check the phone path. Only age with
the independent X25519 identity performs recovery.

```sh
RECOVERY_AGE=/path/to/age RECOVERY_KEYGEN=/path/to/age-keygen \
RECOVERY_PLUGIN=/path/to/age-plugin-phone \
cargo test --locked -p age-plugin-phone-core --test recovery -- --ignored
```

Record the source and test revisions, executable digest, tool versions and
results. Require the named test to run. A skipped test gives no evidence.

<a name="beta-7-recovery-and-feedback"></a>

## Recovery and feedback

Repeat this procedure on each RC and final candidate for A5–A7. Verify
the actual plugin path locally. Record its match result and digest, client versions and owner observations
per host. Use the frozen packages for live runs. Keep the offline fixture
results separate. A failed or incomplete required live case blocks approval.

For [A6](../../docs/rc-acceptance.md#a6-foreground-wi-fi), start with the
paired phone listening in the foreground. Check signed discovery on both
desktops without an address override. Keep the app process and pairings intact.

1. Background and return twice. Neither desktop should find a match in
   the background. Listening must resume automatically after each return.
2. Drop and restore Wi-Fi on the same network. Verify actual loss, withdrawal
   of readiness and return of the phone's original IPv4 address.
3. After each of those three recoveries, require readiness, exactly one
   signed match per desktop and a fresh, byte-identical decryption on each.
   Use the reconnect checks as the baseline for a two-hour foreground idle.
4. Allow only passive observation throughout the interval. Do not touch the
   phone, run discovery or request decryption. Repeat step 3's two desktop
   checks at the end. A 30-minute observation alone is not an active check.
   Add an independent 30-minute idle with both desktops checked before and
   after if the model, OS, power policy or listener changes or a relevant
   report warrants investigation.

Use a new sample per desktop at each of the four checkpoints. The four new
upgrade samples on each packaged host can serve in table order under the
same conditions. Keep the original pairing and record both IDs for each
shared result. Otherwise run A6 separately. Record durations and stop on
unexpected requests or automatic retries of accepted operations.

For a conditional same-network address change, verify that the phone gets
a different IPv4 address on the same AP and subnet. Record a verified AP
handoff and a subnet change separately. Test discovery from desktops on
the reachable destination LAN. For persistent discovery faults, identify
receive and send exceptions separately. Packet loss or a
desktop timeout alone cannot establish either. Check that a failed endpoint
withdraws readiness and only passive listening retries. Apply the same
recovery checks. Record unrun cases and follow the A6 escalation criteria.
Keep deterministic tests of network changes and both fault directions
mandatory even when these hardware setups are unavailable.

For [A5](../../docs/rc-acceptance.md#a5-and-a6-recovery-and-foreground-wi-fi),
use both packaged hosts on Wi-Fi and Developer USB. In the same phone process,
try cancellation, verification timeout and connection loss during verification.
After each, check the phone outcome and retry hint, an unsuccessful desktop
exit with empty stdout, then a new decryption with fresh native verification.
Check both languages, long untrusted desktop names and the verification
countdown. Confirm that the new result persists. Only the computer can confirm
decryption by comparing the synthetic sample byte for byte.

On one host per route, establish a known last result and wait until the phone shows
at least one minute elapsed. Record the route, outcome and displayed time.
Confirm that the phone received the invalid test input, produced no prompt
or response and retained that result without resetting its time. A desktop
rejection, discovery failure or closed connection alone cannot establish
phone receipt. Mark the case BLOCKED if receipt or preservation is uncertain.
Verify a fresh decryption in the same process.

Keep separate automated evidence for the exact last-result fields, overlapping
callbacks, response delivery timeout and signed expiry. Include the source
revision, test revision and cases run. Check both countdowns and retry hints in
both languages. A desktop timeout alone cannot establish a phone send timeout.
For QR, verify expiry and retry with a new code.

## Offline Shine matrix

For [A7](../../docs/rc-acceptance.md#a7-developer-usb-and-shine) run these
checks on Windows and Apple Silicon with Python 3.11+, Cargo and real
executables (no version-manager shims).

```powershell
python -B scripts/p1/test_shine_feedback.py
python -B scripts/p1/shine-feedback.py --shine '<path to shine.exe>' --age '<path to age.exe>'
```

The test compiles a native test-only identity-v1 executable and isolates
configuration and executable lookup. It runs the full 16 combinations of
direct age, Shine text, file groups and Hybrid over the two route settings
with progress off and on. Each has a success, failure and explicit fresh
retry. Record the client versions, candidate SHA, tool digests and result.
The route setting selects the simulated message. No actual connection,
hardware key or native authorization is exercised.

Require one plugin invocation and expected acknowledgements per call, exact
output on success and retry, and empty output on failure. A dependent command
must read the expected binary file exactly once on file-group success and
never run on failure. GPG sentinels must stay unused. The Hybrid test uses
real age encryption of the synthetic wrapper and an authenticated payload.
The unused GPG field is opaque fixture data. This tests the selected age
backend only. ACK evidence does not establish that a client waited for the
plugin's final closing frame.

Exit 0 requires all hints. Record exit 3 and every omitted hint individually
only for [Shine 2.14.2](../../docs/roadmap.md#shine-3x-follow-up) file groups
and Hybrid with progress off on either route. Any other omission, detectable
truncation or invalid exchange blocks acceptance. Very short or rewritten
fragments may be indistinguishable from caller text. Do not save raw stderr
or change default progress. Repeat the full matrix with Shine 3.x when ready,
plus file export and Hybrid file groups, without this exception.

On the frozen packages execute the [eight live cells per host](../../docs/rc-acceptance.md#a7-developer-usb-and-shine).
Cancel each attempt and explicitly retry with fresh verification. Check
progress and final instructions separately, plugin path, single attempt,
output, dependent commands and backend. Reuse qualifying A5 direct age
cancellations, fresh retries and cable interruptions. Verify real USB
selection, wake and exact cleanup alongside non-conflicting existing rules.

## Beta 2 follow-up tools

These are synthetic-data acceptance tools, not product transport implementations.
Run on the Windows test host with the exact Beta 2 package extracted to
`$env:TEMP/phone-beta2-p1-20261023/package`. Keep `common.ps1` beside the probes and
`windows-minimal-acceptance.ps1` in the parent directory. Require exactly one authorized
USB phone. Do not run concurrent probes or approve a phone prompt automatically.

`step-regression.ps1 -Case prepare -PhonePublicRecipient <public-recipient>` selects
existing public stubs for the owner-supplied phone recipient and creates disposable
synthetic inputs plus an independent recovery key. It refuses to overwrite prepared
inputs. Existing product pairing, keys and replay state are never reset.

For network diagnosis:

1. Keep the phone foreground with Wi-Fi auto-listen enabled. Start
   `step-regression.ps1 -Case wifi-network` and wait for the owner to confirm a fresh
   native prompt is awaiting verification.
2. Run `switch-wifi.ps1`. It verifies successful ADB queries, disabled Wi-Fi and
   disappearance of wlan0 IPv4, then restores Wi-Fi even after a failed check.
   Confirm prompt dismissal without phone interaction. Let the original age process
   exit; a harness timeout is a failure, never an expected negative result.
3. Run `step-regression.ps1 -Case wifi-after-network`. Preserve every failure.
   If discovery fails, compare a **new** request using `-DirectWifi`, then a new
   automatic-discovery request. Each success needs a fresh owner-confirmed prompt.
   A direct-address retry is an explicit separate attempt, not product fallback.

Machine reports remain `automated-checks-passed-awaiting-observation` until correlated
with an explicit owner observation by case and `started_utc`. Record every input source
hash. Raw stderr is classified in memory using fixed public diagnostics; do not save
raw stderr, protocol bytes, private paths, plaintext or keys as evidence.

`replay-probe.py` temporarily relays the real plugin's signed request and response in
memory. After the owner verifies the first request, it replays identical signed bytes
with identical and fresh outer frame IDs before expiry. Follow with a fresh normal
request and explicit no-new-prompt observations. Never infer replay persistence across
restart from this test. `hostile-first.ps1` sends only an invalid fixed header;
`disconnect-current.ps1` terminates only the exact child process of the marked test.

For the separate app-restart boundary, use `replay-probe.py --network-cancel --auto-cycle
--restart-after-cancel` only after the owner agrees to observe without authenticating.
The script requires the original pending connection to remain open before cycling Wi-Fi,
checks the cancelled request produced no output, then force-stops only
`io.github.biulight.age_plugin_phone` and opens its main activity without clearing data.
It verifies the old process disappeared and a different process started before either replay.
Both replays must still be within expiry, rejected without response and without a new native
prompt. Follow with a new verified request. Process-query, stop, launch or expiry failure is
not a pass. This tests application restart, not device reboot or replay-store rollback.

After all cases, remove only the disposable `synthetic` directory and `local-inputs.json`
under the test root, check reverse rules successfully, and ask the owner to pause
auto-listen.

Run regressions with `pwsh -NoProfile -File scripts/test-p1-acceptance.ps1` and
`python scripts/test-p1-evidence.py`. These require no phone and make no network changes.
