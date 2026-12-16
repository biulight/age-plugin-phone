# Foreground Bonjour diagnostics

The existing [broadcast path](adr/0021-wifi-discovery-and-pairing.md) remains
the default. Two development features cover existing pairings. Neither
starts discovery on its own or changes setup, pairing or `auto`.

| Desktop feature | Entry point |
| --- | --- |
| `bonjour-diagnostics` | Explicit macOS or Windows `wifi-doctor` with a public stub. No session. |
| `macos-bonjour-session` | Explicit macOS `identity-v1` override for an isolated file test. Requires the paired desktop state and fresh phone verification. |

Enable both features to use both entry points in one development build.
There is no Shine integration or saved Bonjour preference.

Keep Windows Bonjour diagnostic-only. Continue testing macOS and iOS
separately with existing pairings. The Windows and Android broadcast path
does not depend on Bonjour or wait for it.

## Isolated builds

Build in a private development directory. Keep the binary off the installed
plugin search path. Replace `PUBLIC_STUB` with the paired public identity file.

```console
cargo build --locked -p age-plugin-phone --features bonjour-diagnostics
target/debug/age-plugin-phone wifi-doctor --wifi-discovery bonjour --identity-stub PUBLIC_STUB
```

The doctor selects one mechanism. Omitting `--wifi-discovery` selects the
ordinary broadcast doctor, including in this build. Use a separate invocation
for an intentional comparison. Neither invocation creates a session. The
Bonjour doctor never opens a locator, private key, replay store, camera or TCP
connection. The public stub is parsed before any network operation.

For iOS, use a separate development copy with the `.g3` bundle identifier.
Set `NSBonjourServices` to the single item `_lumekey._udp` in the iOS plists,
describe the foreground announcement in the local network usage strings, and
define `LUMEKEY_BONJOUR_DIAGNOSTICS` on the Swift package's plugin target.
Verify the signed app's identifier, declaration and entitlements. Keep those
changes out of the ordinary package. Only launch with `--lumekey-bonjour` with
the tester's consent. A cold launch from the icon lacks that argument and
cannot advertise. Returning to the same process retains it. Wi-Fi auto-listen
and an existing local pairing are also required. This build disables Wi-Fi
pairing and replaces the broadcast responder. Do not use it for ordinary work.

The [responder](../plugins/tauri-plugin-phone-identity/ios/Sources/BonjourDiagnostics.swift)
registers on the selected Wi-Fi interface after listener readiness. Each owner
uses a fresh random instance and no application TXT. LAN observers can still
see the service type, port and system-provided host information. Only direct
IPv4 unicast to the bound address on that link can reach APWD validation.
Read only the netmask bytes covered by Darwin's `sa_len`. A compact
netmask omits trailing zero octets. Reject malformed lengths and families.
On registration failure, bring the app back from the background to retry.
An error or timeout alone cannot distinguish a prompt from denial.

## Isolated macOS identity test

Use a private build directory, an existing test pairing and synthetic
ciphertext. The test iPhone must already be advertising in the foreground.
Set `TEST_CONFIG` to the original isolated configuration directory,
`PUBLIC_STUB` to the corresponding public identity file, and `TEST_FILE`
to the encrypted test file. Run from the workspace root on macOS.

```sh
(
  set -eo pipefail
  umask 077
  CARGO_TARGET_DIR="$(mktemp -d)"
  export CARGO_TARGET_DIR
  cargo build --locked -p age-plugin-phone --features macos-bonjour-session
  unset AGE_PLUGIN_PHONE_ADB_SERIAL AGE_PLUGIN_PHONE_WIFI_ADDRESS
  PATH="$CARGO_TARGET_DIR/debug:$PATH" \
    AGE_PLUGIN_PHONE_CONFIG_DIR="$TEST_CONFIG" \
    AGE_PLUGIN_PHONE_TRANSPORT=wifi-bonjour \
    age -d -i "$PUBLIC_STUB" "$TEST_FILE" | shasum -a 256
)
```

Use Bash or zsh and check the exit status as well as
the expected digest. A hash alone can describe empty or partial output.
Keep the override scoped to one invocation. Even an empty address or ADB
serial conflicts with this choice. Default and diagnostic-only plugins
reject the new value for a matching request. An older plugin could ignore
a separate discovery variable and use broadcast, so do not combine a
plain `wifi` override with an invented discovery setting.

The [identity adapter](../crates/desktop/src/age_identity.rs) selects a
matching pairing before discovery. For each selected file, only a unique
live result can create a [single-use route](../crates/desktop/src/wifi/bonjour/native/session.rs).
The route stays in memory and is consumed by one connection. No match,
incomplete evidence, ambiguity and local errors stop the operation without
switching transports. A new attempt needs fresh discovery and verification.

Discovery ends after three seconds. The selected target retains the expiry
of its last complete reference. For each matching interface and address,
take the earliest expiry of its PTR, SRV and A records. Among complete
references to that target, use the latest of those times. A record for a
different target cannot extend the lifetime. Check this bound and the
signed request expiry before connecting and again before handing the stream
to the protocol writer. This limits stale use after a delayed callback or
slow connection. No subscriptions survive discovery, so an unexpired TTL
does not prove continued presence or detect a subsequent withdrawal.

## Offline verification

Run the [scripted tests](../crates/desktop/src/wifi/bonjour/tests.rs) without a
phone, network, credentials or persistent pairing. They drive a monotonic clock,
ordered record events and synthetic signed replies.

```console
cargo test --locked -p age-plugin-phone --lib wifi::bonjour
cargo test --locked --workspace --features bonjour-diagnostics
cargo clippy --workspace --all-targets --locked --features bonjour-diagnostics -- -D warnings
cargo test --locked -p age-plugin-phone --features macos-bonjour-session
cargo clippy --locked -p age-plugin-phone --all-targets --features macos-bonjour-session -- -D warnings
python3 -B scripts/test-ios-bonjour.py
python3 -B scripts/test-ios-stream-lifecycle.py
```

The Swift tests require macOS. The diagnostic harness substitutes the link,
receive syscall and signing callback. It tests destination, interface,
truncation, owner changes and delayed registration without network traffic.

The [collector](../crates/desktop/src/wifi/bonjour.rs) takes a public stub and
owns one backend for one attempt. It can report a unique observation, no
match, or ambiguity. Cancellation, local failure and incomplete evidence are
separate errors. None of these results starts a connection or changes a route.

## Conditions for a complete observation

- The three-second window includes interface enumeration, browsing, resolution,
  UDP and signature verification. Only a fully drained window can yield a
  unique observation or no match. Two distinct verified targets end the attempt
  as ambiguous even if the first one has already disappeared.
- Observe the specific service on each eligible link. Keep PTR, SRV and A
  watches alive, including after a successful reply. Scope each callback to its
  attempt, watch generation, interface and exact DNS owner. Normalize decoded
  DNS labels. A single address from a successful resolver call cannot establish
  the complete set. The adapter must flag lost events, truncated batches and
  incomplete address coverage, including at cancellation of the subscriptions.
- A target is the interface, local IPv4 address and peer IPv4 address on a
  stable link. Multiple services can keep one target live. Loss of the last
  reference invalidates its challenge. Reappearance needs fresh randomness.
  Withdrawals never reset cumulative limits or the 200 ms rate limit.
- The limits per attempt are 16 service instances, four pending resolutions,
  eight targets, 256 input events and 15 sends per target. Overflows fail
  closed. An unanswered live target must have had at least two sends and one
  full 200 ms response interval after the second. A verified target stops
  retransmitting immediately. A pending lookup or inadequately probed target
  prevents both a unique result and a no-match result.
- APWD v1 exposes pairing selectors to untrusted candidates. A signature
  binds the exact challenge but does not authenticate an IP address. A LAN
  relay can forward traffic. Limit the conclusion to the live evidence observed
  on this attempt. Never report an address, service name, selector or packet.

## Native diagnostic acceptance

The [native adapter](../crates/desktop/src/wifi/bonjour/native.rs) subscribes
to individual records using [macOS DNS-SD](../crates/platform-storage/src/discovery/darwin.rs)
or the [Windows DNS client](../crates/platform-storage/src/discovery/windows.rs).
It checks the route before each send and receives interface and destination
metadata on connected UDP sockets. Only a restricted ASCII subset of local
names is supported. The elapsed times are first observations for each stage,
potentially across different services. `probe` marks the first UDP send.
`srv` and `address` report the independent subscriptions. On Windows the
probe and signature may precede either one. A verified reply can still end in
`incomplete`. Do not extend the deadline, silently try broadcast, or infer a
firewall fault from missing records.

`browse_watch`, `srv_watch` and `address_watch` mark the first successful
subscription starts. A start does not establish that a query went on the
wire. When the adapter identifies a DNS failure, `stage=dns` includes one
fixed `issue` value. No native error text or DNS data is printed.

| Issue | Observation |
| --- | --- |
| `subscribe` | The adapter could not start a watch. |
| `callback` | A native callback reported an error or failed its input checks. |
| `record` | The adapter rejected a native record. |
| `overflow` | A record list, queue or ordering limit was exceeded. |
| `read` | The adapter could not access or process the stream. |
| `decode` | The desktop could not convert a record to a discovery event. |
| `pending` | A watch still had outstanding input at a polling boundary. |

A missing positive record can leave the observation incomplete without
any reported DNS error. Compare the watch times with the record times and
the final result. Never infer permission status from these categories.

### Windows callback handling

The Windows DNS client subscribes to PTR for the service type, ANY for
each exact local instance name, and A for each local target host. Only
the instance subscription uses [mDNS QTYPE ANY](https://www.rfc-editor.org/rfc/rfc6762.html#section-6.5).
It requests all types for one name on one interface. The adapter discards
non-SRV records from that subscription before decoding their data, checks
the exact SRV owner, and preserves TTL and deletion events. TXT and other
additional records cannot satisfy independent confirmation. The
[Windows request](https://learn.microsoft.com/en-us/windows/win32/api/windns/ns-windns-mdns_query_request)
uses standard query options. There is no second query on timeout.

Windows can deliver SRVs for other services in a PTR callback. Their
[instance labels](https://www.rfc-editor.org/rfc/rfc6763.html#section-4.1.1)
can include spaces, punctuation or non-ASCII text. The adapter reads the
bounded owner name using the [record character set](https://learn.microsoft.com/en-us/windows/win32/api/windnsdef/ns-windnsdef-dns_record_flags).
It skips an SRV only when its local TCP or UDP service suffix clearly
identifies a different service, before checking the instance or reading
the target. Skipped records still count toward the 64-record callback
limit. Unknown encodings, invalid text and non-ASCII ANSI names fail closed.
The normal strict checks still apply to the watched service, including
standalone SRV withdrawals without a PTR in the same callback.

Mixed callbacks can also include PTRs from other domains. Validate and
normalize each PTR owner as bounded ASCII before comparing it with the
exact local subscription. Ignore a different owner without reading its
target. For a match, the target must still be a valid local instance of
the requested service. The domain rule for SRV targets and A records is
unchanged.

The [batch collector](../crates/desktop/src/wifi/bonjour/batch.rs) matches
additional records by exact owner inside a single interface's PTR callback.
Order within that callback does not matter. A complete chain allows a
provisional probe under the same route, nonce, signature and per-target
limits. The Windows diagnostic starts the instance subscription immediately.
For a new binding with a usable address in the same callback, measure
the remaining time at the first complete hint. The independent A watch
uses that hint as its only time origin.

| Remaining time at first hint | Start of the independent A watch |
| --- | --- |
| At least 2400 ms | 1200 ms after the hint |
| More than 1200 ms but less than 2400 ms | 1200 ms after the hint, brought forward to 1050 ms only once the live SRV watch confirms the same host |
| At most 1200 ms | Immediately |

If SRV confirms between 1050 and 1200 ms in the middle case, start the
address watch then. A provisional SRV, a signature or a callback from a
retired watch cannot shorten the delay. With no usable address hint, start
the A watch as soon as the host is known. Keep PTR and instance watches
active throughout. A withdrawal retires the affected evidence. A refresh
never restarts the timer. All work shares the original three-second window.

The independent watches stay active. For a live binding the SRV target and
each live hinted address must be confirmed independently. The collector also
checks extra addresses found by the A watch. It never replaces a larger set
with a partial reply. Repeated hints cannot extend confirmed lifetimes.
Callbacks across subscriptions are consumed in enqueue order. A withdrawal
can invalidate a route without an accompanying positive PTR. Within a batch
the last reference is retired before adding replacement instances. Contradictory
lifetimes for the same record, unresolved conflicts and overflow fail closed.

| Component | Evidence required before accepting live results |
| --- | --- |
| Windows | Track full address sets, TTL and removals per interface. Test partial records, cancellation callbacks and queue overflow. Check the actual route and next hop before sending. Check ingress interface, local destination and peer port independently of the outbound selection. |
| macOS | Preserve interface scope for both directions. Test overlapping subnets, VPN routes, link changes and missing ingress metadata. Do not reuse the broadcast helper that clears its binding after sending. |
| iOS | Obtain explicit consent before advertising, including for existing listeners. Use a new random instance per foreground owner and no business TXT. Prove that broadcast traffic never reaches the signing path. Check permission prompts, denial and recovery without inferring a specific permission state from a timeout. Test reordered callbacks, backgrounding, QR cancellation and QR completion. |

An active interface change invalidates the attempt. If the platform cannot
provide the required coverage or binding, stop without sending on an unscoped
socket. A local registration callback cannot establish desktop reachability.

### Baseline before early probing

On one LAN with an already registered foreground iPhone, 30 consecutive
three-second windows on each desktop produced the following observations.
These are repeated observations of one registration, not independent networks
or cold starts. The median measures first signature verification on successful
attempts. The doctor still waited for the full window.

| Desktop | Unique | Incomplete | Median verified |
| --- | ---: | ---: | ---: |
| Mac | 30 | 0 | 73.5 ms |
| Windows NUC | 10 | 20 | 2365 ms |

The original Windows adapter consumed only the requested record type from
each subscription. In 19 incomplete attempts only PTR was observed by the
collector. In one, SRV also arrived. A separate read-only probe found a
matching PTR, SRV and A in the same Windows callback in 10 of 10 windows.
Only three independent follow-up lookups finished within the deadline. All
three agreed with the corresponding address set. The remaining seven cannot
establish agreement.

A separate timing-only Windows build challenged the matching same-callback
addresses immediately and continued the independent subscriptions. It verified
10 of 10 signatures in 41–156 ms (median 72.5 ms). It deliberately disallowed
unique results, so all ten windows returned `incomplete`. This supported
earlier probing only.

### Early probing with independent confirmation

With the same foreground phone and 30 new windows per desktop, the
diagnostic build observed the following results. Medians in this table
include every verified response, including those in incomplete windows.

| Desktop | Valid signature | Unique | Incomplete | Median verified |
| --- | ---: | ---: | ---: | ---: |
| Mac | 30 | 30 | 0 | 92.5 ms |
| Windows NUC | 30 | 10 | 20 | 86 ms |

All 30 attempts on Windows received an address from the independent A watch.
Only 10 received independent SRV confirmation before the cutoff. The other
20 remained incomplete despite a valid signature. The earlier challenge
improved time to verification and did not increase the number of complete
observations in this sample. Keep independent confirmation mandatory.
These measurements cover one network and a live registration. They do not
establish cold-start reliability or explain the historical broadcast misses.

### Windows instance query comparison

To isolate the independent watch, alternate SRV (33) and ANY (255) at the
same discovered instance, retaining the three-second window. Count callbacks
before filtering and record only aggregate counts and timing. Do not send
APWD in this comparison.

On the NUC, two interleaved runs (6 and 10 attempts per query type) found
PTR in all 32 windows. The SRV-only subscription delivered matching records
in 8 of 16. The other eight received zero callbacks before cancellation.
ANY delivered matching SRV records in 16 of 16. This localizes the observed
misses to the path before record filtering. It cannot distinguish Windows
caching or scheduling, network loss, or responder behavior.

Starting both independent watches together still yielded only 18 complete
windows in 30 paired NUC attempts with ANY. Eleven lacked SRV and one
lacked A. All 30 signatures verified. In a separate DNS-only comparison
of start times, simultaneous queries returned both records in 4/11 windows,
starting A immediately after SRV in 7/11, and starting A 1.2 seconds
after the instance query in 6/6. The interval is experimental.
[RFC 6762 §6](https://www.rfc-editor.org/rfc/rfc6762.html#section-6)
limits repeated multicast responses for the same record on a link.
The observed timings do not identify which component suppressed an answer.

With the 1.2-second stagger, 29 of 30 paired NUC windows confirmed one
candidate. The independent A watch and signature check succeeded in all 30.
The one incomplete window verified at 51 ms and saw A at 2250 ms but had
no independent SRV observation. Median signature verification was 56 ms,
median SRV confirmation 152 ms (29 observations), and median A confirmation
1292.5 ms. The concurrent Mac control confirmed one candidate in 30 of 30.
Both doctors still collected evidence until the three-second deadline.

In one foreground-to-background test, a separate passive NUC observer saw
the PTR withdrawal but no independent SRV withdrawal within the following
five seconds. A PTR withdrawal alone retires the instance and its child
watches. New background windows on both desktops saw no service. Both
verified a single candidate after the same iPhone process resumed. In ten
additional NUC-only windows, nine completed and one lacked independent SRV
despite a valid signature and A record.

This is a development setting for the observed network. The A watch cannot
report changes before it starts. During the delay the collector only sees
changes supplied by the other live subscriptions. A complete set of reported
records cannot establish uninterrupted network presence. Repeat with new
registrations and changing addresses before considering session integration.

### Cold starts and reconnection

With the same phone and network, restart only the test app and leave the
system caches intact. Count the first three-second window separately from
a second, explicitly invoked window in the same process. Check for a new
random instance after the first window. In a separate group, wait two
seconds after launch before starting either doctor. That wait is an
experimental control and is not part of discovery.

| Unique observations | Immediate | Same-process repeat | Separate launches with a two-second wait |
| --- | ---: | ---: | ---: |
| Mac | 30/30 | 30/30 | 30/30 |
| Windows NUC | 0/30 | 30/30 | 26/30 |

All 30 immediate NUC attempts verified the signature and observed SRV but
lacked independent A confirmation. In a separate NUC experiment, moving the
A watch earlier to leave more time for a reply produced no complete results
in 12 attempts. The interleaved 1.2-second control completed once in four.
In a DNS-only observer, two matching A records arrived at 3370 and 3476 ms
with the original stagger. Four earlier starts saw no matching A within six
seconds. This observer never sent a challenge or selected a candidate.
These small samples did not support starting both queries together. They
do not establish the cause of missing records.

During one Wi-Fi disconnect both desktops rejected cached hints in two
windows. After reconnection the NUC returned `incomplete` in about 2 ms
four times before a successful window. Those attempts recorded neither a
positive PTR nor a probe. They predate the DNS issue categories.

In a subsequent reconnect, the NUC verified the phone twice but stopped
at 1293 and 1868 ms. Both PTR callbacks contained an unrelated TCP service
whose SRV owner failed the local name check. In an isolated process, placing
an unrelated SRV first in the first callback reproduced the 2 ms exit
before any probe. This explains a possible failure path for the earlier
four exits. It does not identify their exact inputs or explain missing
independent address records.

Filtering unrelated SRVs alone exposed a second early exit during a
reconnect. The PTR browser rejected a non-local PTR owner before comparing
it to the subscription. The Windows regression tests cover mixed record
lists, standalone removals, unrelated owners, invalid encodings, invalid
targets of matching records and the list limit. For a live retest, compare
the times of first verification, independent confirmations and termination.
Count skipped SRVs and non-local PTRs separately without logging names.

With both owner checks in place, a temporary counting build on the NUC
completed all 12 observation windows after the user reported reconnecting.
None stopped early or reported a DNS record error. The first window saw
only the previous instance and neither desktop verified a reply. The NUC
verified 11 replies and confirmed a unique candidate in eight windows.
The other three verified windows lacked independent SRV, A or both.
One successful window skipped eight unrelated SRVs and 12 non-local PTRs.
These are record deliveries, which can include duplicates. The result
demonstrates filtering on one network and leaves confirmation reliability
open.

### Windows address watch timing

In 18 immediate cold starts the NUC observed a valid signature and an
independent SRV in every window but received zero callbacks on the host
address subscriptions. In 15 of those windows an experimental second
subscription for the same host also ran. Neither subscription received a
callback. Keep one host watch and the original three-second deadline.

To test a tighter window, launch the phone app, wait about 350 ms after
the launch command returns, then start one NUC doctor. Alternate the old
and new builds, restarting the app each time. This pause is only a test
condition. Both builds used the same existing public stub and had no
extra callback counters. Each window ended with one new visible instance.

| Schedule | Verified | Independent SRV | Observed A | Unique |
| --- | ---: | ---: | ---: | ---: |
| Original 1200 ms delay | 8/8 | 8/8 | 0/8 | 0/8 |
| Shorter delay after SRV when time is tight | 8/8 | 8/8 | 7/8 | 6/8 |

One A observation at 3000 ms arrived too late to count. One successful
window in the new build used the original delay because its hint arrived
early. In a separate immediate-start control both builds verified four
signatures in four attempts, with no independent A in either group.
With the app already in the foreground, the old build completed 6/6
and the new build 5/6. All 12 used the original delay and saw A. One
lacked SRV. The benefit observed near the deadline on this network
does not establish reliable discovery immediately after launch or
explain why Windows sometimes delivered no callback.

### Windows backend decision

On the same NUC, an isolated comparison replaced only the PTR browser with
[DnsServiceBrowse](https://learn.microsoft.com/en-us/windows/win32/api/windns/nf-windns-dnsservicebrowse).
Both builds kept interface scoping and independent SRV and A subscriptions.
Each completed zero of four immediate cold starts, zero of four starts after
a 2.5-second wait and four of four windows with the phone already active.
All 16 cold windows verified a signature. Fifteen lacked A and one lacked
SRV. Keep the existing system queries. Revisit compatibility on another
Windows installation or system version before considering a new backend.

### macOS and iOS acceptance

For a Mac-only cold start, restart the development app with its launch
argument and immediately start one doctor. Check the process change and
look for a new instance after the window. Keep both system caches intact.
Count failed launch commands separately. On one Mac and iPhone, ten such
windows verified ten signatures and returned nine unique observations and
one `incomplete`. A separate counting build completed 12 of 12. In ten
of those windows the collector saw more than one instance. These counts
do not explain the earlier incomplete window. Never discard an unresolved
instance just because another one has already answered.

After adding the desktop expiry checks and the iOS compact netmask fix,
five immediate Mac windows each verified one target using the existing
pairing. First verification took 1,146–1,650 ms. A separate browse after
each window found a new instance every time and an older instance once.
These later observations cannot establish which records the doctor saw.

Test the same process across backgrounding, foreground return and a
disconnect followed by reconnection to the same Wi-Fi network. Confirm
withdrawal independently of a new browse. A stale record without a valid
reply cannot select a route. Repeat with overlapping subnets and VPNs
before enabling session integration.

### Local network access on an existing installation

Start with a verified foreground observation and keep a separate service
browser open. Leave Wi-Fi connected. Turn off Local Network for the test
app in iOS Settings, then return to the foreground with the diagnostic
launch argument. Check the process and observe beyond the eight-second
registration timeout. Repeat after restoring the setting. The withdrawal
when leaving the app for Settings alone cannot establish permission denial.

On one iPhone the original process stayed alive. With access off the app
reported the listener as unavailable. Four consecutive Mac windows saw no
service and sent no unicast probe. With access restored the browser saw a
new instance and three consecutive windows verified one candidate each.
This covers revocation and recovery after an earlier grant. Test first-run
prompt handling separately. Do not infer a specific permission state from
a missing service or tell the user to replace a pairing.

### Phone disconnect while the Mac stays online

Keep the service browser open across a real iPhone Wi-Fi disconnect.
During two disconnected windows the Mac still saw PTR, SRV and A records
and sent probes. Neither window received a valid signature or selected a
target. On return to the original network, the browser saw a new instance
without a removal for the previous one. The iPhone process was unchanged.
All three windows started after the new announcement verified one candidate.

A separate counting build still saw two live instances, two resolved SRV
bindings, no pending lookups and one verified target. Count targets by
interface, local address and peer address. Each instance still needs its
own complete record evidence. The [reconnect regression](../crates/desktop/src/wifi/bonjour/tests.rs)
leaves both instances live and withholds the second address result in the
negative case. The outcome must be `incomplete` even after a valid reply.

## Isolated file recovery and remaining decisions

An earlier Mac prototype routed one standard age `identity-v1`
operation through the collector. It required explicit Wi-Fi, one public stub, one synthetic file
and no endpoint override. It passed the unique target in memory, bound TCP
to the verified interface and source address, and rechecked the direct
route before connecting and before sending. The phone required fresh
verification. The age client succeeded and its output matched the existing
SHA-256 digest in memory. A new doctor then verified one candidate without
restarting the app. The standalone unwrap command discards its file key
and cannot verify a file digest.

### Interface changes between discovery and transmission

Keep the eligible interface set from the successful observation in memory
for this operation only. Compare the full set of interface indices, local
IPv4 addresses and masks before connecting and again after connecting,
before sending request bytes. Also check the direct route to the target,
the socket binding and both endpoints. Stop on a mismatch. Never retry on
another interface or reuse this observation for another operation.

An isolated Mac test injected interface snapshots around one loopback
connection. Checking only that the selected link was still present missed
an added interface on the same subnet. With that check the test reached
the connect callback or delivered a synthetic byte, depending on when the
interface appeared. With full-set comparison, the same cases made no
connection or closed with zero bytes received. The unchanged control
delivered one byte. Removal, a different interface index, a changed local
address or mask and an indirect route also blocked connection in simulation.
These tests do not exercise live VPN policy or a physical
interface change. Snapshot checks cannot detect a change and reversal
between observations.

### Cancellation and fresh verification

Use the same isolated file and pairing for two separate age invocations.
Cancel the first native verification on the phone. Record the phone outcome
separately from the desktop exit status and output length. Check listener
recovery with a discovery-only doctor. Start the second operation manually
and compare the full request fingerprints in memory without logging them.
Require a new native verification and compare the output digest in memory.

The repository build with only `macos-bonjour-session` passed this test
using `AGE_PLUGIN_PHONE_TRANSPORT=wifi-bonjour` on one Mac and iPhone.
The phone reported cancellation. The first age process exited with status
1 and zero output bytes. The desktop reported no complete Wi-Fi response,
which alone cannot distinguish cancellation from a lost response. Each
invocation produced one request fingerprint. The fingerprints differed.
After fresh verification the second process exited with status 0 and its
nonempty output matched the expected SHA-256 digest. A separate build
with both features verified one candidate before the test, after cancellation
and after success. This check did not replay the cancelled request.

Repeating both operations after the desktop expiry and iOS netmask fixes
gave the same cancellation, fingerprint and digest results. The iPhone
app stayed in the same process. A fresh doctor verified one target after
each operation. The live test did not force DNS expiry during connection
or measure the system netmask length.

### Remaining decisions

These results cover an existing pairing on one network. They leave
first-run permission handling, desktop route changes, multiple phones and
Shine integration open. A release build must keep discovery errors terminal
and preserve replay consumption on cancellation or response loss.

The ordinary iOS pairing paths verify both signatures, the offer digest and
all four key roles before confirmation. The [Swift checks](test-vectors/README.md#d5-scope-and-reproduction)
use public fixtures. On one iPhone, an in-place update of the isolated app
restored ordinary broadcast discovery. After cancelling and restarting each
pairing flow, the operator compared and confirmed the full fingerprints
for separate QR and Wi-Fi pairings on a Mac. Both new pairings and the prior
Mac pairing passed signed discovery. This check covered pairing and discovery
only. The Bonjour test still requires an existing pairing.

Windows explicit pairing now requires unused state. Desktop cleanup checks
other locators in the same private directory for a shared desktop ID or state
file before starting or resuming removal. Keep managed setup separate from
explicit pairing.

Leave persistent preferences and setup formats unchanged. The [identity adapter](../crates/desktop/src/age_identity.rs)
reads the locator and prepares a route before acquiring the replay lock.
A future preference writer would need coordination with readers before route
selection. Test downgrade with multiple pairings in one directory. An unknown
setup journal can block opening an unrelated pairing, and an unreadable
locator can block cleanup of another pairing. The [protocol](protocol.md)
and [threat model](threat-model.md) continue to apply.
