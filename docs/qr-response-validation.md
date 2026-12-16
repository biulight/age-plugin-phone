# QR response validation

The desktop tries both decoders on original pixels before applying gamma 4.
Android and iOS use the available short side for the response and keep four
white modules around it. The stationary checks use the standard chunk
sizes. Earlier experiments with other settings are recorded separately.

## macOS viewfinder on the MacBook

### Closing the viewfinder before confirmation

After a pairing scan, the CLI can block on fingerprint input without
processing another AppKit event. In a synthetic completion test on one Mac,
AppKit reported the window hidden while the window server still reported
it on screen more than 800 ms later. Flushing the pending display transaction
at close removed the window by the first check in both expanded and compact
modes. The [regression](../scripts/test-macos-preview.swift) checks the
test window's ID without capturing the screen or opening a camera.

### End-to-end iPhone check

On one Apple Silicon MacBook, `age` 1.4.0 used a local Release build of
`age-plugin-phone` at `96c0206` with the [native preview](development.md#desktop-qr-preview)
enabled. The Mac and an iPhone 15 Pro running the isolated Lumekey
development app paired over QR. The operator compared all 64 hexadecimal
digits of the pairing fingerprint and confirmed on both devices. A temporary window
displayed the terminal QR and fingerprint. The plugin used the built-in
FaceTime camera to read the phone's default static response.

The Mac encrypted disposable data to the paired `phone` recipient and an
independent recovery recipient. Recovery succeeded separately. Each phone
test supplied only the public identity stub to a fresh `age` process.

| Operation | Result |
| --- | --- |
| Scan with the preview visible | The decrypted data had the same SHA-256 digest as the original. |
| Close the Mac viewfinder after scanning the request on the phone | `age` reported cancellation, exited with status 1 and wrote zero bytes to standard output. |
| Retry with a new request | Fresh Face ID and matching decrypted content. |
| Hide the preview before scanning | The camera continued scanning. Fresh Face ID and matching decrypted content. |

For each of the three successful decryptions the Mac verified the phone
signature, checked the response against its request and consumed the
response in the replay store. The phone showed **Response code displayed**
and returned to waiting. The cancellation check covered the desktop
viewfinder only.

After the QR checks, two Mac discovery attempts and one Windows attempt
returned no matching response while the operator reported the app ready
in the foreground. Both computers subsequently found the phone, followed
by five successful Mac probes. A new Wi-Fi decryption with the same Mac
pairing matched the original digest, and signed discovery succeeded again.
The cause of the missed responses remains unknown.

### iPhone discovery after QR

The same two pairings passed a follow-up check. With the scanner open,
neither desktop found the iPhone. This pause is intentional. After the
operator cancelled the scanner, both desktops received signed responses.
The Mac also found the phone after a 30-second gap between probes.

In a separate test, a fresh QR decryption matched the expected digest.
A temporary Mac probe used the desktop broadcast routes, three-second
window and signature checks. It measured the first valid reply 2.23 seconds
after the desktop QR flow ended. This interval includes time spent
dismissing the response on the phone. It does not measure listener startup.
First replies in the next six broadcast windows took 92–174 ms.
Five interleaved one-second unicast checks used the source address of a
previous signed reply as a route hint. Each required a fresh nonce and
a valid signature. All five passed, as did both desktops' standard
`wifi-doctor` checks. In a final test with the app waiting in the foreground,
the Mac paused probing for 87 seconds. The next three broadcast windows
all succeeded, with the first reply arriving 78 ms after probing resumed.
The probes did not initiate another unwrap.

The local single-frame development build and its provisioning profile
lacked the [iOS multicast entitlement](development.md#foreground-wi-fi-on-ios).
The follow-up did not reproduce a missed window with the phone reporting
readiness. It cannot establish whether the earlier misses were due to
broadcast delivery, the listener or the return path.

### Receive-only comparison

A temporary receive-only executable used the Release scanner and its
[native AppKit preview](development.md#desktop-qr-preview). The default
camera was the MacBook's built-in FaceTime camera. The NUC displayed six
fresh requests using existing test pairings. The operator checked each
full request fingerprint before a separate Face ID or fingerprint check.

| Phone | Preview during the three runs | Complete responses |
| --- | --- | ---: |
| iPhone, default static response | Visible, dragged, hidden | 3/3 |
| Samsung SM-F9660, folded outer screen, 250 ms rotation | Visible, hidden then restored, hidden | 3/3 |

The operator reported quick recognition after alignment with both phones
and confirmed that dragging, hiding and restoring worked. In these runs
the Mac checked QR reassembly, the expected response length and canonical decoding. It
did not verify the signatures or return responses to the NUC. These
checks measure collection only. The elapsed times included manual
positioning and phone verification, so they do not measure decoder speed.

A separate synthetic window test covered reopening a second panel in the
same process, expanding near the bottom of the work area, Escape and the
close button. It did not access the camera.

## Optional Windows viewfinder

### Borderless window

We tested the [Windows preview](development.md#desktop-qr-preview) on the NUC
using a temporary Release build and the standard `age` QR plugin path.
The Samsung SM-F9660 stayed folded and rotated three response frames at
250 ms intervals. The operator compared the full request fingerprint and
completed a new fingerprint check for each request.

| Run | Interaction | Observed progress | First observed frame to caller exit | Result |
| --- | --- | --- | ---: | --- |
| 1 | Move the pointer away and align the code | 1/3 then 2/3 | 1,298 ms | Decrypted file matched |
| 2 | Drag the preview before scanning | 1/3 then 2/3 | 1,208 ms | Decrypted file matched |
| 3 | Hide the preview before scanning | 1/3 then 2/3 | 1,163 ms | Decrypted file matched |

The operator confirmed that fading, dragging, alignment and the compact
view worked. A separate hide, restore and cancel check produced no
plaintext. The harness sampled progress in the window caption and timed
the caller's exit. These intervals include work after reassembly and
cannot be compared directly with decoder timings. No camera images were
saved.

The phone runs preceded two follow-up fixes. On the NUC at 150% scaling,
expanding a compact window at the bottom of the work area placed its
bottom edge 300 pixels too low. After the positioning fix, the same
synthetic test placed the bottom edge exactly at the work area boundary
and verified Escape and close handling. A separate CLI regression covers
the distinction between cancellation and camera failure. Neither check
requires a camera.

### Original window with a title bar

We used the standard `age` QR plugin path on the NUC.
A temporary test harness displayed the caller's request and fingerprint
beside the native window. It sampled the window height and numeric
progress without capturing any camera images.
The installed desktop plugin and phone app were unchanged.

| Run | Preview | Progress observed | Result |
| --- | --- | --- | --- |
| Cancellation check | Hide, show, cancel | Waiting for response | No plaintext output |
| 1 | Visible | 1/3 then 2/3 | Decrypted file matched |
| 2 | Visible | 1/3 then 2/3 | Decrypted file matched |
| 3 | Hidden before scanning | 1/3 then 2/3 | Decrypted file matched |

The Samsung SM-F9660 stayed folded for all three decryptions. Each used
a fresh fingerprint check and the standard 250 ms rotation. The operator
found it easy to align the phone using the live image and corner marks.
The preview closed after each scan. No test task or plugin process remained.
These checks cover the interaction and end-to-end decryption. They do not
measure a change in decoder speed or success rate.

## Folded Samsung on the NUC after review

We updated Lumekey Debug in place on the SM-F9660 and used the revised
desktop scanner with timing counters. The phone stayed folded and cycled
three frames at the normal 250 ms interval. The operator kept the camera
fixed, adjusted the phone position and used a fresh fingerprint check
for each request.

| Run | First detection of each frame in order | First valid frame to completion | Decryption |
| --- | --- | --- | --- |
| 1 | 3, 1 before restart, then 3 only | Incomplete | No output |
| 2 | 3, 1, 2 | 7,283 ms | Matched |
| 3 | 2, 3, 1 | 431 ms | Matched |

In run 1 the scanner restarted assembly once after the 30-second window.
We stopped the request after the phone was moved away. In run 2 the
scanner detected frame 3 nineteen times and the two denser frames once
each. Both completed runs used gamma 4 for every detection. The timing
excludes the wait for the first valid frame. The variation across these
three trials leaves reliability unresolved. Changes in phone position
prevent attributing the difference to the software update alone.

### Repeat with distance and angle held steady

The same NUC and Samsung builds ran three new requests at 250 ms per
frame. The operator confirmed separate fingerprint checks, a folded phone
throughout and a similar position, angle and display across all three runs.
We did not measure distance or angle independently.

| Run | Frame 1 hits | Frame 2 hits | Frame 3 hits | First valid frame to completion | Decryption |
| --- | --- | --- | --- | --- | --- |
| 1 (last window only) | 0 | 0 | 18 | Incomplete | No output |
| 2 | 4 | 4 | 1 | 514 ms | Matched |
| 3 | 1 | 1 | 4 | 980 ms | Matched |

In run 1 an earlier snapshot also showed only frame 3. The counters
reset when assembly restarted after 30 seconds, so full-run counts are
unavailable. We stopped the request after the restart. In run 2 frame 1
arrived first and frame 2 followed 289 ms later. In run 3 frame 3 arrived
first, followed by frame 2 at 560 ms and frame 1 at 980 ms. All ten
detections of the denser frames in the completed runs used gamma 4.
Repeated detections count until assembly completes. Without independent
display timestamps, these counts cannot establish a hit rate per displayed
frame or distinguish which dense frame is harder to read.

### NUC camera restart comparison with a static symbol

The operator shortened the phone-to-camera distance and aligned the
folded Samsung using the Windows camera preview. A temporary standalone
app displayed the same synthetic symbol throughout at a window brightness
setting of 65%. The Android renderer produced a 65 × 65 grid including
the quiet zone, matching the grid size of each dense response frame.
No real request, phone verification or decryption was involved.

After closing the preview we waited 180 seconds before launching the
first capture. Each process sampled the NUC camera at 2560 × 1440 for
20 seconds and exited. The next process started 15 seconds after exit.
We compared exact synthetic text matches on the same camera samples.
Original counts a match from either `rqrr` or `rxing`. We also ran
`rxing` with gamma 4 on every sample, including original hits.

| Idle interval | Original | Gamma 4 | Original in first second | First matching sample |
| --- | --- | --- | --- | --- |
| 180 s | 147/150 | 150/150 | 8/11 | 265 ms |
| 15 s | 144/147 | 147/147 | 8/11 | 265 ms |
| 15 s | 146/148 | 148/148 | 9/11 | 279 ms |

Each first sample matched. Times start at stream opening and refer to
sample acquisition. After the first second, both paths read all 412
samples. On original pixels `rqrr` accounted for all 437 original hits.
`rxing` alone read 97, 25 and 12 samples respectively before gamma.

We measured the central 720 × 720 pixels before processing. Mean luma
(0–255) and mean absolute four-neighbor Laplacian (an edge strength
proxy) averaged 215.43 and 9.02 after the long idle, then 216.20 and
9.10, and 215.79 and 9.17 on the two restarts. Edge strength rose from
6.85, 8.15 and 7.89 in the first second to about 9.3 in the last 15
seconds. These metrics do not directly measure lens focus or exposure.

The long idle did not reproduce the earlier sustained misses. There was
only one long-idle trial, and samples within each run are correlated.
Distance, brightness, symbol content and rotation differed from the
earlier real-response tests.

### Rotating responses at the closer distance

The operator kept the Samsung folded, verified each new request with
a separate fingerprint check and returned the cover screen to the same
closer distance and angle used for the static test. Lumekey Debug
cycled three real response frames at 250 ms. The NUC matched the expected
decrypted file in all three runs without restarting assembly.

| Run | Frame 1 hits | Frame 2 hits | Frame 3 hits | Gamma 4 hits across all frames | First valid frame to completion |
| --- | --- | --- | --- | --- | --- |
| 1 | 5 | 1 | 4 | 2 | 999 ms |
| 2 | 4 | 1 | 5 | 0 | 596 ms |
| 3 | 1 | 4 | 1 | 0 | 400 ms |

Original pixels yielded 15 of 16 detections of frames 1 and 2, counting
repeats. In the preceding fixed-position series all ten detections of
these frames in the two successful runs required gamma 4. The counts
exclude misses and scanning ended on completion. The first request
started about 127 seconds after the last static capture. This series
did not repeat the 180-second idle condition or isolate distance from
alignment, brightness and changes in response content.

## Stationary checks before review

| Reader | Samsung SM-F9660 folded, 250 ms per frame | iPhone 15 Pro, static response |
| --- | --- | --- |
| Windows NUC | 3/3 matching decryptions | 3/3 matching decryptions |
| MacBook FaceTime HD | 3/3 complete responses | 3/3 complete responses |

These checks preceded the review fixes for a malformed neighboring code
and for Android windows too small to display every frame. We tested those
cases separately with synthetic images and Android unit tests. Each
device combination has only three trials. The results do not establish a
general success rate or isolate the effect of screen size.

At the normal 250 ms interval, the unmarked Samsung Debug build stayed
folded and the operator held the phone and NUC camera steady. All three
requests used separate fingerprint checks and decrypted the expected file.
The desktop collected all three frames in 463, 957 and 543 ms from the
first valid frame, without restarting assembly. These times exclude the
wait for first detection. All seven detections of the two denser frames
used the gamma pass, counting repeats. This small sample covers one camera
and phone combination.

With the same NUC camera fixed, the iPhone 15 Pro displayed the default
static single-frame response after a fresh Face ID check on each of three
requests. All three responses decoded on the gamma 4 pass and all three
decrypted files matched. The operator reported quick recognition once
aligned. The scanner took 14.09, 20.53 and 8.81 seconds from camera start
to the first valid response, including the time to scan the request,
authenticate and position the phone. We did not time alignment separately.
Scanning stopped on success, so these runs measure request completion
and cannot establish a per-camera-frame hit rate.

In a separate receive-only check, the NUC displayed three new requests
for the same iPhone. Each used a separate Face ID check. The MacBook's
built-in FaceTime HD camera (1280 × 720) captured all three static
single-frame responses. The first required gamma 4 and the other two
decoded from the original pixels. The operator reported quick recognition
once aligned. The Mac scanner started independently of the NUC display
and completed reassembly in 278, 256 and 2,652 ms from camera start.
These times do not measure latency from alignment. The Mac checked QR
framing, length and reassembly digest only. It did not authenticate the
responses or forward them to the NUC for decryption.

The same receive-only setup captured all three responses from the folded
Samsung at the normal 250 ms interval. The operator kept the phone folded,
used a fresh fingerprint check each time and reported quick recognition
once aligned with the stationary camera. The MacBook first detected frames
3, 1 and 2 in that order on each run. From the first valid frame, it
completed reassembly in 538, 434 and 504 ms without a restart. Gamma 4
accounted for 15 of 16 detections of frame 1, all 3 of frame 2 and 9 of
11 of frame 3, including repeats. Scanning stopped as soon as frame 2
completed each response. These counts do not measure how often each
displayed frame decoded.

## Synthetic comparison after review

The [camera-free comparison](development.md#desktop-qr-response-comparison)
produced identical counts on Windows x64 and macOS arm64. Each row covers
six sizes and six deterministic responses per size. The two scanners used
the same input pixels. A recovered key matched the expected test key.

| Chunk size | Scanner | Exact frames | Complete responses | Recovered keys |
| --- | --- | --- | --- | --- |
| 120 bytes | Original | 49/108 | 9/36 | 9/36 |
| 120 bytes | With fallback | 108/108 | 36/36 | 36/36 |
| 600 bytes | Original | 3/36 | 3/36 | 3/36 |
| 600 bytes | With fallback | 28/36 | 28/36 | 28/36 |

With 600-byte chunks, the scanner with fallback recovered 0/6 at 120 pixels,
4/6 at 144 pixels and 6/6 at each larger size. The side length measures
the code and quiet zone in simulated camera pixels.

## Baseline and decoder changes

With one Windows camera and the same Samsung debug build, both inner-screen
tests decrypted the expected data. Neither cover-screen attempt completed
while folded. One succeeded after unfolding the phone. The other was
cancelled with no plaintext output.

An experimental iOS build split the response into six frames. With a MacBook
camera, two iPad decryptions succeeded with separate Face ID checks. The same
camera could not assemble a complete iPhone response. The six-frame setting
was specific to the experiment.

On the same Windows NUC, a desktop candidate that tries `rxing` after an
`rqrr` miss decrypted the expected test file twice with the Samsung folded
and once on its inner screen. With the experimental iPhone rotating response,
one decryption matched and the second attempt was closed manually after
Face ID with no plaintext output. The desktop did not count individual
frames or identify which decoder succeeded in these device checks.

## Contrast and display size

On an iPhone 15 Pro, widening the response view alone did not produce a
complete response on that NUC. A narrower two-module border in a separate
six-frame experiment yielded only one of six frames. Keep the four-module
quiet zone and the default single-frame iOS response.

In a 35-second check with a fixed synthetic symbol on the iPhone, `rxing`
read 5 of 201 camera frames without processing and 101 of the same frames
after applying gamma 4. With that additional pass on a miss, the desktop
candidate decrypted the expected test file twice using the default
single-frame response and separate Face ID checks. An intervening request
ended early with no output while the previous response was still facing
the camera. The exact reason for that exit was not recorded.

With the revised Lumekey Debug layout and the same gamma-enabled NUC
candidate, both cover-screen decryptions matched the expected test file.
The Samsung SM-F9660 stayed folded throughout, with a fresh fingerprint
check each time. The second scan took some repositioning or waiting.
The 12.4 and 47.7 seconds include user interaction and verification.
These runs did not measure camera recognition time separately.

In a separate 35-second check on the folded Samsung, a temporary app
displayed the same fixed synthetic test data as the iPhone using the
Android response renderer. On the NUC, `rxing` read 15 of 196 camera
frames directly and 162 with gamma 4. Half-size, sharpened and locally
enhanced images added no hits beyond those 162. The first five seconds
accounted for 28 of 34 misses. All 98 frames from seconds 5 to 25 decoded.

## Samsung frame timing experiments

A temporary Samsung build marked each real response frame above and below
the quiet zone without changing the 250 ms interval. The calibration run
assembled all three frames in 3.23 seconds and decrypted the expected file.
Frame 3 decoded first, but the camera reversed the marker order, so that
run lacked a reliable denominator for frame 1. An early start with a
possible previous response was excluded.

After reversing the marker mapping, three 20-second runs produced no
decodes or plaintext. Matching marker pairs indicated 192, 204 and 208
camera samples for frames 1, 2 and 3 respectively. Another 316 samples
could not be assigned. The zero-hit runs could not independently verify
the marker labels.

Two further folded tests removed the markers and held each frame for
3.02–3.09 seconds. Both used fresh fingerprint checks. The NUC matched
camera timestamps to phone draw times, skipping the initial positioning
interval and 600 ms on either side of each transition. In the first run,
frames 1, 2 and 3 decoded in 0/61, 0/61 and 15/62 samples respectively.
All 15 hits came from one of the two appearances of frame 3. Frame 2
decoded once after the measurement window. In the second run the counts
were 0/60, 0/60 and 0/61. A frame 1 detection at or before the first draw
could not be attributed reliably. Neither run assembled a response or
produced plaintext. The operator reported moving the camera during this
testing, so keep these observations separate from the stationary repeat.

With the camera and folded phone held steady, the same slow rotation
assembled a new response 6.81 seconds after the first draw and the
decrypted test file matched. The two original-pixel decoders together
read 7/65, 12/64 and 39/67 samples for frames 1, 2 and 3. The gamma pass
on misses raised those counts to 60/65, 54/64 and 55/67. Excluding a full
second on either side of each transition instead gave 34/36, 31/36 and
32/38. Samples within one response are correlated. These counts cannot
isolate the effect of motion or predict success at the normal 250 ms cadence.
