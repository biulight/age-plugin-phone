---
title: "Choose a connection"
sidebar_position: 1
---

# Choose a connection

In Lumekey, open **Devices → Add computer**. For any new pairing, compare all 64 fingerprint characters before confirming on either device. Each decryption using the phone identity requires fresh native verification.

| Route | Best for | Which device goes first? | Before decrypting |
| --- | --- | --- | --- |
| **Foreground Wi-Fi (`wifi`)** | Everyday use on the same local network, no cable needed | **Phone first.** Tap **Wi-Fi pairing → Start waiting**, then run `setup` on the computer. | Keep Lumekey open on screen with **Wi-Fi auto-listen** enabled. |
| **Developer USB (`adb`, Android only)** | Wired use when USB debugging and ADB are enabled | **Computer first.** Run `setup` before tapping **Developer USB pairing → Connect to computer**. | Connect and authorize ADB. The computer launches the phone approval flow. |
| **QR (`qr`)** | Offline or cross-network fallback (depends on camera, lighting, and screen size) | **Computer first.** Run `age-plugin-phone setup --label "My PC" --transport qr`, scan the screen with Lumekey (**QR pairing → Scan pairing code**), then scan the phone's response with your computer's webcam. | Tap the top-right scan icon on **Home** to scan the computer's QR code, then hold the phone's response up to your computer's webcam. |

:::tip Remember the opposite pairing order
- **Wi-Fi**: **Phone first** (**Wi-Fi pairing → Start waiting**) → **Computer second** (`age-plugin-phone setup --label "My PC" --transport wifi`).
- **Developer USB**: **Computer first** (`age-plugin-phone setup --label "My PC" --transport adb`) → **Phone second** (**Developer USB pairing → Connect to computer**).
:::

Wi-Fi and Developer USB confirm pairing in a native dialog, while QR pairing uses a full-screen confirmation page. Choose **Fingerprints match · Pair** and confirm on the computer only after all 64 fingerprint characters match.

While waiting for a connection, tap **Cancel pairing** to stop. Once confirmation opens, cancel there. If locking the screen or switching apps closes the page, check **Devices** and the desktop result before [resuming an interrupted pairing](recovery.md#interrupted-setup).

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

Android automatically restarts local-network discovery if receive errors persist.

## Automatic routing and manual overrides

`setup` defaults to `auto`. Without explicit route hints, it first performs bounded Wi-Fi discovery. Exactly one eligible listener selects Wi-Fi; if no listener is found, Windows falls back to ADB and macOS falls back to QR. Ambiguous replies or discovery errors stop the attempt. Once sending begins, the plugin never races, switches, or silently retries another route.

`ble` is reserved and unavailable. For standard `age` decryption, environment overrides take precedence over the saved route.

## Pair or decrypt with QR and use the viewfinder {#qr-viewfinder}

For **QR pairing**, run `age-plugin-phone setup --label "My PC" --transport qr` on your computer first, then tap **QR pairing → Scan pairing code** in Lumekey. On the full-screen confirmation page, let your computer scan the complete sequence of response codes (if confirmation is disabled, unfold the phone or enlarge the app window so every frame fits), then verify all 64 fingerprint characters and confirm on both devices.

You can also switch an existing pairing to QR for decryption without re-pairing. Clear conflicting `AGE_PLUGIN_PHONE_ADB_SERIAL` and `AGE_PLUGIN_PHONE_WIFI_ADDRESS` overrides first, and check camera access in the actual caller. QR remains experimental.

The optional desktop viewfinder opens a small live camera preview window on your computer so you can align a phone screen (especially a small or folded cover screen) with your webcam. It is off by default; setting `AGE_PLUGIN_PHONE_QR_PREVIEW=1` enables it for both `age` decryption and QR pairing. The examples below select QR and enable the viewfinder—omit `AGE_PLUGIN_PHONE_QR_PREVIEW` to scan without a preview window. Replace `<identity-stub-path>` with your original public stub path and choose an unused output filename.

Run in a new PowerShell window and close it after the test.

```powershell
$env:AGE_PLUGIN_PHONE_TRANSPORT = "qr"
$env:AGE_PLUGIN_PHONE_QR_PREVIEW = "1"
age -d -i "<identity-stub-path>" -o recovered.txt example.age
```

On macOS, apply the settings to one invocation.

```sh
AGE_PLUGIN_PHONE_TRANSPORT=qr AGE_PLUGIN_PHONE_QR_PREVIEW=1 age -d -i '<identity-stub-path>' -o recovered.txt example.age
```

1. Tap the scan icon on **Home** in Lumekey and scan the computer’s request. Compare the complete **request fingerprint** on both screens. Complete fresh native verification only if every character matches.
2. Hold the entire response code and its white border in view of the computer’s camera. Drag the viewfinder to move it, and hover over it to reveal the controls: the eye button hides or restores the preview image while scanning continues. Even if the viewfinder window fails to open, background scanning can still continue.
3. The frame count in the viewfinder shows QR collection progress only—not whether decryption succeeded. Confirm successful decryption on the computer before tapping **Desktop received response** on Android and returning to Home.

To cancel scanning, choose **×** or press **Esc** with the viewfinder focused. The phone closes the response code when its countdown ends. After cancellation or expiry, start a new decryption on the computer, scan the new request, compare its fingerprint, and verify again.
