# age-plugin-phone-platform-storage

Private Windows, macOS and other Unix filesystem operations. `windows::network`
and `macos::network` separately provide IPv4 interface enumeration.
`windows::preview` and `macos::preview` provide native windows and bitmap
surfaces for the optional desktop viewfinder. The desktop package enables
the `macos-preview` feature on macOS. Building that feature requires
`xcrun swiftc` and the macOS SDK. Camera and protocol handling stay in
the desktop package.

`macos::Directory` provides bounded descriptor-relative operations with no-follow
path traversal, owner/mode/ACL/type/link checks, exclusive locks, and file/directory
`F_FULLFSYNC`. Existing insecure permissions are rejected, not repaired. Preparing
a root sets Time Machine exclusion through its descriptor. Business callers retain
ownership of names, record encoding, replay policy and pending-write markers.

Use an absolute path without symlink components and an owner-only private root.
Only the final root can be created; ancestors must already exist and pass checks.
The default desktop root is `~/Library/Application Support/age-plugin-phone`.
Backup exclusion and hardware-key binding do not prevent same-Mac state rollback.
Windows likewise has no independent replay freshness anchor. Stronger snapshot
protection is deferred for cross-platform validation. Sudden-power-loss and
expanded-platform evidence remain separate; successful local tests do not establish them.

Always include a verified independent recovery recipient when encrypting;
this project is provided as-is without a third-party security audit.
Desktop hardware key support requires
Windows with TPM 2.0 or macOS with Secure Enclave (Apple Silicon or Intel with T2).
Other desktop targets remain software prototypes.

See https://github.com/biulight/age-plugin-phone for architecture and installation.
