//! Direct2D resources are confined to the preview thread and its HWND.
//! Coordinates are device-independent pixels, including the button hit regions.
use super::{
    BUTTON_X, BUTTON_Y, COMPACT, HEIGHT, Overlay, VIDEO_HEIGHT, VIDEO_WIDTH, WIDTH, pixels,
};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_BEZIER_SEGMENT,
                    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
                    D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
                },
                D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
                D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
                D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
                D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Bitmap,
                ID2D1Factory, ID2D1HwndRenderTarget, ID2D1LinearGradientBrush, ID2D1PathGeometry,
                ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
                IDWriteTextFormat,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        },
    },
    core::{Result, w},
};
use windows_numerics::Vector2;

const BG: D2D1_COLOR_F = color(0.045, 0.065, 0.09, 1.);
const MINT: D2D1_COLOR_F = color(0.23, 0.95, 0.86, 1.);
const WHITE: D2D1_COLOR_F = color(1., 1., 1., 1.);
const STRIDE: u32 = VIDEO_WIDTH as u32 * 4;
const CENTER: f32 = VIDEO_WIDTH as f32 / 2.;

const fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}
fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}
fn round(rect: D2D_RECT_F, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect,
        radiusX: r,
        radiusY: r,
    }
}
fn circle(x: f32, y: f32, r: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: point(x, y),
        radiusX: r,
        radiusY: r,
    }
}

// The small monochrome Aurora Key uses the mobile mark's 301 × 410 view box.
fn mark(factory: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    let p = |x: f32, y: f32| point(18. + (x - 41.) * 0.06, 14. + y * 0.06);
    // SAFETY: The sink is only used between Open and Close, with balanced figures.
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        let curve = |x, y, u, v, a, b| {
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: p(x, y),
                point2: p(u, v),
                point3: p(a, b),
            });
        };
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        sink.BeginFigure(p(66., 194.), D2D1_FIGURE_BEGIN_FILLED);
        curve(4., 110., 104., 8., 229., 5.);
        curve(299., 3., 340., 43., 338., 105.);
        curve(336., 166., 282., 214., 205., 257.);
        sink.AddLine(p(202., 259.));
        for (x, y) in [
            (202., 325.),
            (251., 325.),
            (251., 370.),
            (202., 370.),
            (202., 403.),
            (130., 403.),
            (130., 286.),
        ] {
            sink.AddLine(p(x, y));
        }
        curve(130., 244., 147., 225., 188., 198.);
        curve(242., 163., 284., 142., 284., 100.);
        curve(284., 67., 255., 57., 222., 61.);
        curve(148., 68., 36., 124., 66., 194.);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.BeginFigure(p(70., 198.), D2D1_FIGURE_BEGIN_FILLED);
        curve(37., 168., 48., 128., 97., 92.);
        curve(74., 151., 126., 164., 186., 197.);
        sink.AddLine(p(136., 235.));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(path)
    }
}

pub(super) struct Surface {
    target: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    shade: ID2D1LinearGradientBrush,
    logo: ID2D1PathGeometry,
    font: IDWriteTextFormat,
    video: Option<ID2D1Bitmap>,
    guide: Option<u16>,
}

impl Surface {
    pub(super) fn new(
        hwnd: windows_sys::Win32::Foundation::HWND,
        dpi: u16,
        collapsed: bool,
    ) -> Result<Self> {
        let height = if collapsed { COMPACT } else { VIDEO_HEIGHT };
        // SAFETY: Window owns the HWND for the target's lifetime. All resources
        // are created and destroyed on its UI thread. Calls copy the provided values.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: f32::from(dpi),
                    dpiY: f32::from(dpi),
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: HWND(hwnd),
                    pixelSize: D2D_SIZE_U {
                        width: pixels(VIDEO_WIDTH, dpi).unsigned_abs(),
                        height: pixels(height, dpi).unsigned_abs(),
                    },
                    ..Default::default()
                },
            )?;
            let brush = target.CreateSolidColorBrush(&WHITE, None)?;
            let stops = target.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: D2D1_COLOR_F { a: 0.84, ..BG },
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.,
                        color: D2D1_COLOR_F { a: 0., ..BG },
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let shade = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(0., 0.),
                    endPoint: point(0., 80.),
                },
                None,
                &stops,
            )?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = write.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                15.,
                w!("zh-CN"),
            )?;
            font.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            font.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            font.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let video = if collapsed {
                None
            } else {
                Some(target.CreateBitmap(
                    D2D_SIZE_U {
                        width: u32::from(VIDEO_WIDTH),
                        height: u32::from(VIDEO_HEIGHT),
                    },
                    None,
                    STRIDE,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_IGNORE,
                        },
                        dpiX: 96.,
                        dpiY: 96.,
                    },
                )?)
            };
            Ok(Self {
                target,
                brush,
                shade,
                logo: mark(&factory)?,
                font,
                video,
                guide: None,
            })
        }
    }

    pub(super) fn paint(
        &mut self,
        frame: Option<(&[u32], u16)>,
        status: &str,
        dots: Option<(u8, u8)>,
        complete: bool,
        overlay: Overlay,
    ) -> Result<()> {
        // SAFETY: Full bitmap uploads require exactly HEIGHT rows of STRIDE bytes.
        // The input lives through CopyFromMemory. Only initialized frames are drawn.
        // No fallible drawing operation occurs between BeginDraw and EndDraw.
        unsafe {
            if let (Some(video), Some((pixels, side))) = (&self.video, frame)
                && pixels.len() == WIDTH * HEIGHT
                && (16..=VIDEO_HEIGHT).contains(&side)
            {
                video.CopyFromMemory(None, pixels.as_ptr().cast(), STRIDE)?;
                self.guide = Some(side);
            }
            self.target.BeginDraw();
            self.target.Clear(Some(&BG));
            if let Some(video) = &self.video {
                if let Some(side) = self.guide {
                    self.target.DrawBitmap(
                        video,
                        None,
                        1.,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                    self.guide(f32::from(side));
                } else {
                    self.guide(f32::from(VIDEO_HEIGHT) * 2. / 3.);
                }
            }
            self.controls(overlay);
            self.pill(status, dots, complete);
            if overlay.reveal < 255 && !complete {
                let a = 1. - f32::from(overlay.reveal) / 255.;
                self.target.FillRectangle(
                    &rect(0., 0., f32::from(VIDEO_WIDTH), f32::from(VIDEO_HEIGHT)),
                    self.ink(D2D1_COLOR_F { a, ..BG }),
                );
            }
            self.target.EndDraw(None, None)
        }
    }

    fn ink(&self, color: D2D1_COLOR_F) -> &ID2D1SolidColorBrush {
        // SAFETY: This brush belongs to the active render target.
        unsafe {
            self.brush.SetColor(&raw const color);
        }
        &self.brush
    }

    fn text(&self, label: &str, bounds: D2D_RECT_F, alpha: f32) {
        let units: Vec<_> = label.encode_utf16().collect();
        // SAFETY: The UTF-16 slice lives for the duration of DrawText.
        unsafe {
            self.target.DrawText(
                &units,
                &self.font,
                &raw const bounds,
                self.ink(D2D1_COLOR_F { a: alpha, ..WHITE }),
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn guide(&self, side: f32) {
        let x = (f32::from(VIDEO_WIDTH) - side) / 2.;
        let y = (f32::from(VIDEO_HEIGHT) - side) / 2.;
        let length = (side * 0.16).min(26.);
        let outline = round(rect(x, y, x + side, y + side), 11.);
        // SAFETY: Each axis-aligned clip encloses one corner and has a matching pop.
        unsafe {
            for left in [x - 3., x + side - length] {
                for top in [y - 3., y + side - length] {
                    let clip = rect(left, top, left + length + 3., top + length + 3.);
                    self.target
                        .PushAxisAlignedClip(&raw const clip, D2D1_ANTIALIAS_MODE_ALIASED);
                    self.target.DrawRoundedRectangle(
                        &raw const outline,
                        self.ink(D2D1_COLOR_F { a: 0.52, ..BG }),
                        5.,
                        None,
                    );
                    self.target
                        .DrawRoundedRectangle(&raw const outline, self.ink(MINT), 3., None);
                    self.target.PopAxisAlignedClip();
                }
            }
        }
    }

    fn controls(&self, overlay: Overlay) {
        if overlay.fade == 0 {
            return;
        }
        let alpha = f32::from(overlay.fade) / 255.;
        let white = D2D1_COLOR_F { a: alpha, ..WHITE };
        let y = f32::from(BUTTON_Y);
        // SAFETY: Geometry and brushes belong to this factory and target. Each
        // shape is passed by reference only for the duration of the drawing call.
        unsafe {
            if self.video.is_some() {
                self.shade.SetOpacity(alpha);
                self.target
                    .FillRectangle(&rect(0., 0., f32::from(VIDEO_WIDTH), 80.), &self.shade);
            }
            self.target.FillGeometry(
                &self.logo,
                self.ink(D2D1_COLOR_F { a: alpha, ..MINT }),
                None,
            );
            self.text("Lumekey", rect(41., 0., 107., 52.), alpha);
            for (i, cx) in BUTTON_X.into_iter().enumerate() {
                let x = f32::from(cx);
                if overlay.hover == Some(i) {
                    self.target.FillEllipse(
                        &circle(x, y, 16.),
                        self.ink(D2D1_COLOR_F {
                            a: alpha * 0.22,
                            ..WHITE
                        }),
                    );
                }
                if overlay.focus == Some(i) {
                    self.target
                        .DrawEllipse(&circle(x, y, 16.), self.ink(white), 1., None);
                }
                let line = |a, b, c, d| {
                    self.target.DrawLine(
                        point(x + a, y + b),
                        point(x + c, y + d),
                        self.ink(white),
                        1.8,
                        None,
                    );
                };
                if i == 0 {
                    let eye = D2D1_ELLIPSE {
                        point: point(x, y),
                        radiusX: 9.,
                        radiusY: 5.7,
                    };
                    self.target
                        .DrawEllipse(&raw const eye, self.ink(white), 1.6, None);
                    self.target.FillEllipse(&circle(x, y, 2.6), self.ink(white));
                    if self.video.is_some() {
                        line(-8., -8., 8., 8.);
                    }
                } else {
                    line(-6., -6., 6., 6.);
                    line(-6., 6., 6., -6.);
                }
            }
        }
    }

    fn pill(&self, status: &str, dots: Option<(u8, u8)>, complete: bool) {
        let compact = self.video.is_none();
        let y = if compact {
            f32::from(COMPACT) / 2.
        } else {
            f32::from(VIDEO_HEIGHT) - 21.
        };
        let progress = dots.filter(|&(_, total)| total <= 6 && !complete);
        let half = if complete {
            94.
        } else if dots.is_some() || compact {
            76.
        } else {
            110.
        };
        let pill = round(rect(CENTER - half, y - 15., CENTER + half, y + 15.), 15.);
        let mut offset = 0.;
        // SAFETY: All resources are owned by this surface for the current draw pass.
        unsafe {
            self.target
                .FillRoundedRectangle(&raw const pill, self.ink(D2D1_COLOR_F { a: 0.83, ..BG }));
            self.target.DrawRoundedRectangle(
                &raw const pill,
                self.ink(D2D1_COLOR_F { a: 0.19, ..WHITE }),
                1.,
                None,
            );
            if complete {
                let x = CENTER - 73.;
                self.target.DrawLine(
                    point(x - 6., y),
                    point(x - 2., y + 4.),
                    self.ink(MINT),
                    2.4,
                    None,
                );
                self.target.DrawLine(
                    point(x - 2., y + 4.),
                    point(x + 6., y - 5.),
                    self.ink(MINT),
                    2.4,
                    None,
                );
                offset = 10.;
            } else if let Some((n, total)) = progress {
                let start = CENTER - 26. - f32::from(total.saturating_sub(1)) * 5.5;
                for i in 0..total {
                    let dot = circle(start + f32::from(i) * 11., y, 3.3);
                    let fill = if i < n {
                        MINT
                    } else {
                        D2D1_COLOR_F { a: 0.3, ..WHITE }
                    };
                    self.target.FillEllipse(&raw const dot, self.ink(fill));
                }
                offset = 31.;
            }
        }
        self.text(
            status,
            rect(
                CENTER + offset - 110.,
                y - 15.,
                CENTER + offset + 110.,
                y + 15.,
            ),
            1.,
        );
    }
}
