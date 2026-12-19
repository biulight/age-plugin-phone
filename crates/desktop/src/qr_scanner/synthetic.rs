//! Reproducible camera-free comparison. Only aggregate counts may be printed.

use super::*;
use age_plugin_phone_core::{
    protocol::{
        Error, P256Signer, PairingRecord, ReplayGuard, SignedUnwrapRequest, SignedUnwrapResponse,
        UnwrapRequest, VerifiedRequest, fragment_qr_message, open_response, seal_response,
    },
    recipient::{Recipient, unwrap_file_key, wrap_file_key},
};
use p256::{SecretKey, ecdsa::SigningKey, elliptic_curve::sec1::ToEncodedPoint as _};
use qrcode::{Color, EcLevel, QrCode};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng as _;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

// Side includes four quiet modules per edge. Sample a 1.5-pixel footprint
// with a slight rotation to simulate blur and fractional module boundaries.
fn camera_image(text: &str, side: i32, tilt: i32) -> Vec<u8> {
    let code = QrCode::with_error_correction_level(text, EcLevel::L).unwrap();
    let modules = i32::try_from(code.width()).unwrap();
    let mut pixels = vec![48; (WIDTH * HEIGHT) as usize];
    let center_x = i32::try_from(WIDTH / 2).unwrap();
    let center_y = i32::try_from(HEIGHT / 2).unwrap();
    // Coordinates use sixteenths of a pixel. The rotation below scales by
    // 100 so each test uses integer arithmetic, including at module edges.
    let span = side * 16 * 100;
    let module = |a: i32| ((a + span / 2) * (modules + 8)).div_euclid(span) - 4;
    let radius = side * 3 / 5;
    for y in -radius..radius {
        for x in -radius..radius {
            let mut sum = 0;
            for dy in [-9, -3, 3, 9] {
                for dx in [-9, -3, 3, 9] {
                    let u = 16 * x + dx;
                    let v = 16 * y + dy;
                    let col = module(100 * u + tilt * v);
                    let row = module(100 * v - tilt * u);
                    let inside = |i| (0..modules).contains(&i);
                    let paper = |i| (-4..modules + 4).contains(&i);
                    sum += if !paper(col) || !paper(row) {
                        48
                    } else if inside(col)
                        && inside(row)
                        && code[(usize::try_from(col).unwrap(), usize::try_from(row).unwrap())]
                            == Color::Dark
                    {
                        24
                    } else {
                        232
                    };
                }
            }
            let col = usize::try_from(x + center_x).unwrap();
            let row = usize::try_from(y + center_y).unwrap();
            pixels[row * WIDTH as usize + col] = u8::try_from(sum / 16).unwrap();
        }
    }
    pixels
}

#[derive(Default, Debug)]
struct Counts {
    frames: usize,
    complete: usize,
    opened: usize,
}

fn signed_response(rng: &mut ChaCha8Rng) -> (PairingRecord, VerifiedRequest, SecretKey, Vec<u8>) {
    let desktop = SigningKey::random(rng);
    let phone = SigningKey::random(rng);
    let identity = SecretKey::random(rng);
    let session = SecretKey::random(rng);
    let recipient =
        Recipient::from_public_key_bytes(identity.public_key().to_encoded_point(true).as_bytes())
            .unwrap();
    let pairing = PairingRecord {
        desktop_id: [1; 16],
        identity_id: [2; 16],
        desktop_signing_public_key: desktop.public_key().unwrap(),
        desktop_selection_public_key: SigningKey::random(rng).public_key().unwrap(),
        phone_signing_public_key: phone.public_key().unwrap(),
    };
    let request = SignedUnwrapRequest::sign(
        UnwrapRequest {
            desktop_id: pairing.desktop_id,
            identity_id: pairing.identity_id,
            request_id: [3; 16],
            nonce: [4; 32],
            session_public_key: session
                .public_key()
                .to_encoded_point(true)
                .as_bytes()
                .try_into()
                .unwrap(),
            recipient_stanza: wrap_file_key(&recipient, &[5; 16], rng).unwrap(),
            expires_at_unix: 300,
            caller_hint: None,
        },
        &desktop,
    )
    .unwrap();
    let verified = ReplayGuard::default()
        .verify_request(request, &pairing, 0)
        .unwrap();
    let key = unwrap_file_key(&identity, &verified.payload().recipient_stanza).unwrap();
    let response = seal_response(&verified, &key, &phone, rng)
        .unwrap()
        .encode();
    (pairing, verified, session, response)
}

fn compare(chunk: usize, side: i32, tilts: &[i32]) -> [Counts; 2] {
    let mut counts = [Counts::default(), Counts::default()];
    for (seed, &tilt) in tilts.iter().enumerate() {
        let mut rng = ChaCha8Rng::seed_from_u64(seed as u64);
        let (pairing, verified, session, response) = signed_response(&mut rng);
        let frames = fragment_qr_message(&response, chunk, &mut rng).unwrap();
        let mut scans = [(); 2].map(|()| ScanSession::new(0, DEFAULT_SCAN_TIMEOUT));
        for (index, frame) in frames.iter().enumerate() {
            let mut pixels = camera_image(frame.as_str(), side, tilt);
            for (path, (scan, count)) in scans.iter_mut().zip(&mut counts).enumerate() {
                let mut observe = |text: &str| {
                    // Never include decoded QR data in assertion diagnostics.
                    assert!(text.eq(frame.as_str()));
                    count.frames += 1;
                    scan.push(text, index as u64 * 250)
                };
                let complete = if path == 0 {
                    let mut result = None;
                    for text in decode_grids(WIDTH as usize, HEIGHT as usize, &pixels) {
                        result = observe(&text).unwrap().1;
                        if result.is_some() {
                            break;
                        }
                    }
                    result
                } else {
                    scan_pixels(WIDTH, HEIGHT, &mut pixels, observe).unwrap().1
                };
                let Some(bytes) = complete else { continue };
                assert!(response.as_slice().eq(bytes.as_slice()));
                count.complete += 1;
                let signed = SignedUnwrapResponse::decode(&bytes).unwrap();
                let mut replay = ReplayGuard::default();
                let mut open =
                    |peer, now| open_response(&signed, &verified, peer, &session, &mut replay, now);
                let mut other = pairing.clone();
                other.desktop_id[0] ^= 1;
                assert!(matches!(open(&other, 1), Err(Error::BindingMismatch)));
                assert!(matches!(open(&pairing, 301), Err(Error::Expired)));
                assert!(open(&pairing, 1).is_ok_and(|opened| *opened == [5; 16]));
                count.opened += 1;
                assert!(matches!(open(&pairing, 1), Err(Error::Replay)));
            }
        }
    }
    counts
}

#[test]
fn recovers_a_response_with_contrast_compressed_near_white() {
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let (_, _, _, response) = signed_response(&mut rng);
    let frames = fragment_qr_message(&response, 600, &mut rng).unwrap();
    let mut pixels = camera_image(frames[0].as_str(), 224, 3);
    for pixel in &mut pixels {
        *pixel = 232 + *pixel / 11;
    }
    let detected = decode_grids(WIDTH as usize, HEIGHT as usize, &pixels).len();
    assert_eq!(detected, 0);
    assert!(detect_response(WIDTH, HEIGHT, &pixels).is_none());
    let mut scan = ScanSession::new(0, DEFAULT_SCAN_TIMEOUT);
    let (_, complete) = scan_pixels(WIDTH, HEIGHT, &mut pixels, |text| scan.push(text, 1)).unwrap();
    assert!(complete.is_some_and(|bytes| *bytes == response));
}

#[test]
fn malformed_neighbor_does_not_hide_a_low_contrast_response() {
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let (_, _, _, response) = signed_response(&mut rng);
    let frames = fragment_qr_message(&response, 600, &mut rng).unwrap();
    // The left code is visible only on the original pixels. The right
    // response needs highlight expansion on the very same camera frame.
    let neighbor = camera_image("age-phone:qr1:invalid", 144, 3);
    let phone = camera_image(frames[0].as_str(), 224, 3);
    let width = WIDTH as usize;
    let middle = width / 4..width * 3 / 4;
    let mut pixels = Vec::with_capacity(phone.len());
    for (left, right) in neighbor.chunks_exact(width).zip(phone.chunks_exact(width)) {
        pixels.extend(left[middle.clone()].iter().map(|p| p / 4));
        pixels.extend(right[middle.clone()].iter().map(|p| 232 + p / 11));
    }
    let original = decode_grids(WIDTH as usize, HEIGHT as usize, &pixels);
    assert_eq!(original.len(), 1);
    assert!(original[0].as_str().eq("age-phone:qr1:invalid"));
    let expanded: Vec<_> = pixels.iter().copied().map(highlight_contrast).collect();
    assert!(
        detect_response(WIDTH, HEIGHT, &expanded)
            .is_some_and(|text| text.as_str() == frames[0].as_str())
    );
    // A terminal scan error must stop before trying another decoder.
    for error in [
        ScanError::Cancelled,
        ScanError::Timeout,
        ScanError::InvalidTransfer,
    ] {
        let mut attempts = 0;
        let result = scan_pixels(WIDTH, HEIGHT, &mut pixels, |_| {
            attempts += 1;
            Err(error)
        });
        assert!(matches!(result, Err(e) if e == error));
        assert_eq!(attempts, 1);
    }
    let mut scan = ScanSession::new(0, DEFAULT_SCAN_TIMEOUT);
    let (_, complete) = scan_pixels(WIDTH, HEIGHT, &mut pixels, |text| scan.push(text, 1)).unwrap();
    assert!(complete.is_some_and(|bytes| *bytes == response));
}

#[test]
fn reads_small_and_large_phone_responses() {
    for (chunk, frames) in [(120, 3), (600, 1)] {
        for side in [144, 288] {
            let [_, result] = compare(chunk, side, &[3]);
            assert_eq!(result.frames, frames);
            assert_eq!(result.complete, 1);
            assert_eq!(result.opened, 1);
        }
    }
}

#[test]
#[ignore = "synthetic decoder comparison, run in release mode"]
fn compare_phone_response_sizes() {
    for chunk in [120, 600] {
        for side in [120, 144, 160, 180, 224, 288] {
            let [baseline, scanner] = compare(chunk, side, &[0, 2, -5, 9, -10, 5]);
            println!("chunk={chunk} side={side} baseline={baseline:?} scanner={scanner:?}");
            assert!(scanner.opened >= baseline.opened);
        }
    }
}
