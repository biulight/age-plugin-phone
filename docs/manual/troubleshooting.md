---
title: "Troubleshooting"
sidebar_position: 6
---

# Troubleshooting

Start with read-only checks and preserve your pairing state. **Do not manually delete files inside the plugin's configuration folder** (such as keys, replay state, pending markers, or cleanup journals) to try to make a failed operation work.

## age cannot find the plugin {#plugin-not-found}

Check `age-plugin-phone --version` in the exact shell or app environment calling `age`. The executable must stay named `age-plugin-phone` (`age-plugin-phone.exe` on Windows). Reopen your terminal after updating `PATH`, and check GUI callers separately. Confirm the public identity stub is passed with `-i`, not `-R`.

Both the [Windows PowerShell installer](installation/windows.md#powershell-installer) and the [macOS install script](installation/macos.md#install-plugin) leave `PATH` unchanged:

- **Windows**: After adding the install folder (`%LOCALAPPDATA%\Programs\age-plugin-phone` by default) to your user `Path`, check `where.exe age-plugin-phone` and `Get-Command age-plugin-phone -All` in a new PowerShell window to make sure an older copy or wrapper does not take precedence. If replacement failed during an upgrade, keep any reported backup, close running plugin processes, and retry. If scripts are blocked on your system, use the portable ZIP instead.
- **macOS**: Run `type -a age-plugin-phone` in a new Terminal window. Put the directory for your chosen copy first in `PATH`. The Apple Silicon installer defaults to `~/.local/bin` and Cargo defaults to `~/.cargo/bin` (if you switched from Cargo to `install.sh`, you can run `cargo uninstall age-plugin-phone` to remove only the old executable without deleting pairing state). If Gatekeeper blocks the prebuilt plugin, keep it enabled and [build from source](installation/macos.md#build-from-source).
- **Intel Mac with T2**: If `dyld` cannot load `libswiftCore.dylib`, repeat the [source build](installation/macos.md#build-from-source) with `MACOSX_DEPLOYMENT_TARGET=14.0` and add `--force` to the Cargo command to rebuild the same version.

## Lost track of your stub path or recipient address

By default, `setup` saves your public identity stub (`identity-<hex>.txt`) inside:

- **Windows**: `%LOCALAPPDATA%\age-plugin-phone`
- **macOS**: `~/Library/Application Support/age-plugin-phone`

(Or under `AGE_PLUGIN_PHONE_CONFIG_DIR` if you set a custom directory.) Once you have the stub file path, reprint its public recipient at any time without connecting your phone:

```sh
age-plugin-phone recipients -i "<identity-stub-path>"
```

## Decryption hangs with no output

USB and Wi-Fi progress messages are off by default so standard `age` output stays clean. Set `AGE_PLUGIN_PHONE_MESSAGES=1` in the shell running `age` (see [environment variables](reference/commands.md#environment-variables)) to print payload-free hints showing which transport or phone step is waiting. Also check that your phone is unlocked and, for Wi-Fi, that Lumekey is open in the foreground with **Wi-Fi auto-listen** enabled.

## Hardware or phone verification is unavailable

Run `age-plugin-phone status` and recheck [platform prerequisites](support.md) and Lumekey's identity status (**Settings → My identity**). A supported OS version alone does not guarantee TPM, StrongBox, or Secure Enclave availability. Never replace hardware keys with software keys. Unlock your phone and complete its native verification prompt—cancelling requires starting a new request and never approves the next one.

## USB connection fails

Run `adb devices -l` locally. Resolve `unauthorized` on your phone, and select the device explicitly (`--adb-serial` / `AGE_PLUGIN_PHONE_ADB_SERIAL`) if several devices are connected. Start desktop `setup` **before** tapping **Developer USB pairing → Connect to computer** (tapping the phone button first can cause a USB connection failure). iOS cannot use Developer USB. Do not include device serial numbers in issue reports.

If you cancelled verification and the cable is still connected, start a new decryption on the computer. If the phone shows **Connection lost**, check the cable and ADB authorization first. Reconnecting still requires a new request from the computer and fresh phone verification.

If Developer USB reports a reverse port conflict or uncertain cleanup, inspect the target device with `adb -s SERIAL reverse --list` (replacing `SERIAL` with its serial number). If you confirm `tcp:47139` is a leftover rule from this plugin, remove only that rule with `adb -s SERIAL reverse --remove tcp:47139` (never clear all reverse rules); if you cannot tell what owns it, stop. After resolving the conflict, start a new decryption.

## Wi-Fi

On **Home**, the heading shows whether Lumekey can accept a request right now, while **Last request** records the previous attempt—seeing **Ready for requests** and **Request cancelled** at the same time is normal.

| What you see | What to do |
| --- | --- |
| **Request expired** | Check both clocks. Start a new request and verify promptly. A verification or delivery countdown reaching zero does not confirm the outcome. |
| **Request cancelled**, **Connection lost**, or **Verification timed out** | Wait for **Ready for requests**, then start a new decryption in `age` (or your app, such as Shine). The phone must ask again. |
| **Request stopped when the app left the foreground** | Keep Lumekey open on screen, wait for **Ready for requests**, and start a new decryption on your computer. |
| **Auto-listen is off** or **Can't listen on Wi-Fi** | Turn on **Wi-Fi auto-listen** on **Home**, check Wi-Fi and your paired devices, and wait for **Ready for requests**. |
| **Response delivery timed out** | The phone timed out while sending the response. Check the computer’s result. If decryption failed, wait for readiness and start a new request with fresh verification. |
| **Waiting for Wi-Fi** or **Resuming Wi-Fi** | Keep Lumekey open, reconnect to the local network, and wait for readiness. Listening resumes without resending your old request. |
| **Response sent** | Check the result on your computer before using the output—the phone cannot confirm whether file decryption succeeded. |
| `no complete phone response received over Wi-Fi` | Check **Last request** on Lumekey. From a closed connection alone, the computer cannot tell whether you cancelled. |
| `phone response rejected` | Check the system clocks on both devices and confirm you are using the matching pairing, then start a new request. |

If discovery or connection fails, check these in order:

1. For a new pairing, tap **Wi-Fi pairing → Start waiting** on your phone **before** running `setup`. For decryption, keep Lumekey in the foreground with **Wi-Fi auto-listen** enabled.
2. Confirm both devices share a reachable private IPv4 network. Guest Wi-Fi isolation, VLANs, VPN routing, and firewall policies can block discovery even on the same SSID.
3. Clear any stale Wi-Fi address or ADB environment overrides and run one discovery-only check:

```sh
age-plugin-phone wifi-doctor
age-plugin-phone wifi-doctor --identity-stub "<identity-stub-path>"
```

Use the first command while the phone is waiting for a new pairing, or the second for an existing pairing. It creates no pairing or decryption request. Exit code `0` means exactly one matching source replied; nonzero means failure. Multiple replies are an error, not a reason to guess which phone to use.

Discovery replies come **from** UDP port 47141 to an ephemeral desktop port. If discovery succeeds but the TCP connection fails, check that Lumekey is still in the foreground and that outbound TCP 47140 is allowed. A manual port probe can consume a waiting one-shot connection; always use `wifi-doctor` to test discovery.

<details>
<summary>Windows firewall helper (<code>windows-wifi-firewall.ps1</code>)</summary>

The PowerShell installer (`install.ps1`) copies only the EXE. If you installed with `install.ps1`, download and verify the [portable ZIP](installation/windows.md#portable-zip) (or use a matching source checkout) to get `windows-wifi-firewall.ps1`, and review it first. Select the path of the executable you actually use.

- **Windows 11 Private vs. Public Wi-Fi profile**: Windows 11 defaults new Wi-Fi networks to **Public**, and this helper intentionally refuses `Public` and `Domain` profiles. If `Get-NetConnectionProfile` shows `NetworkCategory : Public` on your **trusted home/private Wi-Fi**, switch that network to **Private** in Windows (*Settings → Network & internet → Wi-Fi → network properties*) first. Never switch untrusted public Wi-Fi to Private.
- **PowerShell script execution**: If your system blocks running local `.ps1` scripts, review the script contents first; on a managed work computer, keep organizational policies in place and ask your administrator to review the required firewall rule.

In PowerShell, select the exact installed executable and physical network interface (`InterfaceAlias`, such as `Wi-Fi` or `Ethernet`):

```powershell
Get-Command age-plugin-phone.exe -All | Select-Object Source
Get-NetConnectionProfile
$pluginExe = (Get-Command age-plugin-phone.exe -CommandType Application).Source
$lan = '<exact physical InterfaceAlias>'
$helper = '<absolute-path-to-windows-wifi-firewall.ps1>'
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Enable -Program $pluginExe -InterfaceAlias $lan -WhatIf
```

Inspect and preview (`-WhatIf`) need no elevation. If the printed scope is correct, open an **Administrator PowerShell**, reassign those same three variables, and run `Enable` without `-WhatIf`. It allows inbound UDP discovery replies only for that exact executable, interface, Private profile, and local subnet. Do not disable the firewall or bypass organizational policy.

```powershell
& $helper -Action Enable -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
```

To undo the allowance, preview then remove the exact rule:

```powershell
& $helper -Action Remove -Program $pluginExe -InterfaceAlias $lan -WhatIf
& $helper -Action Remove -Program $pluginExe -InterfaceAlias $lan
& $helper -Action Inspect -Program $pluginExe -InterfaceAlias $lan
```

Removal should report `Present=False`. A stored rule does not guarantee that active firewall or network policy permits traffic—ask your network administrator if outbound UDP 47141 / TCP 47140 is blocked. A discovery timeout alone does not prove a firewall fault. If you move the EXE or switch network interfaces, remove the old rule using its original path and interface before adding a new one.

</details>

## QR

- **Difficulty aiming a small screen at the webcam**: Enable the [optional desktop viewfinder](guides/transports.md#qr-viewfinder) (`AGE_PLUGIN_PHONE_QR_PREVIEW=1`) and keep the entire response code and its white border inside the frame.
- **Phone shows "Enlarge window for QR"**: Exit split-screen or pop-up view, or unfold/expand the Lumekey window so the full QR code can render.
- **Phone cannot scan the desktop request code**: Widen the terminal window or zoom out slightly so the request QR code does not wrap across lines.
- **Computer does not scan the phone response**: Check camera permission for the exact caller (Terminal or GUI app) and make sure no other app holds exclusive camera access. Even if the preview window fails to open, background scanning can still continue.
- **Camera access denied on the phone**: Allow Lumekey to use the camera in Android settings, then scan again.
- **`QR response scan timed out`, invalid response or cancellation**: Start a new decryption on the computer, scan the new request, check the full **request fingerprint** and verify again. Never present a previous response to the new request.

## Setup stops or private state is unavailable

Do not overwrite an existing stub. Use [Recover interrupted setup](guides/recovery.md#interrupted-setup) for the recorded attempt, and confirm that pairing and `age` use the same configuration root (`AGE_PLUGIN_PHONE_CONFIG_DIR`). Missing or corrupt private state is fatal even when passing multiple `-i` identities. Never restore an old backup snapshot to bypass it—use your independent recovery key if the original pairing is unavailable.

## Tag decryption fails

Check which client encrypted the file. For a P-256 tag address (`age1tag1…`), `age` 1.4.0 and `rage` 0.13.0 write `p256tagv2`. Run `age-plugin-phone --version` in the shell where you use `age` and check **Settings → About Lumekey** on the phone. If either version is out of date, [upgrade in place](guides/recovery.md#upgrade-in-place) or use the independent recovery key included at encryption.

For legacy `p256tag` files, confirm you are using the original public stub, paired computer, and phone identity. Exporting a different recipient cannot change an existing file; see [recipient choices](guides/recipients.md).

## Report an unresolved problem

Include product and `age` versions, OS and hardware capability category, selected transport, the failing step, and a sanitized error category. Exclude private keys, file keys, plaintext, QR contents, raw payloads, device serials, and private state paths. Use synthetic data for reproduction and file issues in the repository's [issue tracker](https://github.com/biulight/age-plugin-phone/issues); follow [SECURITY.md](https://github.com/biulight/age-plugin-phone/blob/main/SECURITY.md) for security reports.
