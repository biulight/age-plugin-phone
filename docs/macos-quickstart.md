<a name="apple-silicon-quick-start-experimental"></a>

# Apple Silicon 0.1.0 quick start

This ARM64 package and `install.sh` are for Apple Silicon. On Intel Macs
with T2, [build from source](https://biulight.github.io/age-plugin-phone/installation/macos#build-from-source)
with `MACOSX_DEPLOYMENT_TARGET=14.0`. Use version `0.1.0` even if
the online manual still shows an earlier release.

Use macOS 14 or later with Secure Enclave, age and Lumekey on an ARM64
Android phone with StrongBox P-256 and strong biometrics. Include an independent
recovery recipient when encrypting and verify recovery with the phone offline.

## Upgrade from RC 1

Read the enclosed `v0.1.0.md`. Before updating either device, check
your original identity, full pairing fingerprint and public stub. Verify
retained files with only the original stub and then with only the independent
recovery key and the phone offline. Compare bytes. Stop on any failure.

<a name="build-and-inspect"></a>

## Install and inspect

Check the archive before extraction and the extracted `age-plugin-phone`
before use against their separate entries in the matching Release's
`SHA256SUMS.txt`. Stop on a missing, duplicate or mismatched entry.
Verify and inspect the separate `install.sh` before running
`sh ./install.sh` if you prefer scripted installation. The linker ad-hoc
signature has no Developer ID or notarization. Stop if Gatekeeper blocks it.
Do not remove quarantine attributes or change system security settings.

Keep the manual copy in its own folder or use the installer's default
`~/.local/bin`. Put your chosen directory first on PATH and restart Shine.
Check `type -a age-plugin-phone` for older copies including Cargo. Run the
verified binary by absolute path with `--version` and `status`. Expect
`age-plugin-phone 0.1.0`. A read-only status check cannot establish
key usability. Check that both age and Shine use the same verified copy.

## Pair the Android phone

Verify the signed APK and `android-signature-verification.txt` against the
checksum list. Check the original certificate and release version `0.1.0`.
Already paired? Skip setup. Read retained files with the new CLI and old
phone app first. Repeat on every paired desktop before updating Android.
Update the app in place. Check `0.1.0` in **Settings → About Lumekey**,
the original phone identity, **Devices**, all 64 fingerprint digits for
each pairing and the unchanged stubs. Stop on any discrepancy. Repeat
both phone decryption and independent offline recovery for retained and
new files. Never uninstall the app or clear data to resolve an upgrade failure.

For a new pairing install the matching APK, keep Lumekey in the foreground,
choose **Add computer → Wi-Fi pairing → Start waiting** and run
`age-plugin-phone setup --label "My Mac" --transport wifi`.
Compare all 64 fingerprint digits on both devices before confirming.
Save the recipient and public stub path privately.

## Exercise standard age and recovery

Encrypt a disposable file to your phone recipient and a separate recovery
recipient. Decrypt with only the public stub and fresh phone verification.
Disconnect the phone and repeat with only the independent recovery key.
Compare both results with the original file.

## Interrupted attempts and reinstall

After cancellation start a fresh request. Never restore replay files or
delete pairing data to force a retry. Keep the original Cargo copy when
switching installers. Reinstalling the CLI cannot replace a lost pairing.

## Automatic discovery with multiple network interfaces

Keep the phone on the same reachable Wi-Fi network. Allow local network
access for the caller. For QR, allow camera access for the actual caller.

<a name="source-candidate-optional-native-tag-recipients"></a>

## Optional native tag recipients

Keep `phone` as the default. The tag address serves both `p256tag` and
`p256tagv2`. See the versioned notes for the upgrade checks.

[English](https://biulight.github.io/age-plugin-phone/installation/macos)
· [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/installation/macos)
