# Windows Wi-Fi setup and diagnosis

[English troubleshooting guide](https://biulight.github.io/age-plugin-phone/troubleshooting#wi-fi)
· [简体中文手册](https://biulight.github.io/age-plugin-phone/zh-Hans/troubleshooting#wi-fi)

## Prepare the phone and network

Keep Lumekey in the foreground on the same reachable IPv4 subnet. For a new pairing,
tap **Add computer → Wi-Fi pairing → Start waiting** before starting desktop `setup`.
With an existing pairing, turn on **Wi-Fi auto-listen** and wait for **Ready for requests**.

After cancellation, timeout or disconnection, check **Last request**, wait for readiness
and start a new decryption on the computer. Each attempt requires fresh verification.
Check the desktop result even when the phone shows **Response sent**.

## Check and configure discovery replies

In PowerShell, run `Get-NetConnectionProfile` and identify the physical interface.
From the extracted folder, inspect the rule for this executable before changing it.

```powershell
.\windows-wifi-firewall.ps1 -Action Inspect -Program (Resolve-Path .\age-plugin-phone.exe).Path -InterfaceAlias '<physical interface>'
```

The helper targets Private networks. Keep the firewall enabled.

## Isolate the failing stage

Run `age-plugin-phone wifi-doctor` for new pairing or
`age-plugin-phone wifi-doctor --identity-stub '<path>'` for an existing pairing.
Discovery uses UDP 47141. If discovery succeeds but connection fails, check
the foreground listener and outbound TCP 47140. A port probe can consume
the one-shot connection.

## Bounded reproduction record

When reporting a problem, include the versions, failing step and error category.
Omit keys, raw messages, QR contents, plaintext, device serials and private paths.
