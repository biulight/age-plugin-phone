//! Bounded, in-memory desktop QR response scanning.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use age_plugin_phone_core::protocol::{QrAssemblyStatus, QrError, QrReassembler};
#[cfg(target_os = "macos")]
use nokhwa::utils::{CameraFormat, FrameFormat};
use nokhwa::{
    Camera,
    pixel_format::LumaFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use rqrr::PreparedImage;
use thiserror::Error;
use zeroize::Zeroizing;

#[cfg(any(windows, target_os = "macos", test))]
mod preview;

const TRANSPORT_PREFIX: &str = "age-phone:qr1:";
const MAX_FRAME_PIXELS: u64 = 16_000_000;
pub const DEFAULT_SCAN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum ScanError {
    #[error("desktop camera is unavailable")]
    CameraUnavailable,
    #[error("desktop camera frame is unsupported")]
    UnsupportedFrame,
    #[error("QR response scan timed out")]
    Timeout,
    #[error("QR response scan was cancelled")]
    Cancelled,
    #[error("QR response fragments were rejected")]
    InvalidTransfer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanProgress {
    Waiting,
    Receiving { received: usize, total: usize },
}

type ScanUpdate = Result<(ScanProgress, Option<Zeroizing<Vec<u8>>>), ScanError>;

/// Pure framing state used by the camera scanner and negative tests.
pub struct ScanSession {
    assembly: QrReassembler,
    started_at_ms: u64,
    deadline_ms: u64,
    cancelled: bool,
}

impl ScanSession {
    #[must_use]
    pub fn new(started_at_ms: u64, timeout: Duration) -> Self {
        let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
        Self {
            assembly: QrReassembler::new(),
            started_at_ms,
            deadline_ms: started_at_ms.saturating_add(timeout_ms),
            cancelled: false,
        }
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Checks cancellation, monotonic time, and the overall scan deadline.
    ///
    /// # Errors
    ///
    /// Returns [`ScanError::Cancelled`] after cancellation or [`ScanError::Timeout`] when the
    /// deadline has elapsed or the supplied monotonic clock moves backwards.
    pub fn tick(&self, now_ms: u64) -> Result<ScanProgress, ScanError> {
        if self.cancelled {
            return Err(ScanError::Cancelled);
        }
        if now_ms < self.started_at_ms || now_ms > self.deadline_ms {
            return Err(ScanError::Timeout);
        }
        Ok(ScanProgress::Waiting)
    }

    /// Offers one decoded QR text value to the bounded reassembler.
    ///
    /// # Errors
    ///
    /// Returns an error for cancellation, overall timeout, clock rollback, conflicting fragments,
    /// a poisoned assembly, or a completed-message digest failure.
    pub fn push(&mut self, decoded_text: &str, now_ms: u64) -> ScanUpdate {
        self.tick(now_ms)?;
        if !decoded_text.starts_with(TRANSPORT_PREFIX) {
            return Ok((ScanProgress::Waiting, None));
        }

        let status = match self.assembly.push(decoded_text, now_ms) {
            Ok(status) => status,
            Err(
                QrError::MalformedFrame | QrError::UnsupportedVersion | QrError::UnsupportedType,
            ) => {
                return Ok((ScanProgress::Waiting, None));
            }
            Err(QrError::DifferentTransfer) => return Ok((ScanProgress::Waiting, None)),
            Err(QrError::Timeout) => {
                self.assembly.reset();
                match self.assembly.push(decoded_text, now_ms) {
                    Ok(status) => status,
                    Err(_) => return Err(ScanError::InvalidTransfer),
                }
            }
            Err(
                QrError::ConflictingFragment
                | QrError::ClockRollback
                | QrError::DigestMismatch
                | QrError::Poisoned
                | QrError::MessageSize
                | QrError::ChunkSize
                | QrError::TooManyFragments,
            ) => return Err(ScanError::InvalidTransfer),
        };
        match status {
            QrAssemblyStatus::InProgress { received, total } => {
                Ok((ScanProgress::Receiving { received, total }, None))
            }
            QrAssemblyStatus::Complete(message) => Ok((ScanProgress::Waiting, Some(message))),
        }
    }
}

/// A scanner worker. Dropping it requests cancellation without waiting on a blocked camera driver.
pub struct ScannerHandle {
    receiver: Receiver<Result<Zeroizing<Vec<u8>>, ScanError>>,
    cancelled: Arc<AtomicBool>,
    timeout: Duration,
    #[cfg(target_os = "macos")]
    feed: Receiver<preview::Feed>,
}

impl ScannerHandle {
    #[must_use]
    pub fn start_default_camera(timeout: Duration) -> Self {
        Self::spawn(timeout, None)
    }

    /// Starts the default camera and waits until its stream is open before returning the worker.
    ///
    /// # Errors
    ///
    /// Returns an error if the camera cannot be opened or the worker does not
    /// report readiness within ten seconds. `timeout` bounds the scan itself.
    pub fn start_default_camera_checked(timeout: Duration) -> Result<Self, ScanError> {
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let handle = Self::spawn(timeout, Some(ready_sender));
        // Dropping the handle also cancels a driver that finishes opening late.
        ready_receiver
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| ScanError::CameraUnavailable)??;
        Ok(handle)
    }

    fn spawn(timeout: Duration, ready: Option<mpsc::SyncSender<Result<(), ScanError>>>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        #[cfg(target_os = "macos")]
        let (output, feed) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        thread::spawn(move || {
            let camera = open_default_camera_stream();
            if let Some(ready) = ready {
                let _ = ready.send(camera.as_ref().map(|_| ()).map_err(|e| *e));
            }
            let result = camera.and_then(|camera| {
                scan_camera(
                    camera,
                    timeout,
                    &worker_cancelled,
                    #[cfg(target_os = "macos")]
                    &output,
                )
            });
            let _ = sender.send(result);
        });
        Self {
            receiver,
            cancelled,
            timeout,
            #[cfg(target_os = "macos")]
            feed,
        }
    }

    /// Polls the camera worker without blocking.
    ///
    /// # Errors
    ///
    /// Returns [`ScanError::Cancelled`] on cancellation, the worker's scan error, or
    /// [`ScanError::CameraUnavailable`] if it terminated
    /// unexpectedly.
    pub fn try_result(&self) -> Result<Option<Zeroizing<Vec<u8>>>, ScanError> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(ScanError::Cancelled);
        }
        match self.receiver.try_recv() {
            Ok(result) => result.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(ScanError::CameraUnavailable),
        }
    }

    /// Waits for one complete response or a terminal scanner error.
    ///
    /// # Errors
    ///
    /// Returns the worker's scan error, or [`ScanError::CameraUnavailable`] if it terminated
    /// unexpectedly.
    pub fn wait(self) -> Result<Zeroizing<Vec<u8>>, ScanError> {
        let started = Instant::now();
        let response = self.polling().receive(self.timeout)?;
        // A zero-length channel poll can still retrieve a queued result after
        // processing UI events. The blocking caller's deadline includes that work.
        match response {
            Some(message) if started.elapsed() < self.timeout => Ok(message),
            _ => Err(ScanError::Timeout),
        }
    }

    /// Keep this scope alive while rotating terminal QR frames. On macOS
    /// it owns the main-thread preview for the duration of the exchange.
    #[must_use]
    pub fn polling(&self) -> ScanPoll<'_> {
        ScanPoll {
            scanner: self,
            #[cfg(target_os = "macos")]
            ui: preview::MainThread::default(),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Drop for ScannerHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub struct ScanPoll<'a> {
    scanner: &'a ScannerHandle,
    #[cfg(target_os = "macos")]
    ui: preview::MainThread,
}

impl ScanPoll<'_> {
    /// Wait up to one display interval, servicing the optional viewfinder.
    /// Returns None if the caller should display the next terminal frame.
    ///
    /// # Errors
    ///
    /// Returns the worker error or cancellation even when capture is stalled.
    pub fn receive(&mut self, interval: Duration) -> Result<Option<Zeroizing<Vec<u8>>>, ScanError> {
        let started = Instant::now();
        let scanner = self.scanner;
        loop {
            #[cfg(target_os = "macos")]
            let visible = self.ui.pump(scanner);
            #[cfg(not(target_os = "macos"))]
            let visible = false;
            if scanner.cancelled.load(Ordering::Acquire) {
                return Err(ScanError::Cancelled);
            }
            let remaining = interval.saturating_sub(started.elapsed());
            let slice = Duration::from_millis(if visible { 16 } else { 50 });
            let result = scanner.receiver.recv_timeout(remaining.min(slice));
            #[cfg(target_os = "macos")]
            if result.is_ok() && visible {
                self.ui.pump(scanner);
            }
            if scanner.cancelled.load(Ordering::Acquire) {
                return Err(ScanError::Cancelled);
            }
            match result {
                Ok(result) => return result.map(Some),
                Err(RecvTimeoutError::Timeout) if started.elapsed() < interval => (),
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => return Err(ScanError::CameraUnavailable),
            }
        }
    }
}

fn scan_camera(
    mut camera: Camera,
    timeout: Duration,
    cancelled: &Arc<AtomicBool>,
    #[cfg(target_os = "macos")] output: &mpsc::SyncSender<preview::Feed>,
) -> Result<Zeroizing<Vec<u8>>, ScanError> {
    let resolution = camera.resolution();
    check_frame_size(resolution.width_x, resolution.height_y)?;

    let started = Instant::now();
    let elapsed_ms = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut session = ScanSession::new(0, timeout);
    #[cfg(any(windows, target_os = "macos"))]
    let mut preview = preview::Preview::start(
        started,
        cancelled,
        #[cfg(target_os = "macos")]
        output,
    );
    loop {
        if cancelled.load(Ordering::Acquire) {
            session.cancel();
        }
        session.tick(elapsed_ms())?;
        let frame = camera.frame().map_err(|_| ScanError::CameraUnavailable)?;
        let size = frame.resolution();
        check_frame_size(size.width_x, size.height_y)?;
        let image = frame
            .decode_image::<LumaFormat>()
            .map_err(|_| ScanError::UnsupportedFrame)?;
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(view) = &mut preview {
            // The fallback decoder may transform this buffer in place.
            view.publish(
                image.width(),
                image.height(),
                image.as_raw(),
                started.elapsed(),
            );
        }
        let (_, complete) = scan_pixels(
            image.width(),
            image.height(),
            &mut image.into_raw(),
            |text| {
                // Capture and decoding can both outlast the remaining scan window.
                if cancelled.load(Ordering::Acquire) {
                    return Err(ScanError::Cancelled);
                }
                let now = elapsed_ms();
                let update = session.push(text, now)?;
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(view) = &preview {
                    view.progress(update.0, now);
                }
                Ok(update)
            },
        )?;
        if let Some(message) = complete {
            #[cfg(any(windows, target_os = "macos"))]
            if let Some(view) = &preview {
                view.complete();
            }
            return Ok(message);
        }
    }
}

#[cfg(target_os = "macos")]
fn open_default_camera_stream() -> Result<Camera, ScanError> {
    // `RequestedFormatType::None` currently selects a rejected 1080p/15fps YUYV mode on some
    // FaceTime cameras. Keep AVFoundation negotiation explicit and bounded instead.
    let candidates = [
        CameraFormat::new_from(1280, 720, FrameFormat::NV12, 30),
        CameraFormat::new_from(640, 480, FrameFormat::NV12, 30),
        CameraFormat::new_from(1920, 1080, FrameFormat::NV12, 30),
        CameraFormat::new_from(1280, 720, FrameFormat::YUYV, 30),
        CameraFormat::new_from(640, 480, FrameFormat::YUYV, 30),
    ];
    for format in candidates {
        let requested = RequestedFormat::new::<LumaFormat>(RequestedFormatType::Exact(format));
        let Ok(mut camera) = Camera::new(CameraIndex::Index(0), requested) else {
            continue;
        };
        if camera.open_stream().is_ok() {
            return Ok(camera);
        }
    }
    Err(ScanError::CameraUnavailable)
}

#[cfg(not(target_os = "macos"))]
fn open_default_camera_stream() -> Result<Camera, ScanError> {
    let requested = RequestedFormat::new::<LumaFormat>(RequestedFormatType::None);
    let mut camera =
        Camera::new(CameraIndex::Index(0), requested).map_err(|_| ScanError::CameraUnavailable)?;
    camera
        .open_stream()
        .map_err(|_| ScanError::CameraUnavailable)?;
    Ok(camera)
}

fn check_frame_size(width: u32, height: u32) -> Result<(), ScanError> {
    if !(1..=MAX_FRAME_PIXELS).contains(&(u64::from(width) * u64::from(height))) {
        return Err(ScanError::UnsupportedFrame);
    }
    Ok(())
}

fn scan_pixels(
    width: u32,
    height: u32,
    greyscale: &mut [u8],
    mut push: impl FnMut(&str) -> ScanUpdate,
) -> ScanUpdate {
    check_frame_size(width, height)?;
    if width as usize * height as usize != greyscale.len() {
        return Err(ScanError::UnsupportedFrame);
    }

    // Keep all grids from the first pass. A prefix alone does not mean
    // the reassembler accepted a frame for the current transfer.
    let mut progress = ScanProgress::Waiting;
    for text in decode_grids(width as usize, height as usize, greyscale) {
        let update = push(&text)?;
        if update.1.is_some() {
            return Ok(update);
        }
        if update.0 != ScanProgress::Waiting {
            progress = update.0;
        }
    }
    if progress != ScanProgress::Waiting {
        return Ok((progress, None));
    }
    if let Some(text) = detect_response(width, height, greyscale) {
        let update = push(&text)?;
        if update.0 != ScanProgress::Waiting || update.1.is_some() {
            return Ok(update);
        }
    }
    // Bright screens can compress contrast near white. Expand that range
    // with gamma 4, in place on the disposable camera buffer.
    for pixel in greyscale.iter_mut() {
        *pixel = highlight_contrast(*pixel);
    }
    match detect_response(width, height, greyscale) {
        Some(text) => push(&text),
        None => Ok((ScanProgress::Waiting, None)),
    }
}

fn highlight_contrast(value: u8) -> u8 {
    let squared = u32::from(value) * u32::from(value) / 255;
    u8::try_from(squared * squared / 255).unwrap_or(u8::MAX)
}

fn detect_response(width: u32, height: u32, pixels: &[u8]) -> Option<Zeroizing<String>> {
    let result = rxing::helpers::detect_in_luma_slice(
        pixels,
        width,
        height,
        Some(rxing::BarcodeFormat::QR_CODE),
    )
    .ok()?;
    let text = result.getText();
    text.starts_with(TRANSPORT_PREFIX)
        .then(|| Zeroizing::new(text.to_owned()))
}

fn decode_grids(width: usize, height: usize, greyscale: &[u8]) -> Vec<Zeroizing<String>> {
    let mut prepared =
        PreparedImage::prepare_from_greyscale(width, height, |x, y| greyscale[y * width + x]);
    prepared
        .detect_grids()
        .into_iter()
        .filter_map(|grid| {
            grid.decode()
                .ok()
                .map(|(_, decoded)| Zeroizing::new(decoded))
        })
        .collect()
}

#[cfg(test)]
mod synthetic;

#[cfg(test)]
mod tests {
    use super::*;
    use age_plugin_phone_core::protocol::{MAX_QR_ASSEMBLY_AGE_MS, fragment_qr_message};
    use qrcode::{QrCode, types::Color};
    use rand_core::OsRng;

    #[test]
    fn rejects_invalid_camera_dimensions_and_missing_pixels() {
        for (width, height) in [(0, 0), (u32::MAX, u32::MAX), (640, 480)] {
            assert!(matches!(
                scan_pixels(width, height, &mut [0; 16], |_| unreachable!()),
                Err(ScanError::UnsupportedFrame)
            ));
        }
        assert_eq!(
            check_frame_size(4001, 4000),
            Err(ScanError::UnsupportedFrame)
        );
    }

    #[test]
    fn reassembles_out_of_order_frames_and_duplicates() {
        let frames = fragment_qr_message(&vec![0x5a; 1_300], 600, &mut OsRng).unwrap();
        let mut session = ScanSession::new(100, Duration::from_secs(60));
        assert!(session.push(frames[2].as_str(), 101).unwrap().1.is_none());
        assert!(session.push(frames[2].as_str(), 102).unwrap().1.is_none());
        assert!(session.push(frames[0].as_str(), 103).unwrap().1.is_none());
        let complete = session.push(frames[1].as_str(), 104).unwrap().1.unwrap();
        assert_eq!(complete.as_slice(), &[0x5a; 1_300]);
    }

    #[test]
    fn decodes_a_transport_frame_from_greyscale_pixels() {
        let frames = fragment_qr_message(b"camera decoder probe", 600, &mut OsRng).unwrap();
        let code = QrCode::new(frames[0].as_str()).unwrap();
        let modules = code.width();
        let quiet_modules = 4;
        let scale = 6;
        let width = (modules + quiet_modules * 2) * scale;
        let mut pixels = vec![232_u8; width * width];
        for module_y in 0..modules {
            for module_x in 0..modules {
                if code[(module_x, module_y)] != Color::Dark {
                    continue;
                }
                let left = (module_x + quiet_modules) * scale;
                let top = (module_y + quiet_modules) * scale;
                for y in top..top + scale {
                    pixels[y * width + left..y * width + left + scale].fill(0);
                }
            }
        }
        let width = u32::try_from(width).unwrap();
        let mut session = ScanSession::new(0, DEFAULT_SCAN_TIMEOUT);
        let (_, complete) = scan_pixels(width, width, &mut pixels, |text| {
            assert!(text.eq(frames[0].as_str()));
            session.push(text, 1)
        })
        .unwrap();
        assert!(complete.is_some());
        // An accepted raw frame must skip the in-place gamma pass.
        assert!(pixels.iter().all(|&pixel| pixel == 0 || pixel == 232));
    }

    #[test]
    fn ignores_unrelated_malformed_and_wrong_transfer_frames() {
        let first = fragment_qr_message(&vec![1; 700], 600, &mut OsRng).unwrap();
        let other = fragment_qr_message(&vec![2; 700], 600, &mut OsRng).unwrap();
        let mut session = ScanSession::new(0, Duration::from_secs(60));
        assert!(
            session
                .push("https://example.invalid", 1)
                .unwrap()
                .1
                .is_none()
        );
        assert!(
            session
                .push("age-phone:qr1:not-valid", 2)
                .unwrap()
                .1
                .is_none()
        );
        assert!(session.push(first[0].as_str(), 3).unwrap().1.is_none());
        assert!(session.push(other[1].as_str(), 4).unwrap().1.is_none());
        let complete = session.push(first[1].as_str(), 5).unwrap().1.unwrap();
        assert_eq!(complete.as_slice(), &[1; 700]);
    }

    #[test]
    fn incomplete_transfer_can_restart_after_assembly_timeout() {
        let first = fragment_qr_message(&vec![1; 700], 600, &mut OsRng).unwrap();
        let second = fragment_qr_message(&vec![2; 700], 600, &mut OsRng).unwrap();
        let mut session = ScanSession::new(0, Duration::from_secs(90));
        session.push(first[0].as_str(), 1).unwrap();
        session
            .push(second[0].as_str(), MAX_QR_ASSEMBLY_AGE_MS + 2)
            .unwrap();
        let complete = session
            .push(second[1].as_str(), MAX_QR_ASSEMBLY_AGE_MS + 3)
            .unwrap()
            .1
            .unwrap();
        assert_eq!(complete.as_slice(), &[2; 700]);
    }

    #[test]
    fn cancellation_timeout_and_clock_rollback_fail_closed() {
        let mut cancelled = ScanSession::new(10, Duration::from_secs(1));
        cancelled.cancel();
        assert_eq!(cancelled.tick(10), Err(ScanError::Cancelled));

        let timed = ScanSession::new(10, Duration::from_millis(5));
        assert_eq!(timed.tick(16), Err(ScanError::Timeout));
        assert_eq!(timed.tick(9), Err(ScanError::Timeout));
    }

    #[test]
    fn cancellation_rejects_a_queued_response_and_interrupts_a_stalled_capture() {
        for queued in [false, true] {
            let (sender, receiver) = mpsc::sync_channel(1);
            let scanner = ScannerHandle {
                receiver,
                cancelled: Arc::new(AtomicBool::new(false)),
                timeout: Duration::from_secs(1),
                #[cfg(target_os = "macos")]
                feed: mpsc::channel().1,
            };
            if queued {
                assert!(sender.try_send(Ok(Zeroizing::new(vec![1]))).is_ok());
            }
            scanner.cancel();
            assert!(matches!(scanner.try_result(), Err(ScanError::Cancelled)));
            assert!(matches!(scanner.wait(), Err(ScanError::Cancelled)));
            drop(sender);
        }
    }

    #[test]
    fn terminal_polling_keeps_the_worker_across_intervals_and_prioritizes_cancel() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let scanner = ScannerHandle {
            receiver,
            cancelled: Arc::new(AtomicBool::new(false)),
            timeout: Duration::from_secs(1),
            #[cfg(target_os = "macos")]
            feed: mpsc::channel().1,
        };
        let mut poll = scanner.polling();
        assert!(matches!(poll.receive(Duration::ZERO), Ok(None)));
        assert!(matches!(poll.receive(Duration::from_millis(2)), Ok(None)));
        assert!(sender.try_send(Ok(Zeroizing::new(vec![1]))).is_ok());
        scanner.cancel();
        assert!(matches!(
            poll.receive(Duration::ZERO),
            Err(ScanError::Cancelled)
        ));
    }

    #[test]
    fn terminal_polling_delivers_a_queued_result_and_reports_disconnect() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let scanner = ScannerHandle {
            receiver,
            cancelled: Arc::new(AtomicBool::new(false)),
            timeout: Duration::from_secs(1),
            #[cfg(target_os = "macos")]
            feed: mpsc::channel().1,
        };
        let mut poll = scanner.polling();
        assert!(sender.try_send(Ok(Zeroizing::new(vec![1]))).is_ok());
        assert!(matches!(poll.receive(Duration::ZERO), Ok(Some(_))));
        drop(sender);
        assert!(matches!(
            poll.receive(Duration::ZERO),
            Err(ScanError::CameraUnavailable)
        ));
    }

    #[test]
    fn blocking_wait_checks_the_deadline_even_with_a_queued_response() {
        // Once the viewfinder has used up the budget, recv_timeout(ZERO)
        // can still return a result. Only a display poll may accept it.
        for (timeout, expired) in [(Duration::ZERO, true), (Duration::from_secs(5), false)] {
            let (sender, receiver) = mpsc::sync_channel(1);
            let scanner = ScannerHandle {
                receiver,
                cancelled: Arc::new(AtomicBool::new(false)),
                timeout,
                #[cfg(target_os = "macos")]
                feed: mpsc::channel().1,
            };
            assert!(sender.try_send(Ok(Zeroizing::new(vec![1]))).is_ok());
            let result = scanner.wait();
            if expired {
                assert!(matches!(result, Err(ScanError::Timeout)));
            } else {
                assert!(result.is_ok());
            }
        }
    }

    #[test]
    fn blocking_wait_has_an_independent_supervisor_deadline() {
        let (_sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&cancelled);
        let scanner = ScannerHandle {
            receiver,
            cancelled,
            timeout: Duration::from_millis(1),
            #[cfg(target_os = "macos")]
            feed: mpsc::channel().1,
        };
        assert_eq!(scanner.wait(), Err(ScanError::Timeout));
        assert!(observed.load(Ordering::Acquire));
    }
}
