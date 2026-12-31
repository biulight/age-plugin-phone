<a name="windows-beta-quick-start"></a>

# Windows 0.1.0 quick start

Include an independent recovery recipient when encrypting and verify
recovery with the phone offline. Read
`v0.1.0.md` in this ZIP before updating either device. The online manual covers
published releases. [English](https://biulight.github.io/age-plugin-phone/installation/windows)
· [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/installation/windows)

## Upgrade from RC 1

1. Keep the original public stub, desktop keys and phone identity. Open the
   computer in Lumekey **Devices** and privately record all 64 characters of
   the pairing fingerprint.
2. Open each retained file with only the original stub and fresh approval.
   Disconnect the phone and open each again with only the independent
   recovery identity. Compare both outputs with the original. **Stop before
   updating either device** if a check fails.
3. Update the desktop first using the instructions below. Reconnect the
   phone and test the original pairing with the old app. Repeat on every
   paired desktop before installing the verified 0.1.0 APK in place.
   Stop on a signer conflict.
   Never uninstall, clear app data or restore old replay files.
4. Check `0.1.0` in **Settings → About Lumekey**. Compare the original
   identity, device list, full fingerprints and stubs. Stop on any change.
   Skip pairing and repeat both decryption checks with retained and new files.

## Prerequisites

Use Windows 11+ x64 with TPM 2.0, age and an ARM64 Android phone with
StrongBox P-256 and strong biometrics. The Windows EXE is unsigned.
Keep SmartScreen enabled. Check the ZIP before extraction, then check
`age-plugin-phone.exe` before use against its own entry in `SHA256SUMS.txt`.
Verify the APK and `android-signature-verification.txt` against the same
list. Check for one signer matching the receipt and the installed app before
updating. Stop on a missing, duplicate or mismatched entry. SHA-256 checks
rely on the integrity of the Release and its checksum list.

Alternatively, verify and review the separate `install.ps1` asset before
running it in Windows PowerShell 5.1 or PowerShell 7. It installs just the EXE
in `%LOCALAPPDATA%\Programs\age-plugin-phone` by default and leaves PATH
unchanged. On failure, preserve the old executable and any reported backup.

Add the chosen folder to your user `PATH` and reopen PowerShell. Inspect
the lookup results before executing any plugin command.

```powershell
where.exe age-plugin-phone
Get-Command age-plugin-phone.exe -All
Get-Command age-plugin-phone -All
```

Stop if the first result of any lookup is missing, a wrapper, or a different
file. Resolve the conflict and repeat the checks. Replace the example below
with the absolute path of the verified EXE. Confirm the version is
`age-plugin-phone 0.1.0` and the platform checks report support.

```powershell
$pluginExe = 'C:\Tools\age-plugin-phone\age-plugin-phone.exe'
& $pluginExe --version
& $pluginExe status
```

Restart Shine and confirm both age and Shine use that same file.
If upgrading, return to the in-place checks above. On first use, install the
matching APK and choose **Get started → Create identity** in Lumekey.

## Pair

In Lumekey, choose **Add computer**. Use one of the following routes.

- Wi-Fi — Tap **Wi-Fi pairing → Start waiting**, then run
  `age-plugin-phone setup --label "Test laptop" --transport wifi`. For decryption,
  enable **Wi-Fi auto-listen** and keep Lumekey in the foreground.
- Developer USB — Install Android platform-tools, authorize the intended USB device
  and run `age-plugin-phone setup --label "Test laptop" --transport adb` before
  tapping **Developer USB pairing → Connect to computer**.

Compare all 64 fingerprint characters before confirming on either device.
Keep the printed identity-stub path and public recipient.

## Verify phone and recovery decryption

Encrypt a disposable file to both the phone recipient and a separate recovery
recipient. Decrypt once with fresh phone approval, then with the recovery key
and the phone disconnected. [Step-by-step example](https://biulight.github.io/age-plugin-phone/quick-start)

## Opt in to the native tagged recipient

The default is `phone`. Before using `tag`, check the encrypting client and both
endpoint versions against the included release notes.
[Recipient guide](https://biulight.github.io/age-plugin-phone/guides/recipients)
