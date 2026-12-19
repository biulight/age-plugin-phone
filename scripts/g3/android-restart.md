# Signed Android restart acceptance

**Release blocker from Beta 7.** Run all three cases on the same frozen
[release candidate](../../docs/release-signing.md#candidate-dispatch-device-checks-and-publication).
For [RC and final A4](../../docs/rc-acceptance.md#a4-signed-android-process-restart)
start a new three-case set for each candidate. Beta 8 cancellation and timeout
results cannot fill rows in this set. Include Wi-Fi loss during verification.
Use a fresh report and synthetic input per case. A new build attempt invalidates
earlier acceptance. Keep the reports private and separate from release assets.
This checks an ordinary application process restart. Device reboot, storage
rollback, discovery, tagged recipients and Shine need separate evidence.

## Before running

- Use a trusted Windows x64 test host, Python 3.11+, a trusted age client and
  Android platform tools. Use the checked-out driver for the candidate commit.
  Complete a full pairing fingerprint comparison on both endpoints. Use an
  existing disposable pairing and its **single public phone stub**. Never give
  the tool a private identity, recovery key, retained file or real ciphertext.
- Copy the full commit, run, **build** attempt, artifact ID and both lowercase
  SHA-256 digests from the trusted `assemble` job summary. Download the intact Actions
  ZIP by that ID. The inner Windows ZIP and Android-only acceptance artifact
  cannot substitute for this download. Independently verify the APK with
  apksigner and the pinned certificate, then confirm the intended installed
  candidate. The tool compares the installed base APK digest with the frozen
  APK. It checks the signing receipt and extracts the unsigned EXE to a private
  temporary directory. It cannot authenticate the summary, query GitHub for
  the owner-supplied artifact ID or independently verify the APK signature.
  It rejects a frozen ID shared with a source artifact. Compare the ID with
  the download and the summary yourself.
- Use one explicitly selected, authorized USB phone with no ADB reverse rules.
  Keep Wi-Fi listening in the foreground on an isolated LAN. Use the desktop's
  private IPv4 address for `--local`. The phone address comes from that device's
  exact `wlan0` route. The host must have port 47140 free. Close other clients and
  probes. Use synchronized clocks. Do not change either clock during a case.

## Run each case

In an interactive Windows console, substitute the local values below.
Run once with `cancel`, again with `timeout` and again with `disconnect`.
Use a different report filename on every retry.

```powershell
$case = 'cancel'
py -3.13 -B .\scripts\g3\android_restart_acceptance.py `
  --candidate '<intact Actions ZIP>' --archive-sha256 '<outer SHA-256>' `
  --evidence-sha256 '<evidence SHA-256>' `
  --commit '<full commit>' --run-id '<run>' --attempt '<build attempt>' --artifact-id '<ID>' `
  --age '<path to age.exe>' --adb '<path to adb.exe>' --device '<USB serial>' `
  --config-dir '<paired configuration directory>' --identity '<public stub file>' `
  --local '<desktop IPv4>' --case $case --report ".\restart-$case.json"
```

Type YES and press Enter only after each observation. For the two rejection
checks enter the new code shown on the phone instead. Input is not echoed.
Stop on any discrepancy, uncertain observation or unexpected prompt. Never
approve the interrupted request or either duplicate.

1. Compare the displayed build coordinates, artifact ID and evidence SHA-256
   with the summary. Approve the fresh baseline once. The driver compares
   decrypted output with a random 32-byte sample in memory.
2. Compare the pending native prompt's full request fingerprint with the driver.
   The driver checks the complete fingerprint from this age process before
   forwarding and checks for missing or duplicate messages again on exit.
   Wait for the case instruction. Confirm the matching **new** Wi-Fi result.

   | Case | Owner action and required observation |
   | --- | --- |
   | `cancel` | Cancel in the native prompt. Confirm cancellation. |
   | `timeout` | Leave verification untouched. Confirm verification timeout, distinct from delivery timeout or signed expiry. |
   | `disconnect` | Disable phone Wi-Fi while the prompt is pending, keeping the app in front. Confirm dismissal and connection loss. Leave Wi-Fi off for the check. A background interruption does not count. |

   The driver only queries ADB. For disconnect, arrange a separate owner
   action that preserves app focus. Restore Wi-Fi manually on failure.
   Only the original disconnected socket can time out with no bytes observed.
   The interrupted age process must exit with code 1 and empty stdout.
   A crash, launcher failure or other exit code invalidates the case.
   Its local connection ends at the driver. This case cannot establish
   how a direct age or Shine connection reports network loss.
3. When asked, force stop only this app in Settings. Wait for the absence
   check before reopening. Never clear storage, reinstall, re-pair or reset
   replay state. Restore Wi-Fi to the original address and reopen the same
   app. The driver requires a different PID and unchanged device boot count.
4. Watch both attempts on the restarted app. Each sends the same signed body
   once, first with the original outer frame ID, then with a fresh ID. Both
   must finish before expiry on the host and phone. The driver budgets for
   the ADB query and one second of phone timestamp precision. For **each**
   attempt read the new **Wi-Fi replay rejected** banner on the selected
   phone and type its ten hex digits into the console. It lasts up to 20 seconds
   and clears on the next connection or when leaving the foreground.
   Confirm no new prompt, no new last-request result and return to listening
   each time. A missing, mismatched or stale code, a byte of
   response, connection failure, timeout, clock uncertainty or process change
   invalidates the run.
5. Approve one fresh recovery request. Confirm no stale prompt or result
   replaces it. Check the output match and keep the report, including any
   failure. Pause listening when testing is complete.

## Decision

Exit zero means `completed-awaiting-evidence-review`. Review the three schema 2 reports
together. Match the candidate, input and tool hashes, three distinct request
digests, `plugin_fingerprint_matched`, `original_exit_code` (1), observation times, process transitions,
expiry margins, peer outcomes and fresh controls. Require both
`rejection_identical` and `rejection_fresh` observations for each case.
Keep owner confirmation that the intended device was
observed for each attempt. Do not retain protocol bytes, private paths, raw
logs, keys or decrypted output. The driver retains only the signed request
digest in the report and clears its in-memory frame on exit from the check.

EOF or reset alone cannot establish delivery or rejection. Only a verified
request rejected by the durable store as `REPLAY` produces the local banner.
The code correlates the signed bytes and the outer frame ID. It is public,
can be computed by a party with the frame and cannot authenticate a phone
or replace the owner's observation. The report omits the code and raw stderr.
Review the live observations alongside the same commit's JVM tests. If delivery is
uncertain, a prompt appears, a control fails or any observation is missing,
keep P0 open and withhold approval. Check late callbacks on a fresh request
**without** stopping the process separately. Restart destroys the old callbacks.

Windows runs each age invocation and its plugins in a private Job Object.
Failure to contain or drain the job invalidates the run. Do not retry until
the phone has dismissed any pending prompt and returned to listening.

For offline regression only, run `python -B scripts/g3/test_android_restart_acceptance.py`.
CI uses synthetic fixtures and never operates a phone. The Windows process
test starts only isolated Python helpers.
