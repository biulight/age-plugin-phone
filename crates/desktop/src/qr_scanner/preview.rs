//! Optional in-process viewfinder. The UI sees preview pixels and counts only.
use super::ScanProgress;
use age_plugin_phone_core::protocol::MAX_QR_ASSEMBLY_AGE_MS;
use zeroize::Zeroizing;

#[cfg(target_os = "macos")]
use age_plugin_phone_platform_storage::macos::preview::{HEIGHT, WIDTH};
#[cfg(windows)]
use age_plugin_phone_platform_storage::windows::preview::{HEIGHT, WIDTH};
#[cfg(not(any(windows, target_os = "macos")))]
const WIDTH: usize = 448;
#[cfg(not(any(windows, target_os = "macos")))]
const HEIGHT: usize = 252;

struct Frame {
    pixels: Zeroizing<Vec<u32>>,
    guide_side: u16,
}

fn enabled(setting: &str) -> bool {
    matches!(
        setting.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[derive(Default)]
struct Panel {
    hidden: bool,
    complete: bool,
    latest: Option<Frame>,
    // The assembly deadline starts with the first accepted frame, not the last duplicate.
    progress: Option<(u64, usize, usize)>,
}

impl Panel {
    fn observe(&mut self, progress: ScanProgress, now: u64) {
        if let ScanProgress::Receiving { received, total } = progress {
            let start = self.active(now).map_or(now, |(start, _, _)| start);
            self.progress = Some((start, received, total));
        }
    }

    fn active(&self, now: u64) -> Option<(u64, usize, usize)> {
        self.progress
            .filter(|&(start, _, _)| now.saturating_sub(start) <= MAX_QR_ASSEMBLY_AGE_MS)
    }

    fn toggle(&mut self) {
        self.hidden = !self.hidden;
        self.latest = None;
    }

    fn finish(&mut self) {
        self.complete = true;
        self.latest = None;
    }

    fn replace(&mut self, frame: Frame) {
        if !self.hidden && !self.complete {
            self.latest = Some(frame);
        }
    }
}

// The guide always fits the actual image, including portrait and letterboxed video.
// The window draws all overlays on the UI thread, never onto the decoder input.
fn render(width: usize, height: usize, luma: &[u8]) -> Option<Frame> {
    if width == 0 || height == 0 || width.checked_mul(height)? != luma.len() {
        return None;
    }
    let w = WIDTH.min(HEIGHT.checked_mul(width)? / height);
    let h = HEIGHT.min(WIDTH.checked_mul(height)? / width);
    let side = (w.min(h) * 2 / 3) & !1;
    if side < 16 {
        return None;
    }
    let mut pixels = Zeroizing::new(vec![0x0010_1c24; WIDTH * HEIGHT]);
    for y in 0..h {
        let row = y * height / h * width;
        let dst = (y + (HEIGHT - h) / 2) * WIDTH + (WIDTH - w) / 2;
        for x in 0..w {
            let v = u32::from(luma[row + x * width / w]);
            pixels[dst + x] = v * 0x0001_0101;
        }
    }
    Some(Frame {
        pixels,
        guide_side: u16::try_from(side).ok()?,
    })
}

#[cfg(any(windows, target_os = "macos"))]
pub(super) use native::Preview;
#[cfg(target_os = "macos")]
pub(super) use native::{Feed, MainThread};

#[cfg(any(windows, target_os = "macos"))]
mod native {
    use super::{Panel, ScanProgress, enabled, render};
    #[cfg(target_os = "macos")]
    use age_plugin_phone_platform_storage::macos::preview::{Event, Window, chinese_ui};
    #[cfg(windows)]
    use age_plugin_phone_platform_storage::windows::preview::{Event, Window, chinese_ui};
    use std::{
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    #[cfg(windows)]
    use std::thread;

    pub(crate) struct Preview {
        state: Arc<Mutex<Panel>>,
        next: Duration,
    }
    // A single owner on each side. The camera never waits for drawing.
    pub(crate) struct Feed {
        state: Arc<Mutex<Panel>>,
        start: Instant,
    }

    impl Preview {
        pub(crate) fn start(
            start: Instant,
            cancelled: &Arc<AtomicBool>,
            #[cfg(target_os = "macos")] output: &std::sync::mpsc::SyncSender<Feed>,
        ) -> Option<Self> {
            if !enabled(&std::env::var("AGE_PLUGIN_PHONE_QR_PREVIEW").ok()?)
                || cancelled.load(Ordering::Acquire)
            {
                return None;
            }
            let state = Arc::new(Mutex::new(Panel::default()));
            let feed = Feed {
                state: Arc::clone(&state),
                start,
            };
            #[cfg(target_os = "macos")]
            output.try_send(feed).ok()?;
            #[cfg(windows)]
            {
                let stop = Arc::clone(cancelled);
                thread::Builder::new()
                    .name("qr-preview".into())
                    .spawn(move || {
                        if let Some(mut ui) = Display::open(feed, &stop) {
                            while ui.tick(&stop) {
                                thread::sleep(Duration::from_millis(20));
                            }
                        }
                    })
                    .ok()?;
            }
            Some(Self {
                state,
                next: Duration::ZERO,
            })
        }

        pub(crate) fn publish(&mut self, w: u32, h: u32, luma: &[u8], now: Duration) {
            if now < self.next || Arc::strong_count(&self.state) == 1 {
                return;
            }
            self.next = now + Duration::from_millis(80);
            if !self.state.try_lock().is_ok_and(|panel| !panel.hidden) {
                return;
            }
            if let Some(frame) = render(w as usize, h as usize, luma)
                && let Ok(mut panel) = self.state.try_lock()
            {
                panel.replace(frame);
            }
        }

        pub(crate) fn complete(&self) {
            if let Ok(mut panel) = self.state.lock() {
                panel.finish();
            }
        }

        pub(crate) fn progress(&self, progress: ScanProgress, now: u64) {
            if progress != ScanProgress::Waiting
                && let Ok(mut panel) = self.state.lock()
            {
                panel.observe(progress, now);
            }
        }
    }

    struct Display {
        feed: Feed,
        window: Window,
        zh: bool,
        align: &'static str,
        hide: &'static str,
        show: &'static str,
    }

    impl Display {
        fn open(feed: Feed, stop: &AtomicBool) -> Option<Self> {
            if stop.load(Ordering::Acquire) || Arc::strong_count(&feed.state) == 1 {
                return None;
            }
            let zh = chinese_ui();
            let (title, align, hide, show, cancel) = if zh {
                (
                    "Lumekey · 扫描响应码",
                    "请对准手机响应码",
                    "隐藏预览",
                    "显示预览",
                    "取消扫码",
                )
            } else {
                (
                    "Lumekey · Scan response",
                    "Center the response code",
                    "Hide preview",
                    "Show preview",
                    "Cancel scan",
                )
            };

            let window = Window::open(title, align, hide, cancel)?;
            Some(Self {
                feed,
                window,
                zh,
                align,
                hide,
                show,
            })
        }

        fn tick(&mut self, stop: &AtomicBool) -> bool {
            let window = &mut self.window;
            let Feed { state, start } = &self.feed;
            let event = window.poll();
            if event == Event::Cancel {
                stop.store(true, Ordering::Release);
                return false;
            }
            let (hidden, progress, frame, complete) = {
                let Ok(mut panel) = state.lock() else {
                    return false;
                };
                if !panel.complete
                    && (stop.load(Ordering::Acquire) || Arc::strong_count(state) == 1)
                {
                    return false;
                }
                if event == Event::Toggle {
                    panel.toggle();
                }
                let now = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
                (
                    panel.hidden,
                    panel.active(now),
                    panel.latest.take(),
                    panel.complete,
                )
            };
            if event == Event::Toggle {
                window.set_collapsed(hidden, if hidden { self.show } else { self.hide });
            }
            let status = match (complete, progress) {
                (true, _) if self.zh => "已收齐响应".into(),
                (true, _) => "Response collected".into(),
                (_, Some((_, n, total))) => format!("{n} / {total}"),
                _ if hidden && self.zh => "正在扫码".into(),
                _ if hidden => "Scanning".into(),
                _ => self.align.into(),
            };
            let dots = progress
                .and_then(|(_, n, total)| Some((u8::try_from(n).ok()?, u8::try_from(total).ok()?)));
            if !window.draw(
                frame.as_ref().map(|f| (f.pixels.as_slice(), f.guide_side)),
                &status,
                dots,
                complete,
            ) {
                return false;
            }
            // Only the detached Windows thread can hold the acknowledgement
            // after collection. Never delay signature verification on the caller.
            #[cfg(windows)]
            if complete {
                thread::sleep(Duration::from_millis(180));
            }
            !complete
        }
    }

    // The lease stays on the calling thread. ScannerHandle remains Send and
    // the capture worker never invokes AppKit, even during cancellation.
    #[cfg(target_os = "macos")]
    #[derive(Default)]
    pub(crate) struct MainThread(Option<Display>);

    #[cfg(target_os = "macos")]
    impl MainThread {
        pub(crate) fn pump(&mut self, scanner: &super::super::ScannerHandle) -> bool {
            if self.0.is_none() {
                self.0 = scanner
                    .feed
                    .try_recv()
                    .ok()
                    .and_then(|feed| Display::open(feed, &scanner.cancelled));
            }
            if self
                .0
                .as_mut()
                .is_some_and(|ui| !ui.tick(&scanner.cancelled))
            {
                self.0 = None;
            }
            self.0.is_some()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr_scanner::ScanSession;
    use age_plugin_phone_core::protocol::fragment_qr_message;
    use rand_core::OsRng;
    use std::time::Duration;

    #[test]
    fn opt_in_requires_a_recognized_setting() {
        for value in ["1", " on ", "YES", "true"] {
            assert!(enabled(value));
        }
        for value in ["", "0", "off", "false", "auto", "1,2"] {
            assert!(!enabled(value));
        }
    }

    #[test]
    fn preview_fits_landscape_and_portrait_without_mutating_input() {
        assert!(render(0, 1, &[]).is_none());
        assert!(render(usize::MAX, 2, &[]).is_none());
        assert!(render(80, 80, &[0; 10]).is_none());
        for (w, h) in [(640, 480), (1080, 1920), (2560, 1440)] {
            let image = vec![100; w * h];
            let frame = render(w, h, &image).unwrap();
            assert_eq!(frame.pixels.len(), WIDTH * HEIGHT);
            assert_eq!(frame.pixels[HEIGHT / 2 * WIDTH + WIDTH / 2], 0x0064_6464);
            assert!(usize::from(frame.guide_side) <= HEIGHT * 2 / 3);
            if w < h {
                assert!(usize::from(frame.guide_side) < HEIGHT / 2);
            } else {
                assert_eq!(usize::from(frame.guide_side), HEIGHT * 2 / 3);
            }
            assert!(image.iter().all(|&p| p == 100));
            if w * HEIGHT < h * WIDTH {
                assert_eq!(frame.pixels[WIDTH * HEIGHT / 2], 0x0010_1c24);
            }
        }
    }

    #[test]
    fn hiding_discards_pending_pixels_but_retains_progress() {
        let mut panel = Panel::default();
        panel.observe(
            ScanProgress::Receiving {
                received: 1,
                total: 3,
            },
            0,
        );
        panel.replace(render(64, 64, &[1; 4096]).unwrap());
        panel.replace(render(64, 64, &[2; 4096]).unwrap());
        assert!(
            panel
                .latest
                .as_ref()
                .is_some_and(|v| v.pixels[WIDTH * HEIGHT / 2 + WIDTH / 2] == 0x0002_0202)
        );
        panel.toggle();
        assert!(panel.latest.is_none());
        panel.replace(render(64, 64, &[3; 4096]).unwrap());
        panel.toggle();
        assert!(panel.latest.is_none());
        assert_eq!(panel.active(100), Some((0, 1, 3)));
    }

    #[test]
    fn collection_clears_pixels_and_cannot_reopen_the_feed() {
        let mut panel = Panel::default();
        panel.replace(render(64, 64, &[4; 4096]).unwrap());
        panel.finish();
        assert!(panel.complete && panel.latest.is_none());
        panel.replace(render(64, 64, &[5; 4096]).unwrap());
        assert!(panel.latest.is_none());
    }

    #[test]
    fn only_accepted_unique_fragments_advance_the_display() {
        let mut panel = Panel::default();
        let mut session = ScanSession::new(0, Duration::from_secs(60));
        let a = fragment_qr_message(&[1; 261], 120, &mut OsRng).unwrap();
        let b = fragment_qr_message(&[2; 261], 120, &mut OsRng).unwrap();
        for (t, text) in [
            (1, a[2].as_str()),
            (2, a[2].as_str()),
            (3, b[0].as_str()),
            (4, "age-phone:qr1:bad"),
            (5, "other"),
        ] {
            panel.observe(session.push(text, t).unwrap().0, t);
            assert_eq!(panel.active(t), Some((1, 1, 3)));
        }
        panel.observe(session.push(a[0].as_str(), 6).unwrap().0, 6);
        assert_eq!(panel.active(6), Some((1, 2, 3)));
        let expired = MAX_QR_ASSEMBLY_AGE_MS + 2;
        assert!(panel.active(expired).is_none());
        panel.observe(session.push(b[0].as_str(), expired).unwrap().0, expired);
        assert_eq!(panel.active(expired), Some((expired, 1, 3)));
    }
}
