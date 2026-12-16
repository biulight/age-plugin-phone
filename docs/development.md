# Development

Read [AGENTS.md](../AGENTS.md) before changing security behavior. The
[architecture](architecture.md) maps the code, the [protocol](protocol.md) describes
compatibility, and the [threat model](threat-model.md) defines the security guarantees.

## Working in the repository

- `crates/desktop` implements the CLI, age entry point and one-shot transports.
- `crates/core` holds the protocol, recipients and [public vectors](test-vectors/README.md).
- `crates/platform-keys` and `crates/platform-storage` implement native key and storage boundaries.
  See [ADR 0024](adr/0024-four-desktop-crates.md) for the dependency directions.
- `apps/mobile` contains the Tauri app. Native key operations live in `plugins/tauri-plugin-phone-identity`.
- The [manual](manual/index.md) covers installation and recovery. The [support page](manual/support.md)
  lists the usual test devices. The [roadmap](roadmap.md) identifies work still under consideration.

## Local verification

Use `cargo run -p age-plugin-phone -- status` for a read-only desktop check.
Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`
and `cargo test --workspace --locked` for Rust changes. For device testing, use the
[Windows/Android harness](../scripts/p1/README.md) with disposable files and an independent
recovery identity. Follow the [signing](release-signing.md) and [registry](crates-io-release.md)
guides when preparing a release.

### Desktop QR preview

In a development build on macOS, run the calling command with
`AGE_PLUGIN_PHONE_QR_PREVIEW=1` in its environment. For example, use
`AGE_PLUGIN_PHONE_QR_PREVIEW=1 AGE_PLUGIN_PHONE_TRANSPORT=qr age -d -i identity.txt -o output input.age`
with disposable test data and a new output path. The native window needs
a logged-in graphical session. The terminal or calling app needs camera
access for scanning. The first language preference selects Simplified
Chinese for Chinese locales and English otherwise.

On an interactive Windows desktop, set
`$env:AGE_PLUGIN_PHONE_QR_PREVIEW = "1"` in PowerShell before starting
the QR operation. Remove the override with
`Remove-Item Env:AGE_PLUGIN_PHONE_QR_PREVIEW` when finished. The preview
is off by default. It accepts `1`, `true`, `yes` or `on` and does not select
a transport. For a paired identity using another transport, set
`$env:AGE_PLUGIN_PHONE_TRANSPORT = "qr"` for the test and restore the
previous setting afterwards.

The terminal still shows the request and fingerprint. Drag the image to
move the borderless window. Keep the phone code and its white border
inside the turquoise corners. The decoder gets the entire camera image.
The dots and counter show how many distinct frames have been accepted.
A check mark, when visible, indicates that the response was collected. Check
the caller's result to confirm decryption.

Move the pointer over the window to reveal the controls. They fade after
two seconds outside the window unless a button has keyboard focus.
The eye button hides or restores the image. Scanning and progress continue
in the compact view. On expansion the window moves only as far as needed
to fit the current monitor's work area. The **×** button or Escape with
the window focused cancels scanning. The pairing and unwrap CLI commands
report `QR response scan was cancelled` for this action. If the preview
fails to open, scanning continues without it. Test with synthetic data
and avoid showing the view to bystanders.

Run the following regression on an interactive Windows desktop. It opens
a temporary window with synthetic pixels, expands it at the bottom of
the work area and checks Escape and close handling. It does not open the
camera or require a paired phone.

```console
cargo test --locked -p age-plugin-phone-platform-storage --lib -- --ignored --exact windows::preview::expand_at_bottom_of_work_area
```

On a logged-in Mac, run the equivalent synthetic test from the repository
root. It also checks that a second scan in the same process can open
another panel after the first one closes.

```console
tmp=$(mktemp -d)
xcrun swiftc -warnings-as-errors crates/platform-storage/native/Preview.swift scripts/test-macos-preview.swift -o "$tmp/test-preview"
"$tmp/test-preview"
rm "$tmp/test-preview"
rmdir "$tmp"
```

### Desktop QR response comparison

Run the camera-free comparison from the repository root.

```console
cargo test --release --locked -p age-plugin-phone --lib compare_phone_response_sizes -- --ignored --nocapture
```

The test renders six deterministic signed responses per size on a 640 × 360
grayscale background. The side length in pixels includes the quiet zone.
Each response uses the Android (120-byte chunks) or iOS (600-byte chunks)
setting. Both scanners see the same pixels once per frame. Compare the
original `rqrr` pass with the scanner that also tries `rxing` when
the reassembler accepts no frame. If that attempt also misses, the scanner
expands contrast near white with gamma 4 and tries `rxing` once more.
A malformed prefix match cannot suppress the fallback. Cancellation,
timeout and terminal assembly errors stop processing.

The counters report exact frames, digest-checked responses and successful
file-key recovery. They do not measure camera focus, native rendering,
biometric verification or end-to-end file decryption. See the
[device validation notes](qr-response-validation.md) for those checks.

Run the full scanner suite, including the mixed-code and low-contrast
cases, with `cargo test --release --locked -p age-plugin-phone --lib qr_scanner -- --include-ignored`.

## Mobile development

The mobile app is called **Lumekey**. The CLI remains `age-plugin-phone`. Preserve the
Android application ID and iOS bundle identifier when changing the launcher or display name.
For an isolated Android test installation, run `bun run android:build:wifi-poc` in
`apps/mobile`. This builds **Lumekey Debug** with the `.wifipoc` suffix. A normal debug
build shares the release application ID. Use the [signed acceptance build](release-signing.md#signed-android-acceptance-build)
to test an upgrade of an existing release installation.

Use the isolated package for Wi-Fi and QR tests. For Developer USB **decryption**, the
[desktop plugin](../crates/desktop/src/adb.rs) explicitly starts the release application ID,
even if Lumekey Debug is in the foreground. Test the signed candidate with its matching
pairing and check which app received the prompt. USB pairing alone does not verify that
the intended build handled a decryption.

The launcher and the in-app Aurora Key share the paths in
[`AuroraKey.tsx`](../apps/mobile/src/AuroraKey.tsx). Run `bun run icons` from
`apps/mobile` after changing the artwork, then run `bun test tests` to check the
mobile project resources against the bootstrap icons.

For each mobile release, increase `bundle.android.versionCode` in
`src-tauri/tauri.conf.json`. The default calculation ignores the prerelease suffix,
so two betas of the same version would otherwise receive the same code. Increase
the iOS build number in `src-tauri/tauri.ios.conf.json` and keep it in sync with
the Xcode project template and Info.plist.

The Android build runs on Temurin JDK 17. Install the project JDK with [mise](https://mise.jdx.dev/)
from the repository root:

```console
mise install
mise exec -- java -version
```

With `mise activate` configured for your shell, entering the repository sets `JAVA_HOME`
automatically. For scripts and non-interactive shells, run commands through `mise exec --`.

```console
cd apps/mobile
bun install
bun run tauri android init
bun run tauri ios init
```

The experimental iOS target requires Xcode and iOS 17 or later. After `tauri ios init`, an unsigned
simulator compile can be checked with:

```console
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
bun run tauri ios build --debug --target aarch64-sim --no-sign --ci
```

For a paired, unlocked physical iPhone, use `bun run tauri ios dev` and select the device in the
Tauri prompt or generated Xcode project. Local development signing may be selected in Xcode, but
Team IDs, certificates, provisioning profiles, archives, and TestFlight/App Store configuration
must not be committed. The simulator cannot validate Secure Enclave custody or fresh Face ID/Touch
ID authorization.

Keep `UIApplicationSupportsMultipleScenes` enabled in the scene manifest in
`Info.ios.plist`, the generated iOS Info.plist and `gen/apple/project.yml`. The pinned
Tao version uses that flag to select its scene delegate. After regenerating the project,
run `bun test tests` in `apps/mobile` and check that the first screen renders on launch.

### Foreground Wi-Fi on iOS

For the separate development build, see [Bonjour discovery and the isolated
macOS identity test](bonjour-diagnostics.md). The test app requires an
existing pairing and explicit foreground advertisement. Its discovery-only
doctor and standard age session have separate desktop features.

Default [discovery](adr/0021-wifi-discovery-and-pairing.md) uses incoming UDP broadcasts for
both pairing and ordinary requests. Apple lists two separate requirements in
[TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy).
The user must allow local network access, and the app needs the
[multicast entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.networking.multicast).
Check that the provisioning profile permits `com.apple.developer.networking.multicast`
and that the signed app carries it. Apple approval is required. A ready listener or
a successful discovery probe alone cannot verify the signing configuration.

To check foreground Wi-Fi on an upgraded test installation, use the original desktop
pairing. Run `age-plugin-phone wifi-doctor --identity-stub <path>` before and after
decrypting disposable data. Signed discovery checks reachability only. Verify each
request on the phone and compare the decrypted data on the desktop. Check that the
phone reports the delivery outcome separately from its readiness for another request.

While the QR scanner is open, automatic listening pauses. Check signed discovery
again after cancelling the scanner and separately after finishing a QR response.
Wait for the home screen to report readiness before counting a missed probe.
Repeat after an idle interval. If possible, check from a second paired desktop.
Record timing and result categories only. A TCP probe would consume the listener.

Exercise cancellation, disconnect and timeout in separate attempts. On a Face ID
device, turn the camera away before starting each negative case. Keep the app in
the foreground with a pending prompt.

| Action | Expected phone behavior |
| --- | --- |
| Cancel the system prompt | The last request shows cancellation. |
| Stop only the test plugin process on the desktop | The prompt closes and the last request shows a lost connection. |
| Leave the prompt untouched until the app's verification deadline | The prompt closes and the last request shows a timeout. |

In each case, check for a failed desktop command with empty standard output. A test
harness timeout leaves the case unverified. As soon as listening resumes, retry the
same ciphertext without restarting the app or pairing again. Check for a fresh prompt,
complete verification and compare the result. A late callback from the previous
attempt must leave the new request intact.

### Native confirmation dismissal

Use a disposable test identity and pairing. Open the native confirmation for
revocation or identity deletion. Leave the destructive action unconfirmed.
On Android, dismiss the dialog with Back or a tap outside it. On both platforms,
also try switching apps and returning while the dialog is open. Each dismissal
must settle the pending action, preserve the identity and pairing, and allow
Wi-Fi listening to resume. Reopen the confirmation and cancel it to check that
the UI can accept another action.

During pairing, check a test label containing line breaks and text direction
controls. The label must remain a single display hint, separate from the
complete fingerprint. Compare all 64 fingerprint characters on both devices.

## Why Tauri

Tauri 2 provides one mobile application shell while keeping protocol logic in Rust and allowing the
hardware-key boundary to be implemented as a small native Swift/Kotlin plugin. The WebView is UI
only: long-term keys, unwrapped file keys, raw signed requests, and hardware-key commands must not
cross into JavaScript. The generic Tauri biometric plugin is not a substitute for binding user
authentication to the actual Secure Enclave or Android Keystore private-key operation.
