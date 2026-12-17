# Windows and Android device checks

Use PowerShell 7.2+ and the EXE and APK from the same release candidate.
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
    WorkflowAttempt = '<workflow attempt>'
    Version = '<candidate version>'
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
