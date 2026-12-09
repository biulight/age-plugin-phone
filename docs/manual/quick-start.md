---
title: "Encrypt and decrypt your first file"
sidebar_position: 4
---

# Encrypt and decrypt your first file

Follow the [Windows](installation/windows.md) or [macOS](installation/macos.md) installation guide to prepare your computer and Android phone. Work in a new empty directory to avoid overwriting existing files. You’ll pair the phone over USB, then open the same test file in two ways.

## 1. Pair the phone

Connect the authorized Android device. Start this command on the desktop **before** choosing **Pair · USB** on the phone:

```sh
age-plugin-phone setup --label "Test laptop" --transport adb
```

When several ADB devices are connected, add `--adb-serial SERIAL`, replacing `SERIAL` with the intended device's serial. Compare the **entire fingerprint** on both devices and enter it at the desktop prompt only if it matches. Labels are untrusted hints. Complete the phone's native confirmation yourself.

Save the printed public identity-stub path and recipient. Setup succeeds only after confirmation; for an interrupted attempt, use the [recovery guide](guides/recovery.md).

If several ADB devices are connected, set `AGE_PLUGIN_PHONE_ADB_SERIAL` in the shell used for decryption as described in the [environment reference](reference/commands.md) before continuing.

## 2. Encrypt a test file and try both ways to decrypt it

Use the instructions for your computer. Replace the first two placeholders with the public identity-stub path and phone recipient printed during pairing. Stop if any command fails.

### Windows PowerShell

Generate a separate test recovery key and encrypt the file to both the phone and the recovery recipient. Encryption needs no phone approval.

```powershell
$identityStub = "<printed-public-identity-stub-path>"
$phoneRecipient = "<printed-recipient>"
age-keygen -pq=false -o .\recovery-test-identity.txt
$recoveryRecipient = age-keygen -y .\recovery-test-identity.txt
Set-Content -NoNewline -Encoding utf8 .\probe.txt "synthetic beta probe"
age -e -r $phoneRecipient -r $recoveryRecipient -o .\probe.txt.age .\probe.txt
```

Keep the USB cable connected. Run the next command, then review the request on your phone and complete verification. The computer writes the decrypted file to `probe.phone.txt`.

```powershell
age -d -i $identityStub -o .\probe.phone.txt .\probe.txt.age
```

Unplug the phone, then decrypt the same file with the recovery key. This writes `probe.recovery.txt` without prompting the phone.

```powershell
age -d -i .\recovery-test-identity.txt -o .\probe.recovery.txt .\probe.txt.age
```

Compare both decrypted files with the original. Both comparisons should succeed without printing anything.

```powershell
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.phone.txt -Algorithm SHA256).Hash) { throw "phone digest mismatch" }
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.recovery.txt -Algorithm SHA256).Hash) { throw "recovery digest mismatch" }
```

### macOS

Generate a separate test recovery key and encrypt the file to both the phone and the recovery recipient. Encryption needs no phone approval.

```sh
identityStub='<printed-public-identity-stub-path>'
phoneRecipient='<printed-recipient>'
age-keygen -pq=false -o recovery-test-identity.txt
recoveryRecipient=$(age-keygen -y recovery-test-identity.txt)
printf '%s' 'synthetic beta probe' > probe.txt
age -e -r "$phoneRecipient" -r "$recoveryRecipient" -o probe.txt.age probe.txt
```

Keep the USB cable connected. Run the next command, then review the request on your phone and complete verification. The computer writes the decrypted file to `probe.phone.txt`.

```sh
age -d -i "$identityStub" -o probe.phone.txt probe.txt.age
```

Unplug the phone, then decrypt the same file with the recovery key. This writes `probe.recovery.txt` without prompting the phone.

```sh
age -d -i recovery-test-identity.txt -o probe.recovery.txt probe.txt.age
```

Compare both decrypted files with the original. Both comparisons should succeed without printing anything.

```sh
cmp probe.txt probe.phone.txt
cmp probe.txt probe.recovery.txt
```

## 3. Check that the phone asks every time

Reconnect the phone and decrypt with the plugin again, choosing a new output file. Check that the phone prompts you again. Start a separate attempt and cancel it on the phone. It must fail without producing usable plaintext. Retrying requires a new approval.

Do not put this disposable recovery private key in a repository, evidence log, or plugin state. Keeping another phone paired only to this desktop does not cover losing the desktop. Read [recovery](guides/recovery.md) before deleting any identity, then explore [connection choices](guides/transports.md) or [application integration](guides/applications.md).
