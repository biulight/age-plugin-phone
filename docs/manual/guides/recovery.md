---
title: "Upgrade, revoke, and recover"
sidebar_position: 4
---

# Upgrade, revoke, and recover

Before changing devices, upgrading, or deleting state, verify that an **independent recovery key** (a standard `age` key stored offline outside this plugin—for example in a password manager, encrypted USB drive, or paper backup) can decrypt every file you want to keep without your phone or paired computer.

## What happens if a device changes?

| Situation | Impact on existing files | What to do |
| --- | --- | --- |
| **Upgrade from Beta 3–6 to Beta 7** | Existing `phone`, `p256tag`, and `p256tagv2` files stay readable and your pairing is preserved | Update the desktop plugin first, then install the new APK over the existing app ([steps below](#upgrade-in-place)). |
| **Phone lost, reset, or Lumekey uninstalled** | You cannot rely on access to the original phone key | Decrypt with your **independent recovery key**, then re-encrypt for a new pairing. Reinstalling Lumekey cannot restore old keys. |
| **Computer lost, wiped, or replaced** | Old `phone` (`age1phone1…`) files need the independent recovery key; old `tag` (`age1tag1…`) files may remain accessible after pairing a new computer to the same surviving phone identity | Decrypt retained `phone` files with your recovery key and re-encrypt for the new pairing. |
| **Second phone paired to the same computer** | Still depends on that single computer's hardware key | Does **not** replace an independent offline recovery key. |

## Before upgrading

Beta remains a technical-testing stage: prerelease versions do not promise automatic migration or downgrade support. Read the [release notes](../reference/releases.md) for affected versions and update order before changing versions.

If a future update requires re-pairing, test independent recovery and recover retained files before removing old state. Never clear uncertain replay state or restore an old backup/snapshot to make incompatible versions work—a downgrade is not a recovery procedure.

## Upgrade without replacing the pairing {#upgrade-in-place}

When upgrading from Beta 3–6 to **Beta 7**, keep your existing protocol v2 pairing, desktop state, public identity stub, phone keys, and tag address. Your existing files stay readable without re-encryption.

1. **Check your recovery key first** — disconnect the phone and verify your independent recovery key can open any files you want to keep. Stop before updating if recovery fails.
2. **Update the desktop plugin first** — install Beta 7 using the [Windows](../installation/windows.md) or [macOS](../installation/macos.md) guide while keeping your existing configuration folder and public stub untouched. Confirm `age-plugin-phone --version` reports `0.1.0-beta.7` (restart Shine on Windows if you changed `PATH`).
3. **Install the Beta 7 Android APK over the existing app** — update in place (build `1003`) without uninstalling Lumekey or clearing app data. Android automatically checks that the signing certificate matches; if it reports a signing conflict or Lumekey asks to create a new identity, stop and preserve both devices’ state.
4. **Verify your pairing** — open **Settings → About Lumekey** to confirm `0.1.0-beta.7`, check that your computer still appears under **Devices**, and test decrypting a file with your original stub. Do not run `setup` again—a new pairing cannot recover old paired `phone` files.

<details>
<summary>Optional: strict upgrade verification checklist</summary>

- Before updating, note all 64 characters of your computer’s pairing fingerprint in Lumekey (**Devices**) and test decrypting retained files with both the original stub and the independent recovery key.
- After updating the desktop plugin, test the existing pairing before installing the new APK.
- Before installing the APK, compare `certificate_sha256` in `android-signature-verification.txt` with your previous release’s trusted record.
- After updating Lumekey, re-verify all 64 fingerprint characters under **Devices**, then test both retained files and a new disposable test file. To verify `phone`, `p256tag`, and `p256tagv2` independently, use a separate test file per format containing only that single phone recipient plus one recovery recipient (see [recipient choices](recipients.md)).

</details>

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
