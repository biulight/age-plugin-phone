# Windows Beta quick start

Use disposable data and an independent recovery identity. Read the versioned notes
in this ZIP for compatibility and upgrade instructions. The online manual covers
published releases. [English](https://biulight.github.io/age-plugin-phone/installation/windows)
· [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/installation/windows)

## Prerequisites

Use Windows 11 x64 with TPM 2.0, age and a phone with
StrongBox P-256 and strong biometrics. From Beta 7 the Windows EXE is unsigned.
SmartScreen may warn on first use. Check the ZIP and matching APK against
`SHA256SUMS.txt`, then verify the extracted `age-plugin-phone.exe` against
its own entry. Compare the APK signer with `android-signature-verification.txt`
and the installed app before updating. Add the EXE folder to `PATH` and run
`age-plugin-phone --version` and `age-plugin-phone status`. Install the matching
APK. In Lumekey, choose **Get started → Create identity** only on first use.
When updating, keep existing app data and check the original pairing in **Devices**.

## Pair

In Lumekey, choose **Add computer**. Use one of the following routes.

- Wi-Fi — Tap **Wi-Fi pairing → Start waiting**, then run
  `age-plugin-phone setup --label "Test laptop" --transport wifi`. For decryption,
  enable **Wi-Fi auto-listen** and keep Lumekey in the foreground.
- Developer USB — Install Android platform-tools, authorize the intended USB device
  and run `age-plugin-phone setup --label "Test laptop" --transport adb` before
  tapping **Developer USB pairing → Connect to computer**.

Compare all 64 fingerprint characters before confirming on either device.
Keep the printed identity-stub path and public recipient.

## Verify phone and recovery decryption

Encrypt a disposable file to both the phone recipient and a separate recovery
recipient. Decrypt once with fresh phone approval, then with the recovery key
and the phone disconnected. [Step-by-step example](https://biulight.github.io/age-plugin-phone/quick-start)

## Opt in to the native tagged recipient

The default is `phone`. Before using `tag`, check the encrypting client and both
endpoint versions against the included release notes.
[Recipient guide](https://biulight.github.io/age-plugin-phone/guides/recipients)
