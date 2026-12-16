//! Thread-affine Win32 viewfinder. Custom messages carry only button IDs.
#[path = "windows_preview/layout.rs"]
mod layout;
use layout::{
    BUTTON_X, BUTTON_Y, COMPACT, RADIUS, VIDEO_HEIGHT, VIDEO_WIDTH, dpi, fit_axis, opacity, pixels,
};
#[path = "windows_preview/paint.rs"]
mod paint;

use std::{mem::size_of_val, ptr, sync::OnceLock, time::Instant};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Globalization::GetUserDefaultUILanguage,
        Graphics::{
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
            Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
                ScreenToClient,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{GetCapture, GetFocus, ReleaseCapture, SetCapture, SetFocus},
            WindowsAndMessaging::{
                BS_OWNERDRAW, CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow,
                DispatchMessageW, GetCursorPos, GetWindowRect, IDC_ARROW, IsDialogMessageW,
                IsWindow, LoadCursorW, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassW,
                SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_NOZORDER, SetWindowDisplayAffinity, SetWindowPos, SetWindowTextW, ShowWindow,
                SystemParametersInfoW, TranslateMessage, WDA_EXCLUDEFROMCAPTURE, WM_APP, WM_CLOSE,
                WM_COMMAND, WM_DRAWITEM, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_PAINT, WM_QUIT, WNDCLASSW, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::w,
};

pub const WIDTH: usize = VIDEO_WIDTH as usize;
pub const HEIGHT: usize = VIDEO_HEIGHT as usize;
const TOGGLE: usize = 101;
const CANCEL: usize = 102;
const ACTION: u32 = WM_APP + 1;
const CLASS: *const u16 = w!("Lumekey.QrPreview");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Idle,
    Toggle,
    Cancel,
}

#[must_use]
pub fn chinese_ui() -> bool {
    // SAFETY: This query has no parameters or preconditions.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 4 }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: The dispatcher supplies the handles. Never dereference message data.
    unsafe {
        match msg {
            WM_CLOSE => {
                PostMessageW(hwnd, ACTION, CANCEL, 0);
            }
            WM_COMMAND if wp == TOGGLE || wp == CANCEL => {
                PostMessageW(hwnd, ACTION, wp, 0);
            }
            // The parent paints both transparent, owner-drawn buttons in the same pass as video.
            WM_DRAWITEM => return 1,
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    0
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
struct Overlay {
    reveal: u8,
    fade: u8,
    hover: Option<usize>,
    focus: Option<usize>,
}

/// Owns the surface and controls on a dedicated UI thread.
pub struct Window {
    hwnd: HWND,
    buttons: [HWND; 2],
    title: String,
    status: String,
    surface: Option<paint::Surface>,
    dpi: u16,
    collapsed: bool,
    drag: Option<POINT>,
    keyboard: bool,
    opened: Instant,
    last_active: Instant,
    overlay: Overlay,
    dirty: bool,
}

impl Window {
    /// Opens the preview without taking focus. The calling thread is dedicated to this window.
    #[must_use]
    pub fn open(title: &str, status: &str, toggle: &str, cancel: &str) -> Option<Self> {
        static REGISTERED: OnceLock<bool> = OnceLock::new();
        // SAFETY: This thread creates its own HWNDs. The class and callback live for
        // the process lifetime. All strings and stack data live through the respective calls.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(ptr::null());
            if instance.is_null()
                || !*REGISTERED.get_or_init(|| {
                    let class = WNDCLASSW {
                        style: CS_DROPSHADOW,
                        lpfnWndProc: Some(procedure),
                        hInstance: instance,
                        hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                        lpszClassName: CLASS,
                        ..Default::default()
                    };
                    RegisterClassW(&raw const class) != 0
                })
            {
                return None;
            }
            let mut work = RECT::default();
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) == 0 {
                return None;
            }
            let scale = dpi(GetDpiForSystem());
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                wide(title).as_ptr(),
                WS_POPUP,
                (work.right - pixels(VIDEO_WIDTH + 16, scale)).max(work.left),
                work.top + pixels(16, scale),
                pixels(VIDEO_WIDTH, scale),
                pixels(VIDEO_HEIGHT, scale),
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            let button = |id: usize, label: &str| {
                CreateWindowExW(
                    WS_EX_TRANSPARENT,
                    w!("BUTTON"),
                    wide(label).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    0,
                    0,
                    0,
                    0,
                    hwnd,
                    id as _,
                    instance,
                    ptr::null(),
                )
            };
            let now = Instant::now();
            let mut window = Self {
                hwnd,
                buttons: [button(TOGGLE, toggle), button(CANCEL, cancel)],
                title: title.into(),
                status: String::new(),
                surface: None,
                dpi: dpi(GetDpiForWindow(hwnd)),
                collapsed: false,
                drag: None,
                keyboard: false,
                opened: now,
                last_active: now,
                overlay: Overlay::default(),
                dirty: true,
            };
            if window.buttons.iter().any(|b| b.is_null()) {
                return None;
            }
            // Best effort only. Display affinity cannot guarantee confidentiality.
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            let rounded = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const rounded).cast(),
                u32::try_from(size_of_val(&rounded)).ok()?,
            );
            window.layout();
            if !window.draw(None, status, None, false) {
                return None;
            }
            window.opened = Instant::now();
            window.last_active = window.opened;
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(window)
        }
    }

    fn fitted_origin(&self, width: i32, height: i32) -> Option<POINT> {
        let mut bounds = RECT::default();
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
            ..Default::default()
        };
        // SAFETY: Both queries use this thread's window and writable stack storage.
        // Use the current monitor's work area so a taskbar or negative origin is respected.
        unsafe {
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null()
                || GetMonitorInfoW(monitor, &raw mut info) == 0
                || GetWindowRect(self.hwnd, &raw mut bounds) == 0
            {
                return None;
            }
        }
        let work = info.rcWork;
        Some(POINT {
            x: fit_axis(bounds.left, width, work.left, work.right),
            y: fit_axis(bounds.top, height, work.top, work.bottom),
        })
    }

    fn layout(&mut self) {
        self.surface = None;
        let px = |dip| pixels(dip, self.dpi);
        let width = px(VIDEO_WIDTH);
        let height = px(if self.collapsed {
            COMPACT
        } else {
            VIDEO_HEIGHT
        });
        let (origin, move_flag) = self
            .fitted_origin(width, height)
            .map_or((POINT::default(), SWP_NOMOVE), |point| (point, 0));
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: All three handles belong to this thread. No Rust state is passed to Win32.
        unsafe {
            SetWindowPos(
                self.hwnd,
                ptr::null_mut(),
                origin.x,
                origin.y,
                width,
                height,
                flags | move_flag,
            );
            for (button, x) in self.buttons.into_iter().zip(BUTTON_X) {
                SetWindowPos(
                    button,
                    ptr::null_mut(),
                    px(x - RADIUS),
                    px(BUTTON_Y - RADIUS),
                    px(RADIUS * 2),
                    px(RADIUS * 2),
                    flags,
                );
            }
        }
        self.dirty = true;
    }

    /// Pump a bounded batch. Capture for dragging avoids a modal move loop that
    /// would block cancellation, progress and shutdown while holding the mouse.
    pub fn poll(&mut self) -> Event {
        let mut msg = MSG::default();
        // SAFETY: All controls and messages belong to this window thread.
        unsafe {
            for _ in 0..64 {
                if IsWindow(self.hwnd) == 0 {
                    return Event::Cancel;
                }
                if PeekMessageW(&raw mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_LBUTTONDOWN {
                    self.keyboard = false;
                } else if msg.message == WM_KEYDOWN {
                    self.keyboard = true;
                }
                match msg.message {
                    WM_QUIT => return Event::Cancel,
                    WM_KEYDOWN if msg.wParam == 27 => return Event::Cancel,
                    ACTION if msg.hwnd == self.hwnd && msg.wParam == TOGGLE => {
                        return Event::Toggle;
                    }
                    ACTION if msg.hwnd == self.hwnd && msg.wParam == CANCEL => {
                        return Event::Cancel;
                    }
                    WM_PAINT => self.dirty = true,
                    WM_LBUTTONDOWN if msg.hwnd == self.hwnd => {
                        let mut rect = RECT::default();
                        if GetWindowRect(self.hwnd, &raw mut rect) != 0 {
                            self.drag = Some(POINT {
                                x: msg.pt.x - rect.left,
                                y: msg.pt.y - rect.top,
                            });
                            SetFocus(self.hwnd);
                            SetCapture(self.hwnd);
                        }
                    }
                    WM_MOUSEMOVE if GetCapture() == self.hwnd => {
                        if let Some(offset) = self.drag {
                            SetWindowPos(
                                self.hwnd,
                                ptr::null_mut(),
                                msg.pt.x - offset.x,
                                msg.pt.y - offset.y,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                    }
                    WM_LBUTTONUP if GetCapture() == self.hwnd => {
                        self.drag = None;
                        ReleaseCapture();
                    }
                    _ => (),
                }
                if IsDialogMessageW(self.hwnd, &raw const msg) == 0 {
                    TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
            }
            let scale = dpi(GetDpiForWindow(self.hwnd));
            if scale != self.dpi {
                self.dpi = scale;
                self.layout();
            }
        }
        Event::Idle
    }

    pub fn set_collapsed(&mut self, collapsed: bool, label: &str) {
        self.collapsed = collapsed;
        // SAFETY: The terminated label lives through this synchronous call.
        unsafe {
            SetWindowTextW(self.buttons[0], wide(label).as_ptr());
        }
        self.layout();
    }

    fn controls(&mut self) -> Overlay {
        let mut p = POINT::default();
        let px = |dip| pixels(dip, self.dpi);
        // SAFETY: All handles are local. The point is writable for both calls.
        let (inside, focus) = unsafe {
            (
                GetCursorPos(&raw mut p) != 0
                    && ScreenToClient(self.hwnd, &raw mut p) != 0
                    && (0..px(VIDEO_WIDTH)).contains(&p.x)
                    && (0..px(VIDEO_HEIGHT)).contains(&p.y),
                GetFocus(),
            )
        };
        let hover = BUTTON_X.iter().position(|&x| {
            inside
                && p.x.abs_diff(px(x)) <= px(RADIUS).unsigned_abs()
                && p.y.abs_diff(px(BUTTON_Y)) <= px(RADIUS).unsigned_abs()
        });
        let focus = self
            .buttons
            .iter()
            .position(|&b| self.keyboard && b == focus);
        if inside || focus.is_some() || self.collapsed {
            self.last_active = Instant::now();
        }
        let (reveal, fade) = opacity(
            self.opened.elapsed().as_millis(),
            self.last_active.elapsed().as_millis(),
        );
        Overlay {
            reveal,
            fade,
            hover,
            focus,
        }
    }

    /// Paint a top-down BGRX frame. A failure closes only the optional preview.
    #[must_use]
    pub fn draw(
        &mut self,
        frame: Option<(&[u32], u16)>,
        status: &str,
        dots: Option<(u8, u8)>,
        complete: bool,
    ) -> bool {
        let overlay = self.controls();
        if status != self.status {
            status.clone_into(&mut self.status);
            let caption = wide(&format!("{} · {status}", self.title));
            // SAFETY: The window copies the terminated caption synchronously.
            unsafe {
                SetWindowTextW(self.hwnd, caption.as_ptr());
            }
            self.dirty = true;
        }
        if !self.dirty && overlay == self.overlay && frame.is_none() && !complete {
            return true;
        }
        self.overlay = overlay;
        if self.surface.is_none() {
            self.surface = paint::Surface::new(self.hwnd, self.dpi, self.collapsed).ok();
        }
        let Some(surface) = &mut self.surface else {
            return false;
        };
        if surface
            .paint(frame, status, dots, complete, overlay)
            .is_err()
        {
            self.surface = None;
            self.dirty = true;
            return false;
        }
        self.dirty = false;
        true
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.surface = None;
        // SAFETY: The window owns both controls and was created on this thread.
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop; uses synthetic pixels only"]
fn expand_at_bottom_of_work_area() {
    let mut window = Window::open("Preview test", "Scanning", "Hide", "Cancel").unwrap();
    let hwnd = window.hwnd;
    let mut work = RECT::default();
    let mut bounds = RECT::default();
    // SAFETY: This test owns the window. Both output rectangles live through each call.
    unsafe {
        assert_ne!(
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0),
            0
        );
        window.set_collapsed(true, "Show");
        assert_ne!(GetWindowRect(hwnd, &raw mut bounds), 0);
        let compact = bounds.bottom - bounds.top;
        assert_ne!(
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                work.left,
                work.bottom - compact,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            ),
            0
        );
        window.set_collapsed(false, "Hide");
        assert_ne!(GetWindowRect(hwnd, &raw mut bounds), 0);
    }
    assert_eq!(bounds.bottom - bounds.top, pixels(VIDEO_HEIGHT, window.dpi));
    assert_eq!(bounds.bottom, work.bottom);
    assert_eq!(bounds.left, work.left);
    let pixels = vec![0x0020_2430; WIDTH * HEIGHT];
    assert!(window.draw(Some((&pixels, 168)), "1 / 3", Some((1, 3)), false));
    for (message, key) in [(WM_KEYDOWN, 27), (WM_CLOSE, 0)] {
        // SAFETY: Only post scalar values to the test window on this thread.
        unsafe {
            assert_ne!(PostMessageW(hwnd, message, key, 0), 0);
        }
        assert!((0..8).any(|_| window.poll() == Event::Cancel));
    }
}
