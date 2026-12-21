---
title: "Upgrade, revoke, and recover"
sidebar_position: 4
---

# Upgrade, revoke, and recover

Before changing devices, upgrading, or deleting state, verify that an **independent recovery key** (a standard `age` key stored offline outside this plugin—for example in a password manager, encrypted USB drive, or paper backup) can decrypt every file you want to keep without your phone or paired computer.

## What happens if a device changes?

| Situation | Impact on existing files | What to do |
| --- | --- | --- |
| **Phone lost, reset, or Lumekey uninstalled** | You cannot rely on access to the original phone key | Decrypt with your **independent recovery key**, then re-encrypt for a new pairing. Reinstalling Lumekey cannot restore old keys. |
| **Computer lost, wiped, or replaced** | Old `phone` (`age1phone1…`) files need the independent recovery key; old `tag` (`age1tag1…`) files may remain accessible after pairing a new computer to the same surviving phone identity | Decrypt retained `phone` files with your recovery key and re-encrypt for the new pairing. |
| **Second phone paired to the same computer** | Still depends on that single computer's hardware key | Does **not** replace an independent offline recovery key. |

## Upgrade without replacing the pairing {#upgrade-in-place}

Keep your phone identity, desktop pairing state, and public identity stub—skip `setup`. A new pairing cannot open the original pairing’s `phone` files. See [what changed in RC 1](../reference/releases.md#rc-1).

1. **Verify recovery first.** Disconnect the phone and confirm your independent recovery key can open any files you want to keep. Stop if that fails.
2. **Update the desktop plugin first.** Follow the [Windows](../installation/windows.md) or [macOS](../installation/macos.md) guide, confirm `age-plugin-phone --version` reports `0.1.0-rc.1`, and restart Shine if you use it. If you switched from Cargo to `install.sh` on Apple Silicon, confirm `~/.local/bin` comes first on `PATH` (or run `cargo uninstall age-plugin-phone` to remove only the old executable without deleting pairing state).
3. **Install the signed APK over the existing app.** Never uninstall Lumekey or clear its data to fix an upgrade. If Android reports a signing conflict or Lumekey asks to create a new identity, stop and preserve both devices’ state.
4. **Verify your pairing.** Check `0.1.0-rc.1` in **Settings → About Lumekey**, confirm your computer still appears under **Devices**, and test decrypting an existing file with your original stub.

<details>
<summary>Strict upgrade verification checklist (recommended for thorough checks)</summary>

- **Before updating**: Note the original phone address and privately record all 64 characters of your computer’s pairing fingerprint under **Devices**. Open retained files with the original stub and phone approval, then disconnect the phone and open them with only your independent recovery key, comparing results byte for byte.
- **After updating the desktop**: Reconnect your phone and test opening retained files with the new desktop plugin and the existing phone app before updating Lumekey.
- **Before installing the APK**: Compare `certificate_sha256` in `android-signature-verification.txt` against the trusted record from your previous installation; stop if it differs.
- **After updating Lumekey**: Re-verify that the public address, device list, and all 64 pairing fingerprint characters are unchanged. Test both retained and new test files with phone approval and offline independent recovery. To check `phone`, `p256tag`, and `p256tagv2` separately, use one test file per format (each also encrypted to your recovery recipient; see [recipient choices](recipients.md)).

</details>

Never downgrade, restore replay files from an older backup snapshot, copy pairing state with a device migration tool, or manually delete files inside the config folder to work around an upgrade problem.

## Recover interrupted setup {#interrupted-setup}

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
2. Tap **Revoke pairing**. Compare all 64 characters again in the native dialog, then tap **Revoke desktop** only if every character matches. Cancelling leaves the pairing in place.
3. Only after revoking on the phone, remove the local state on your computer:

```sh
age-plugin-phone remove-desktop-state --identity-stub "<identity-stub-path>"
```

Compare the displayed fingerprint with the one you saved. Only if all 64 characters match, enter it in full. This deletes that exact pairing's local state and public stub (it does not revoke the phone remotely). If interrupted, rerun the exact same command with the same stub path.

If the public stub file is already lost, locate the exact private locator file directly inside your configuration folder (`%LOCALAPPDATA%\age-plugin-phone` on Windows or `~/Library/Application Support/age-plugin-phone` on macOS, unless `AGE_PLUGIN_PHONE_CONFIG_DIR` is set) and run:

```sh
age-plugin-phone remove-orphaned-desktop-state --locator "<absolute-locator-path>"
```

Never use wildcards or guess by computer name. Prefer stub-based cleanup whenever possible. On macOS, cleaning up this computer’s local records does not guarantee every copied key reference on the same Mac was destroyed—always rely on phone-side revocation as authoritative.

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

In **Settings → My identity → Delete phone identity**, check the **Public recipient** and **Pairings affected** in the native confirmation. Choose **I verified recovery. Delete** only after verifying independent recovery for the files you need. Deletion permanently removes the phone key and revokes all pairings. Encrypted files remain, but you may permanently lose access to them.

If deletion was interrupted, return to **My identity**, expand **Delete phone identity** and choose **Finish identity cleanup**. In the native dialog, choose **Finish cleanup** to remove the remaining keys and pairings.

To remove just one computer, use **Devices → Revoke pairing** instead. If a phone is lost, local computer cleanup does not revoke the phone. Updating recipients never revokes access to previously copied ciphertexts.
