---
title: "Choose a connection"
sidebar_position: 1
---

# Choose a connection

In Lumekey, open **Devices → Add computer**. For any new pairing, compare all 64 fingerprint characters before confirming on either device. Every decryption requires fresh native verification.

| Route | Which device goes first? | Before decrypting |
| --- | --- | --- |
| **Foreground Wi-Fi (`wifi`)** | **Phone first.** Tap **Wi-Fi pairing → Start waiting**, then run `setup` on the computer. | Keep Lumekey open on screen with **Wi-Fi auto-listen** enabled. |
| **Developer USB (`adb`, Android only)** | **Computer first.** Run `setup` before tapping **Developer USB pairing → Connect to computer**. | Connect and authorize ADB. The computer launches the phone approval flow. |
| **QR (`qr`, experimental)** | **Computer first.** Run `setup --transport qr`, scan the screen with Lumekey (**QR pairing → Scan pairing code**), then scan the phone's response with your computer's webcam. | Tap the scan icon on **Home** to scan the computer's QR code, then hold the phone's response up to your computer's webcam. |

:::tip Remember the opposite pairing order
- **Wi-Fi**: **Phone first** (**Wi-Fi pairing → Start waiting**) → **Computer second** (`setup --transport wifi`).
- **Developer USB**: **Computer first** (`setup --transport adb`) → **Phone second** (**Developer USB pairing → Connect to computer**).
:::

If you are still waiting for a Wi-Fi or USB connection, tap **Cancel pairing** to stop. If the native confirmation dialog is already open, cancel there.

## Developer USB

```sh
adb devices -l
age-plugin-phone setup --label "My PC" --transport adb
```

The phone's pairing button makes one immediate connection attempt. Tapping **Connect to computer** before desktop `setup` is ready can cause a **USB connection failed** error. With multiple Android devices connected, add `--adb-serial SERIAL` to `setup` and set `AGE_PLUGIN_PHONE_ADB_SERIAL` for subsequent `age` calls. Do not combine ADB selection with a Wi-Fi address override.

ADB access is broader than this app needs—authorize only computers you trust. Neither the cable nor ADB authorization approves decryption.

## Foreground Wi-Fi

Connect both devices to a reachable local IPv4 network. On the phone, tap **Wi-Fi pairing → Start waiting** first, then run on your computer:

```sh
age-plugin-phone setup --label "My PC" --transport wifi
```

For decryption, enable **Wi-Fi auto-listen** on **Home** and wait for **Ready for requests**. Auto-listen starts off, remembers your choice, and accepts only existing pairings. Because Lumekey uses no cloud push server, auto-listen works only while the app is open in the foreground and cannot wake it in the background.

Turning off auto-listen interrupts any active request. After returning to the foreground or reconnecting to Wi-Fi, wait for **Ready for requests** and start a new decryption on the computer. Resuming listening never replays an old request.

A pairing created with `--transport wifi` remembers Wi-Fi-only routing. Discovery normally needs no IP address. Use [Wi-Fi diagnostics](../troubleshooting.md#wi-fi) if discovery fails; a timeout alone does not prove a firewall problem.

## Automatic routing and manual overrides

`setup` defaults to `auto`. Without explicit route hints, it first performs bounded Wi-Fi discovery. Exactly one eligible listener selects Wi-Fi; if no listener is found, Windows falls back to ADB and macOS falls back to QR. Ambiguous replies or discovery errors stop the attempt. Once sending begins, the plugin never races, switches, or silently retries another route.

For standard `age` decryption, an environment override takes precedence over the pairing's saved route. To try QR with an existing pairing in PowerShell:

```powershell
$env:AGE_PLUGIN_PHONE_TRANSPORT = "qr"
age -d -i "<identity-stub-path>" -o recovered.txt example.age
Remove-Item Env:AGE_PLUGIN_PHONE_TRANSPORT
```

Or for one macOS invocation:

```sh
AGE_PLUGIN_PHONE_TRANSPORT=qr age -d -i '<identity-stub-path>' -o recovered.txt example.age
```

Clear conflicting `AGE_PLUGIN_PHONE_ADB_SERIAL` or `AGE_PLUGIN_PHONE_WIFI_ADDRESS` overrides first. QR changes only the connection, not the pairing. Camera access must work in the actual caller; a Terminal success does not prove GUI permissions. QR/tag physical coverage remains incomplete. `ble` is accepted as a reserved option but fails as unavailable.
