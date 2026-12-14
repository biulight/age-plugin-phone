//! Main-thread-only `AppKit` viewfinder. Swift copies borrowed frames synchronously.
use std::{
    ffi::{CString, c_char},
    marker::PhantomData,
    rc::Rc,
};

pub const WIDTH: usize = 448;
pub const HEIGHT: usize = 252;

unsafe extern "C" {
    fn lumekey_preview_chinese() -> i32;
    fn lumekey_preview_open(
        title: *const c_char,
        hint: *const c_char,
        hide: *const c_char,
        cancel: *const c_char,
    ) -> i32;
    fn lumekey_preview_poll() -> i32;
    fn lumekey_preview_collapse(hidden: i32, label: *const c_char);
    fn lumekey_preview_draw(
        pixels: *const u32,
        count: usize,
        side: u16,
        status: *const c_char,
        received: u8,
        total: u8,
        complete: i32,
    );
    fn lumekey_preview_close();
}

#[must_use]
pub fn chinese_ui() -> bool {
    // SAFETY: Reads the preferred language without initializing AppKit.
    unsafe { lumekey_preview_chinese() != 0 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Idle,
    Toggle,
    Cancel,
}

/// A single main-thread lease. Never move this handle to the capture worker.
pub struct Window {
    _main_thread: PhantomData<Rc<()>>,
}

impl Window {
    #[must_use]
    pub fn open(title: &str, hint: &str, hide: &str, cancel: &str) -> Option<Self> {
        let [title, hint, hide, cancel] = [title, hint, hide, cancel].map(CString::new);
        // SAFETY: Only the main thread may enter AppKit. Swift accepts one window
        // at a time and copies the four terminated strings before returning.
        unsafe {
            if libc::pthread_main_np() == 0
                || lumekey_preview_open(
                    title.ok()?.as_ptr(),
                    hint.ok()?.as_ptr(),
                    hide.ok()?.as_ptr(),
                    cancel.ok()?.as_ptr(),
                ) == 0
            {
                return None;
            }
        }
        Some(Self {
            _main_thread: PhantomData,
        })
    }

    pub fn poll(&mut self) -> Event {
        // SAFETY: The lease is live and confined to the main thread.
        match unsafe { lumekey_preview_poll() } {
            1 => Event::Toggle,
            2 => Event::Cancel,
            _ => Event::Idle,
        }
    }

    pub fn set_collapsed(&mut self, hidden: bool, label: &str) {
        if let Ok(label) = CString::new(label) {
            // SAFETY: Swift copies the terminated label synchronously.
            unsafe {
                lumekey_preview_collapse(i32::from(hidden), label.as_ptr());
            }
        }
    }

    #[must_use]
    pub fn draw(
        &mut self,
        frame: Option<(&[u32], u16)>,
        status: &str,
        dots: Option<(u8, u8)>,
        complete: bool,
    ) -> bool {
        let Ok(status) = CString::new(status) else {
            return false;
        };
        let (pixels, side) = frame.unwrap_or((&[], 0));
        if !pixels.is_empty() && pixels.len() != WIDTH * HEIGHT {
            return false;
        }
        let (received, total) = dots.unwrap_or_default();
        // SAFETY: Both buffers live through the call. Swift checks count before
        // copying a full image and never reads the empty slice's pointer.
        unsafe {
            lumekey_preview_draw(
                pixels.as_ptr(),
                pixels.len(),
                side,
                status.as_ptr(),
                received,
                total,
                i32::from(complete),
            );
        }
        true
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: This non-cloneable lease owns the one active AppKit panel.
        unsafe {
            lumekey_preview_close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_caller_leaves_appkit_alone() {
        assert!(
            std::thread::spawn(|| Window::open("Test", "Test", "Hide", "Cancel").is_none())
                .join()
                .unwrap()
        );
    }
}
