---
title: "Encrypt and decrypt your first file"
sidebar_position: 4
---

# Encrypt and decrypt your first file

Prepare your computer and Android phone using the [Windows](installation/windows.md) or [macOS](installation/macos.md) guide, and open a new empty directory for your test files. Already paired? [Check the upgrade steps](guides/recovery.md#upgrade-in-place) and jump to step 2 with your existing stub and [paired recipient](guides/recipients.md).

## 1. Pair the phone

In Lumekey, tap **Add computer** after creating your identity, or go to **Devices → Add computer**. Pick **one** connection method below—notice that Wi-Fi and USB start on opposite devices. You can replace `"My PC"` with any computer name you recognize.

- **Wi-Fi (phone first)**: Join the same reachable local IPv4 network. On the phone, tap **Wi-Fi pairing → Start waiting** first, then run on your computer:

```sh
age-plugin-phone setup --label "My PC" --transport wifi
```

- **Developer USB (computer first)**: Connect and authorize the Android device. Run the command below **before** tapping **Developer USB pairing → Connect to computer**. If multiple Android devices are connected, add `--adb-serial SERIAL` and set [`AGE_PLUGIN_PHONE_ADB_SERIAL`](reference/commands.md#environment-variables) for decryption.

```sh
age-plugin-phone setup --label "My PC" --transport adb
```

**Verify and confirm the 64-character fingerprint:**

1. Compare **all 64 characters** of the pairing fingerprint on both screens. Computer names are unverified. If any character differs, cancel immediately.
2. Only after a full match, tap **Fingerprints match · Pair** in Lumekey’s native pairing dialog.
3. After confirming every character matches, paste the continuous 64-character lowercase hex string from the terminal (or type it **without spaces**) and press Enter. The computer’s five-minute pairing window includes the wait for the phone response.

Save the printed `Public identity stub` path and `Recipient` address. By default, `setup` saves your stub under `%LOCALAPPDATA%\age-plugin-phone` (Windows) or `~/Library/Application Support/age-plugin-phone` (macOS), and you can reprint the recipient anytime with `age-plugin-phone recipients -i "<identity-stub-path>"`. If setup stops partway through, follow [Recover interrupted setup](guides/recovery.md#interrupted-setup).

:::caution Use the paired address from your computer
**Phone address · v1** in Lumekey (**Settings → Public address**) is for legacy files only. For new files, always use the address printed by `setup` or [`age-plugin-phone recipients`](guides/recipients.md).
:::

## 2. Encrypt a test file and try both ways to decrypt it

Use the section for your computer. Replace the first two placeholders with the public identity-stub path and phone recipient printed during pairing. Stop if any command fails.

For Wi-Fi, turn on **Wi-Fi auto-listen** on **Home**, keep Lumekey open, and wait for **Ready for requests** before decrypting. For USB, keep the authorized phone connected.

### Windows PowerShell

Generate a separate classic X25519 test recovery key (`-pq=false` keeps the key short on `age 1.4+` and compatible with `age 1.3+`; if it fails, check `age --version` is 1.3 or newer), then encrypt a test file to both your phone and the recovery key. Encryption needs no phone approval.

```powershell
$identityStub = "<printed-public-identity-stub-path>"
$phoneRecipient = "<printed-recipient>"
age-keygen -pq=false -o .\recovery-test-identity.txt
$recoveryRecipient = age-keygen -y .\recovery-test-identity.txt
Set-Content -NoNewline -Encoding utf8 .\probe.txt "synthetic test file"
age -e -r $phoneRecipient -r $recoveryRecipient -o .\probe.txt.age .\probe.txt
```

Decrypt with phone approval. Check that you initiated the request and complete the system prompt on your phone. The terminal stays quiet while waiting by default—set `$env:AGE_PLUGIN_PHONE_MESSAGES = "1"` first if you want progress messages. Check the command succeeded before using `probe.phone.txt`.

```powershell
age -d -i $identityStub -o .\probe.phone.txt .\probe.txt.age
```

Close Lumekey and disconnect any USB cable. Open the same file with the independent recovery key—this should succeed without prompting your phone.

```powershell
age -d -i .\recovery-test-identity.txt -o .\probe.recovery.txt .\probe.txt.age
```

Read both decrypted files (`synthetic test file`) and verify their SHA-256 digests match the original (the hash checks print nothing when both match):

```powershell
Get-Content .\probe.phone.txt
Get-Content .\probe.recovery.txt
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.phone.txt -Algorithm SHA256).Hash) { throw "phone digest mismatch" }
if ((Get-FileHash .\probe.txt -Algorithm SHA256).Hash -ne (Get-FileHash .\probe.recovery.txt -Algorithm SHA256).Hash) { throw "recovery digest mismatch" }
```

### macOS

Generate a separate classic X25519 test recovery key (`-pq=false` keeps the key short on `age 1.4+` and compatible with `age 1.3+`; if it fails, check `age --version` is 1.3 or newer), then encrypt a test file to both your phone and the recovery key. Encryption needs no phone approval.

```sh
identityStub='<printed-public-identity-stub-path>'
phoneRecipient='<printed-recipient>'
age-keygen -pq=false -o recovery-test-identity.txt
recoveryRecipient=$(age-keygen -y recovery-test-identity.txt)
printf '%s' 'synthetic test file' > probe.txt
age -e -r "$phoneRecipient" -r "$recoveryRecipient" -o probe.txt.age probe.txt
```

Decrypt with phone approval. Check that you initiated the request and complete the system prompt on your phone. The terminal stays quiet while waiting by default—prefix the command with `AGE_PLUGIN_PHONE_MESSAGES=1` if you want progress messages. Check the command succeeded before using `probe.phone.txt`.

```sh
age -d -i "$identityStub" -o probe.phone.txt probe.txt.age
```

Close Lumekey and disconnect any USB cable. Open the same file with the independent recovery key—this should succeed without prompting your phone.

```sh
age -d -i recovery-test-identity.txt -o probe.recovery.txt probe.txt.age
```

Read both decrypted files (`synthetic test file`) and verify exact byte equality with `cmp` (`cmp` prints nothing when files match):

```sh
cat probe.phone.txt; echo
cat probe.recovery.txt; echo
cmp probe.txt probe.phone.txt
cmp probe.txt probe.recovery.txt
```

## 3. Check that the phone asks every time

Restore the connection and repeat the phone decryption with a new output filename, then **cancel** the prompt on your phone. The command must fail without producing usable plaintext. For Wi-Fi, wait for **Ready for requests** on Lumekey, start a new decryption on the computer, and confirm a fresh prompt appears. See [Wi-Fi troubleshooting](troubleshooting.md#wi-fi) if you cannot retry.

Do not commit this test recovery private key to a repository, paste it into issue reports, or save it inside the plugin's config folder. Note that pairing a second phone to the same computer does not protect you if you lose that computer. Read [Upgrade, revoke, and recover](guides/recovery.md) before deleting any identity, then explore [connection choices](guides/transports.md) or [application integration](guides/applications.md).
