# Apple Silicon quick start

This ARM64 package and `install.sh` are for Apple Silicon. On Intel Macs
with T2, [build from source](https://biulight.github.io/age-plugin-phone/installation/macos#build-from-source).

Use macOS 14 or later with Secure Enclave, age and Lumekey on an ARM64
Android phone with StrongBox P-256 and strong biometrics. Use disposable
data with an independent recovery recipient.

## Build and inspect

The prebuilt CLI needs no Rust or Xcode. Check the archive and extracted
`age-plugin-phone` against their separate entries in the matching Release's
`SHA256SUMS.txt`. Verify and inspect the separate `install.sh` before running
`sh ./install.sh` if you prefer scripted installation. The linker ad-hoc
signature has no Developer ID or notarization. Stop if Gatekeeper blocks it.
Do not remove quarantine attributes or change system security settings.

Keep the manual copy in its own folder or use the installer's default
`~/.local/bin`. Put your chosen directory first on PATH and restart Shine.
Check `type -a age-plugin-phone` for older copies including Cargo. Run the
verified binary by absolute path with `--version` and `status`. A read-only
status check cannot establish key usability.

## Pair the Android phone

Already paired? Skip setup. Follow the enclosed versioned notes before
changing either device. Preserve your original public stub and desktop state.
For a new pairing install the matching APK, keep Lumekey in the foreground,
choose **Add computer → Wi-Fi pairing → Start waiting** and run
`age-plugin-phone setup --label "My Mac" --transport wifi`.
Compare all 64 fingerprint digits on both devices before confirming.
Save the recipient and public stub path privately.

## Exercise standard age and recovery

Encrypt a disposable file to your phone recipient and a separate recovery
recipient. Decrypt with only the public stub and fresh phone verification.
Disconnect the phone and repeat with only the independent recovery key.
Compare both results with the original file.

## Interrupted attempts and reinstall

After cancellation start a fresh request. Never restore replay files or
delete pairing data to force a retry. Keep the original Cargo copy when
switching installers. Reinstalling the CLI cannot replace a lost pairing.

## Automatic discovery with multiple network interfaces

Keep the phone on the same reachable Wi-Fi network. Allow local network
access for the caller. For QR, allow camera access for the actual caller.

## Source candidate: optional native tag recipients

Keep `phone` as the default. The tag address serves both `p256tag` and
`p256tagv2`. See the versioned notes for the upgrade checks.

[English](https://biulight.github.io/age-plugin-phone/installation/macos)
· [简体中文](https://biulight.github.io/age-plugin-phone/zh-Hans/installation/macos)
