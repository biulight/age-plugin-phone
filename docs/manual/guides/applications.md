---
title: "Daily use and application integration"
sidebar_position: 3
---

# Daily use and application integration

After completing [Encrypt and decrypt your first file](../quick-start.md), configure compatible callers with your public recipient for encryption and your public identity-stub path for decryption. Callers must be able to find both `age` and `age-plugin-phone` on their `PATH`.

:::tip Need to look up your stub path or recipient again?
By default, `setup` saves your public identity stub (`identity-<hex>.txt`) under `%LOCALAPPDATA%\age-plugin-phone` on Windows or `~/Library/Application Support/age-plugin-phone` on macOS. You can reprint its public recipient at any time without connecting the phone by running `age-plugin-phone recipients -i "<identity-stub-path>"`.
:::

## Use age directly

```sh
age -e -r "<phone-recipient>" -r "<recovery-recipient>" -o example.age example.txt
age -d -i "<identity-stub-path>" -o recovered.txt example.age
```

Pass the stub to `-i` (not `-R`, which is for recipient lists). Encryption needs no phone authorization. Decryption is interactive: keep the phone reachable and approve each native verification prompt—no unattended or cached-approval mode exists. Always use a fresh output filename and check the exit status before using decrypted data.

You can pair multiple computers to one phone (each computer keeps its own pairing and stub) and pass multiple identity files to `age` using repeated `-i` flags. Beta 2 and later let `age` continue past a valid v2 phone stanza that targets a different identity. Missing or corrupt private state is still fatal, and once a pairing is selected, cancellation or failure never falls back to another pairing.

## Use Shine or another compatible application

Shine (an age-based secrets manager) uses the standard `age` CLI and does not need `rage`. Configure its public recipients and local identity-stub paths using the [Shine environment guide](https://biulight.github.io/shine/guides/environment) and [configuration reference](https://biulight.github.io/shine/reference/configuration). Check the installed Shine version before following its managed phone-setup workflow, and keep an independent recovery recipient in your encryption configuration.

For Wi-Fi, open Lumekey, enable **Wi-Fi auto-listen**, and wait for **Ready for requests** before starting decryption in Shine. If you cancel, lose the connection, or time out, wait for readiness and retry in Shine. Always verify the decryption result in Shine even when Lumekey shows **Response sent**. See [Wi-Fi troubleshooting](../troubleshooting.md#wi-fi).

Shine 2.14.2 can hide retry instructions for file groups and Hybrid when progress messages are off, over either Wi-Fi or Developer USB. Check **Last request** on the phone. For a delivery timeout or disconnection, check the desktop result and connection before starting a fresh request. If no new request appeared, check the selected plugin and transport first. A closed connection alone does not identify a cancellation. Keep progress off for normal use.

After changing PATH on Windows, restart Shine. During a disposable decryption, check the running `age-plugin-phone.exe` image path while the phone is waiting for approval. Compare its SHA-256 with the EXE entry if using the Windows release package. Repeat with age directly. Shell lookup alone cannot confirm which copy Shine used.

Other `age`-compatible applications need the same two values (public recipient and identity-stub path) plus an interactive plugin path. For [tag mode](recipients.md), check which `age` or `rage` version the application invokes.

For GUI apps, check their inherited `PATH`, camera/network permissions, and transport environment variables separately from Terminal. USB and Wi-Fi progress hints are quiet by default; set `AGE_PLUGIN_PHONE_MESSAGES=1` to enable payload-free hints (QR stays visible because the phone must scan the request). See the [environment reference](../reference/commands.md).

## Verify the caller

Use a disposable file to confirm a fresh phone prompt, byte-identical decryption, and failure on cancellation. Test independent recovery separately with the phone unavailable. A working direct CLI test does not guarantee every GUI application's environment is configured properly.
