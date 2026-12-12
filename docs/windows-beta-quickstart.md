# Windows Beta quick start

Use disposable data and an independent recovery identity. Read the versioned notes
in this ZIP for compatibility and upgrade instructions. The online manual covers
published releases. [English](https://biulight.github.io/age-plugin-phone/installation/windows)
· [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/installation/windows)

## Prerequisites

Use Windows 11 x64 with TPM 2.0, age, Android platform-tools and a phone with
StrongBox P-256 and strong biometrics. Check the ZIP and matching APK against
their checksums and signature records. Keep the private test root out of the
Windows trust store. Extract the ZIP, add its folder to `PATH` and run
`age-plugin-phone --version` and `age-plugin-phone status`. Install the matching
APK. On first use, create the StrongBox identity if one is missing. Preserve
existing app data and pairings when updating.

## Pair

For a new pairing, authorize the intended USB device and run
`age-plugin-phone setup --label "Test laptop" --transport adb` before tapping
**Pair · USB**. Compare the entire fingerprint on both devices before confirming.
Keep the printed identity-stub path and public recipient.

## Verify phone and recovery decryption

Encrypt a disposable file to both the phone recipient and a separate recovery
recipient. Decrypt once with fresh phone approval, then with the recovery key
and the phone disconnected. [Step-by-step example](https://biulight.github.io/age-plugin-phone/quick-start)

## Opt in to the native tagged recipient

The default is `phone`. Before using `tag`, check the encrypting client and both
endpoint versions against the included release notes.
[Recipient guide](https://biulight.github.io/age-plugin-phone/guides/recipients)
