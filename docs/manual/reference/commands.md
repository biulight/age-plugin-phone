---
title: "Commands and environment variables"
sidebar_position: 1
---

# Commands and environment variables

Use this reference with **0.1.0-rc.1**. For everyday use, prefer `setup` (which manages local file paths automatically). Run `age-plugin-phone --help` or `age-plugin-phone <command> --help` for full CLI usage. Running `age-plugin-phone` without a subcommand is equivalent to `status`.

## Everyday commands

| Command | Options and defaults | Result or restriction |
| --- | --- | --- |
| `status` | No options | Read-only implementation and platform capability report |
| `setup` | `--label LABEL`; `--recipient-type phone\|tag` (default `phone`); `--transport auto\|adb\|ble\|wifi\|qr` (default `auto`); optional `--adb-serial SERIAL`, `--json` | Creates a pairing using managed hardware paths; `--label` is required for a new setup |
| `setup --resume` | Optional `--recipient-type`, `--json` | Finishes only a locally confirmed setup; cannot combine with `--label`, `--cleanup`, `--transport`, or `--adb-serial` |
| `setup --cleanup` | No JSON output | Removes the exact incomplete attempt after confirmation; cannot combine with `--resume`, `--label`, `--transport`, or `--adb-serial` |
| `recipients` | Required `-i` / `--identity PATH`; `--recipient-type phone\|tag` (default `phone`) | Prints one public address without contacting the phone or reading private state |
| `wifi-doctor` | Optional `--identity-stub PATH` | Runs one bounded local-network discovery check (omitted path checks new-pairing mode; provided path checks that existing pairing) |
| `remove-desktop-state` | Required `--identity-stub PATH` | Destructive exact-pairing cleanup with full-fingerprint confirmation |
| `remove-orphaned-desktop-state` | Required `--locator PATH` | Destructive orphan cleanup; requires an exact canonical locator directly under the configuration root |

The `tagged_recipient` line in `status` lists `p256tag` and `p256tagv2` for the desktop plugin. Check the phone version separately in Lumekey under **Settings → About Lumekey**. Test a disposable file to confirm both devices work together.

See [recovery](../guides/recovery.md) before cleanup. `ble` is reserved and unavailable.

## Setup JSON

New setup and resume accept `--json`. Successful stdout contains exactly one object:

```json
{"schema_version":1,"identity_path":"<public-stub-path>","recipient":"<public-recipient>"}
```

Prompts, QR presentation, fingerprint confirmation, and warnings remain on stderr. Failure emits no success object. Cleanup has no JSON mode. JSON does not bypass interaction or native phone verification.

## Advanced diagnostics

These commands are not the normal encryption/decryption interface; use `age` for files.

| Command | Required options | Optional options |
| --- | --- | --- |
| `pair` | `--label`, `--desktop-state`, `--identity-output`, `--replay-state` | `--recipient-type` (default `phone`), `--transport` (default `auto`), `--adb-serial` |
| `unwrap` | `--identity-stub`, `--desktop-state`, `--replay-state`, `--stanza-arg`, `--stanza-body` | `--caller-hint`, `--transport` (default `auto`), `--adb-serial`, `--wifi-address` |
| `qr-capture-probe` | None | `--label` (default `Desktop QR capture probe`), `--cycles` (default `12`), `--html-output PATH` |

`pair` uses create-only paths. On Windows and macOS, private desktop and replay state must be direct children of the protected configuration root; existing or uncertain state cannot be reused.

On Windows, the desktop state, replay state, automatically derived replay lock (`<replay-state>.lock`), and public stub must all have distinct, unused paths. Choose fresh paths if they conflict, and preserve the existing files.

On macOS, give `pair` three distinct absolute paths for `--desktop-state`, `--replay-state`, and `--identity-output` with distinct filenames even across directories. Use only lowercase ASCII letters, digits, dots, underscores, and hyphens, avoiding reserved extensions (`.cbor`, `.lock`, `.pending`) and prefixes (`.replace-`, `.state-`). The public stub may live outside the configuration root.

`unwrap` operates on one stanza, not an encrypted file; do not collect raw stanza or request values in reports. `qr-capture-probe` exercises capture only, not a complete pairing or decryption; do not publish its QR output. Hidden age protocol and cleanup-helper commands are not user interfaces.

## Environment variables {#environment-variables}

Set these in the process that launches `age`. `setup` and explicit diagnostic commands use their own transport flags.

| Variable | Default | Meaning |
| --- | --- | --- |
| `AGE_PLUGIN_PHONE_TRANSPORT` | Saved pairing choice | Overrides standard-age transport; accepts `auto`, `adb`, `wifi`, `qr`, reserved `ble` |
| `AGE_PLUGIN_PHONE_ADB_SERIAL` | No explicit device | Chooses the intended Android device for standard-age calls; required with multiple ADB devices |
| `AGE_PLUGIN_PHONE_WIFI_ADDRESS` | Discovery when eligible | Diagnostic private IPv4 endpoint including port; no address is normally needed |
| `AGE_PLUGIN_PHONE_QR_PREVIEW` | Off | `1`, `true`, `yes`, or `on` (case-insensitive, surrounding whitespace ignored) enables the [QR viewfinder](../guides/transports.md#qr-viewfinder) on Windows and macOS for both `age` decryption and QR pairing. Select the `qr` transport separately |
| `AGE_PLUGIN_PHONE_MESSAGES` | Off | Enables payload-free desktop progress hints for `1`, `true`, `yes`, or `on` (case-insensitive, surrounding whitespace ignored); QR is still visible when off |
| `AGE_PLUGIN_PHONE_CONFIG_DIR` | `%LOCALAPPDATA%\age-plugin-phone` (Windows) or `~/Library/Application Support/age-plugin-phone` (macOS) | Absolute alternate configuration root; use the same value for pairing and subsequent `age` calls |

Managed `setup` writes public identity stubs (`identity-<hex>.txt`) and private pairing files under the configuration root above.

ADB and Wi-Fi hints cannot be combined. Explicit route hints can suppress automatic discovery and must match the selected transport. Remove an environment variable rather than setting an empty or malformed value to clear an override. Do not move or restore plugin state to change configuration roots; see [recovery](../guides/recovery.md).

For multiple Android devices, set `$env:AGE_PLUGIN_PHONE_ADB_SERIAL = "SERIAL"` in PowerShell and clear it afterward with `Remove-Item Env:AGE_PLUGIN_PHONE_ADB_SERIAL`. On macOS, use a one-command assignment such as `AGE_PLUGIN_PHONE_ADB_SERIAL=SERIAL age -d -i "<identity-stub-path>" -o recovered.txt example.age`. Replace `<identity-stub-path>` with the public stub path printed by `setup` and `SERIAL` with the intended device's serial number. Keep the serial number private.

### Installer environment variables

Both the [Windows](../installation/windows.md#powershell-installer) and [macOS (Apple Silicon)](../installation/macos.md#install-plugin) install scripts read these optional variables before running:

| Variable | Default | Meaning |
| --- | --- | --- |
| `AGE_PLUGIN_PHONE_INSTALL_DIR` | `%LOCALAPPDATA%\Programs\age-plugin-phone` (Windows) or `~/.local/bin` (macOS) | Dedicated absolute local install directory without symlinks/junctions, outside the configuration root and Cargo directories |
| `AGE_PLUGIN_PHONE_VERSION` | The installer's own release | Target version to install (optional `v` prefix). In the `0.1.0` series, Windows supports Beta 7+, macOS supports Beta 8+, and both accept RCs and `0.1.0`. `latest` requires a published stable release |
