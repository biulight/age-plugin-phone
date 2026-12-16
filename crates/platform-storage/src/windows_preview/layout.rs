//! Shared geometry for native hit targets and the Direct2D overlay.
pub(super) const VIDEO_WIDTH: u16 = 448;
pub(super) const VIDEO_HEIGHT: u16 = 252;
pub(super) const COMPACT: u16 = 52;
pub(super) const BUTTON_X: [u16; 2] = [VIDEO_WIDTH - 66, VIDEO_WIDTH - 26];
pub(super) const BUTTON_Y: u16 = 26;
pub(super) const RADIUS: u16 = 18;

pub(super) fn pixels(dip: u16, dpi: u16) -> i32 {
    (i32::from(dip) * i32::from(dpi) + 48) / 96
}

pub(super) fn dpi(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(96).clamp(96, 768)
}

/// Preserve the dragged position when possible. If the window is larger
/// than the work area, align it with the leading edge instead of panicking.
pub(super) fn fit_axis(origin: i32, size: i32, start: i32, end: i32) -> i32 {
    origin.clamp(start, end.saturating_sub(size).max(start))
}

/// Entrance opacity for the entire view, then idle opacity for the controls.
pub(super) fn opacity(open_ms: u128, idle_ms: u128) -> (u8, u8) {
    const FADE: u128 = 150;
    const HOLD: u128 = 2000;
    let alpha = |t: u128| u8::try_from(t.min(FADE) * 255 / FADE).unwrap_or(255);
    (alpha(open_ms), alpha((HOLD + FADE).saturating_sub(idle_ms)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanding_above_the_taskbar_keeps_the_window_on_its_monitor() {
        for scale in [96, 120, 144, 168, 192, 240, 288, 384] {
            let height = pixels(VIDEO_HEIGHT, scale);
            let bottom = 1400;
            let top = bottom - pixels(COMPACT, scale);
            assert_eq!(fit_axis(top, height, 48, bottom), bottom - height);
            assert_eq!(fit_axis(80, height, 48, bottom), 80);
        }
    }

    #[test]
    fn work_area_handles_negative_origins_and_small_monitors() {
        assert_eq!(fit_axis(-1800, 448, -1920, 0), -1800);
        assert_eq!(fit_axis(-100, 448, -1920, 0), -448);
        assert_eq!(fit_axis(-2200, 448, -1920, 0), -1920);
        assert_eq!(fit_axis(-25, 252, -1080, -40), -292);
        assert_eq!(fit_axis(120, 448, 40, 420), 40);
    }

    #[test]
    fn controls_fade_but_are_restored_on_activity() {
        assert_eq!(opacity(0, 0), (0, 255));
        assert_eq!(opacity(75, 75), (127, 255));
        assert_eq!(opacity(150, 150), (255, 255));
        assert_eq!(opacity(2000, 2000), (255, 255));
        assert_eq!(opacity(2075, 2075), (255, 127));
        assert_eq!(opacity(2150, 2150), (255, 0));
        assert_eq!(opacity(u128::MAX, u128::MAX), (255, 0));
        assert_eq!(opacity(3000, 0), (255, 255));
    }

    #[test]
    fn both_buttons_fit_the_compact_and_full_window_at_fractional_scales() {
        assert_eq!(dpi(0), 96);
        for scale in [96, 120, 144, 168, 192, 240, 288, 384] {
            let px = |dip| pixels(dip, dpi(scale));
            let diameter = px(RADIUS * 2);
            assert!(px(BUTTON_X[0] - RADIUS) + diameter < px(BUTTON_X[1] - RADIUS));
            assert!(px(BUTTON_X[1] - RADIUS) + diameter <= px(VIDEO_WIDTH));
            assert!(px(BUTTON_Y - RADIUS) + diameter <= px(COMPACT));
            assert!(px(COMPACT) < px(VIDEO_HEIGHT));
            for x in BUTTON_X {
                assert!((px(x - RADIUS) + diameter / 2).abs_diff(px(x)) <= 1);
            }
        }
    }
}
