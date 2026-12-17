---
title: "Upgrade, revoke, and recover"
sidebar_position: 4
---

# Upgrade, revoke, and recover

Before changing devices, upgrading, or deleting state, verify that an **independent recovery key** (a standard `age` key stored offline outside this plugin—for example in a password manager, encrypted USB drive, or paper backup) can decrypt every file you want to keep without your phone or paired computer.

## What happens if a device changes?

| Situation | Impact on existing files | What to do |
| --- | --- | --- |
| **Beta 6 to Beta 7** | Keep all three formats and the original pairing | [Check recovery and update in place](#beta-7-upgrade) once the matching packages are published. |
| **Upgrade from Beta 3, 4 or 5 to Beta 6** | Existing `phone`, `p256tag`, and `p256tagv2` files stay readable | Update desktop first, then install the signed APK over the existing app ([steps below](#upgrade-in-place)). |
| **Phone lost, reset, or Lumekey uninstalled** | You cannot rely on access to the original phone key | Decrypt with your **independent recovery key**, then re-encrypt for a new pairing. Reinstalling Lumekey cannot restore old keys. |
| **Computer lost, wiped, or replaced** | Old `phone` (`age1phone1…`) files need the independent recovery key; old `tag` (`age1tag1…`) files may remain accessible after pairing a new computer to the same surviving phone identity | Decrypt retained `phone` files with your recovery key and re-encrypt for the new pairing. |
| **Second phone paired to the same computer** | Still depends on that single computer's hardware key | Does **not** replace an independent offline recovery key. |

## Before upgrading

Beta remains a technical-testing stage: prerelease versions do not promise automatic migration or downgrade support. Read the [release notes](../reference/releases.md) for affected versions and update order before changing versions.

If a future update requires re-pairing, test independent recovery and recover retained files before removing old state. Never clear uncertain replay state or restore an old backup/snapshot to make incompatible versions work—a downgrade is not a recovery procedure.

## Upgrade without replacing the pairing {#upgrade-in-place}

### Beta 6 to Beta 7 {#beta-7-upgrade}

1. Keep the existing desktop keys, configuration, public stub and phone identity. In **Devices**, privately record the original computer’s full pairing fingerprint. Open each retained file with **only the original stub**, approving every request on your phone.
2. Disconnect the phone. Open the same files with **only the independent recovery identity**. Use fresh output names and compare both results byte for byte with the originals. Stop before updating either device if a file fails.
3. Once Beta 7 is published, [verify the Windows downloads](../installation/windows.md#beta-7) and update the desktop first. [Check the paths](../installation/windows.md#check-path) used by age and Shine. On [macOS](../installation/macos.md), wait for the matching source package. Confirm the verified plugin reports `age-plugin-phone 0.1.0-beta.7`. Reconnect the phone and test the original pairing before updating Android.
4. Verify the Android signer against the Beta 6 record and install build `1003` over `1002`. Stop on a signing conflict. Do not uninstall, clear data or run `setup` again.
5. In **Settings**, check **About Lumekey** and **My identity**. Under **Devices**, compare all 64 fingerprint characters with your record. Stop and preserve both devices if anything changed. Repeat both checks in steps 1 and 2 with the unchanged files and new test files. No conversion is required.

To check `phone`, `p256tag` and `p256tagv2` individually, use a separate test file for each format with just one phone recipient and one recovery recipient. Check the [writing client](recipients.md). A file with both phone and tag recipients can open through the tag alone.

### Beta 3, 4 or 5 to Beta 6

When upgrading from Beta 3, 4 or 5 to Beta 6, keep your protocol v2 pairing, desktop state, public identity stub, phone keys, and tag address. You can keep using your existing files without re-encrypting them.

1. Disconnect the phone and open each retained test file with your independent recovery key. Stop if any file fails.
2. Download and verify the [Beta 6 release packages](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.6) against their checksums and signature records (check the Android APK, and if using the Windows ZIP, both the archive and extracted EXE; see exact commands in the [Windows](../installation/windows.md) or [macOS](../installation/macos.md) guide). Keep the Windows private test root out of the system trust store.
3. Update the desktop plugin first—replace the executable that `age` or Shine actually runs (run `Get-Command age-plugin-phone -All` in PowerShell or `which -a age-plugin-phone` on macOS to check for multiple copies). Run that executable with `--version` and confirm `age-plugin-phone 0.1.0-beta.6`.
4. Install the verified Beta 6 Android APK over the existing app without uninstalling or clearing app data. Android checks that the signing certificate matches (you can also compare `certificate_sha256` between your previous release’s and Beta 6’s Android signature records beforehand, e.g., [Beta 5](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.5)). If Android reports a signing conflict or Lumekey asks for a new identity, stop and preserve both devices’ state.
5. Check **Settings → About Lumekey** for `0.1.0-beta.6`. Under **Devices**, open the original computer and compare all 64 characters of the pairing fingerprint. Stop if the pairing is missing or the fingerprint differs. Running `setup` again cannot recover old paired `phone` files.
6. Use the original stub to open your retained files, then encrypt and open a new test file that also includes the recovery recipient. Verify each request on the phone (for Wi-Fi, wait for **Ready for requests** first). Disconnect the phone, open the same files with your independent recovery key, and compare the results.

`cargo uninstall age-plugin-phone` removes only the executable, not pairing state. Never restore replay files from an older backup snapshot, copy pairing state via a device migration tool, or delete files inside the config folder to force a request through.

## Recover interrupted setup

If pairing was interrupted **after** you already confirmed the full 64-character fingerprint on the computer, finish it with:

```sh
age-plugin-phone setup --resume
```

If its public file was created with `tag`, repeat `--recipient-type tag`. To abandon an incomplete pairing attempt instead:

```sh
age-plugin-phone setup --cleanup
```

Cleanup deletes only the exact incomplete attempt after you verify and enter the displayed fingerprint or setup code. If your phone already saved the pairing, revoke it in Lumekey (**Devices**) as well. Neither command resets an uncertain replay store—if the command refuses, stop and check [troubleshooting](../troubleshooting.md).

## Revoke and remove a pairing

These actions are destructive—verify your independent recovery key first.

1. In Lumekey, open **Devices**, select the computer, and copy down its full 64-character **Pairing fingerprint** (names and abbreviated fingerprints in the list are insufficient).
2. Tap **Revoke pairing**. Compare all 64 characters again in the native dialog. Confirm only if every character matches. Cancelling leaves the pairing in place.
3. Only after revoking on the phone, remove the local state on your computer:

```sh
age-plugin-phone remove-desktop-state --identity-stub "<identity-stub-path>"
```

Compare the displayed fingerprint with the one you saved. Only if all 64 characters match, enter it in full. This deletes that exact pairing's local state and public stub (it does not revoke the phone remotely). If interrupted, rerun the exact same command with the same stub path.

If the public stub file is already lost, locate the exact private locator file directly inside your configuration folder (`%LOCALAPPDATA%\age-plugin-phone` on Windows or `~/Library/Application Support/age-plugin-phone` on macOS, unless `AGE_PLUGIN_PHONE_CONFIG_DIR` is set) and run:

```sh
age-plugin-phone remove-orphaned-desktop-state --locator "<absolute-locator-path>"
```

Never use wildcards or guess by computer name. Prefer stub-based cleanup whenever possible. On macOS, deleting local key references does not prove every copied reference on the same Mac was destroyed—phone-side revocation is authoritative.

<details>
<summary>Advanced cleanup notes (shared state conflicts and macOS custom <code>pair</code> paths)</summary>

On Windows and macOS, cleanup stops if another pairing in the same private directory shares the desktop ID, desktop state path, or replay state path. Preserve both pairings’ files and any cleanup journal—do not delete conflicting files manually—and check [troubleshooting](../troubleshooting.md) before proceeding.

On macOS, cleanup of a pairing at `setup`-managed paths can proceed after full fingerprint confirmation in some cases of missing or partial key metadata or unavailable replay state. For custom `pair` paths, starting cleanup requires valid key metadata and a matching replay store. If state is busy, shared with another pairing, or of uncertain ownership, stop and preserve the files and cleanup journal. Interrupted explicit pairing uses the same `setup --resume` and `setup --cleanup` commands described above.

</details>

## Replace a device or delete the phone identity

Before retiring a phone or computer:

1. Decrypt any retained files using the working pairing or your independent recovery key.
2. Pair the new devices and re-encrypt to the new recipient plus your independent recovery key.
3. Verify both phone decryption and independent recovery before revoking the old pairing or deleting the old phone identity.

**Settings → My identity → Delete phone identity** removes **all** pairings and keys belonging to that Lumekey identity after native confirmation. To remove just one computer, use **Devices → Revoke pairing** instead. If a phone is lost, local computer cleanup does not revoke the phone. Updating recipients never revokes access to previously copied ciphertexts.
