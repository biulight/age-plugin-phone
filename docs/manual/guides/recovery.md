---
title: "Upgrade, revoke, and recover"
sidebar_position: 4
---

# Upgrade, revoke, and recover

Before changing devices or deleting state, prove that an independent recovery identity decrypts every retained test file. Recovery must work without the original phone, desktop hardware keys, or plugin state. A public stub alone and a second phone paired only to the same desktop do not provide that protection.

## Before upgrading

Beta remains a limited technical-testing stage. Prerelease versions before protocol freeze may
make clearly announced breaking changes; cross-version compatibility, automatic migration and
downgrade support are not promised. Read the release-specific affected versions, required endpoint
update order and whether re-pairing or re-encryption is needed.

For a breaking update, verify independent recovery and recover retained test files before removing
required keys or state. Update the required endpoints, complete any new pairing with full fingerprint
comparison, then encrypt to the new recipient plus independent recovery and verify both paths.
If the data is explicitly disposable, you may instead choose to discard it. Do not clear uncertain
replay state or restore an old snapshot to make incompatible versions work. A downgrade is not a
recovery procedure.

## Upgrade without replacing the pairing

When upgrading from Beta 3 to Beta 4, keep your protocol v2 pairing, desktop state, public identity stub, phone keys and tag address. You can keep using your existing files without re-encrypting them.

1. Disconnect the phone and open a retained test file with the independent recovery identity. If that fails, stop before updating.
2. Check the [Beta 4 packages](https://github.com/biulight/age-plugin-phone/releases/tag/v0.1.0-beta.4) against their checksums and signature records. Keep the Windows private test root out of the system trust store.
3. Update the desktop plugin first. In the shell where you run age, check that `age-plugin-phone --version` reports `0.1.0-beta.4`.
4. Install the Android APK over the existing app. If Android reports a signing conflict, stop. Do not uninstall the app, clear its data or create a replacement identity.
5. Reconnect the phone. Open a test file using the existing pairing and fresh phone verification. Then disconnect the phone and open the same file with the independent recovery identity.

`cargo uninstall age-plugin-phone` removes the executable, not pairing state. Reinstallation does not restore lost hardware keys. Do not restore replay files from an older snapshot, copy pairing state through a device migration tool, or delete pending markers to make a request work. Windows and macOS do not guarantee detection of older valid desktop replay snapshots.

## Recover interrupted setup

Only resume an attempt whose full fingerprint was already confirmed and durably recorded:

```sh
age-plugin-phone setup --resume
```

If its public file was created as tag, repeat `--recipient-type tag`. To abandon an incomplete attempt:

```sh
age-plugin-phone setup --cleanup
```

Cleanup deletes the exact journaled incomplete attempt. Inspect the displayed fingerprint or setup code and type the confirmation yourself. If the phone already committed the pairing, revoke that record on the phone as well. Neither command resets an uncertain replay store. If state is corrupt or the command refuses, stop and consult [troubleshooting](../troubleshooting.md).

## Revoke and remove a pairing

These operations are destructive. First test independent recovery. On the phone, select the intended entry under **Paired desktops**, compare its complete fingerprint, and complete native revocation confirmation. Then remove its desktop state:

```sh
age-plugin-phone remove-desktop-state --identity-stub '<identity-stub-path>'
```

Inspect and type the complete fingerprint. This removes the exact pairing's local state and supplied public stub. It does not revoke the phone remotely. If interrupted, repeat the same command with the same stub path; it resumes only its journaled target.

If the stub is already unavailable, use recovery-only orphan cleanup after identifying the exact canonical locator file directly inside your configuration root (by default `%LOCALAPPDATA%\age-plugin-phone` on Windows or `~/Library/Application Support/age-plugin-phone` on macOS, unless `AGE_PLUGIN_PHONE_CONFIG_DIR` was set):

```sh
age-plugin-phone remove-orphaned-desktop-state --locator '<absolute-locator-path>'
```

Never use a wildcard or guess by the desktop label. This command does not find/delete public stubs or revoke the phone. Prefer stub-based cleanup whenever possible. On macOS, removal of local key references is not proof that every copied reference on the same Mac is destroyed; phone-side revocation is authoritative.

On macOS, cleanup of a pairing at `setup`-managed paths can proceed after full
fingerprint confirmation in some cases of missing or partial key metadata or
unavailable replay state. For custom `pair` paths, starting cleanup requires valid
key metadata and a matching replay store. If state is busy, shared with another
pairing or of uncertain ownership, stop and preserve the files and cleanup journal.
Interrupted explicit pairing uses the same `setup --resume` and `setup --cleanup`
commands described above.

## Replace a device or delete the phone identity

New pairing does not recover old phone v2 ciphertext. Old tag ciphertext may remain accessible through a newly confirmed pairing to the same surviving phone identity; lost hardware keys are not restored. Before retiring either endpoint:

1. Decrypt retained test files using the original working pairing or an independent recovery recipient included when they were encrypted.
2. Pair the new devices and encrypt anew to the new recipient plus independent recovery.
3. Verify both paths before revoking the old pairing or deleting the old phone identity.

Phone identity deletion removes its pairings and keys after native destructive confirmation. If the phone is lost, local cleanup is still not phone revocation. If no usable recipient was included in the original encryption, re-pairing cannot recover the file. Changing recipients does not revoke access to old ciphertext copies.
