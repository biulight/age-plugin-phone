# ADR 0018: owner-only foreground Wi-Fi unwrap proof of concept

The original experiment let an already paired desktop reach the foreground phone
over a local IPv4 address. Pairing and key custody stayed independent of the route.
The listener closed when its foreground owner disappeared, and each unwrap required
fresh phone verification.

[ADR 0021](0021-wifi-discovery-and-pairing.md) superseded the explicit-address-only
design with discovery and one-shot Wi-Fi pairing. [ADR 0019](0019-unified-transport-policy.md)
defines how the desktop selects a route before starting a protocol session.
