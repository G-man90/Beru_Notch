use crate::{
    art::Art,
    color::{self, Palette, Rgb},
    desktop::PanelMode,
    downloads::Progress,
    loopback::Signal,
    media::Track,
    settings::{Config, Gesture, GlowMode, GlowStyle},
};
use std::{ffi::c_void, mem::size_of, ptr, sync::Arc};
use windows::{
    core::{w, Error, Result},
    Foundation::Numerics::Matrix3x2,
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

mod alerts;
mod face;
mod patterns;

pub use alerts::{alarm_hits, tab_hit};
pub use face::{peek_hit, SPLIT_TIME};

const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 74.0;
const PILL_INSET: f32 = 8.0;
const PILL_HEIGHT: f32 = 65.0;
const IDLE_BAR_WIDTH: f32 = 104.0;
const ACTIVE_BAR_MAX_WIDTH: f32 = 192.0;

pub fn hit_rect(bounds: RECT, scale: f64, mode: PanelMode, playing: bool, config: &Config) -> RECT {
    let (half, height) = match mode {
        PanelMode::Mini => (24.0, 4.0),
        PanelMode::Pill => (WIDTH / 2.0 - PILL_INSET, PILL_HEIGHT),
        _ if playing => (ACTIVE_BAR_MAX_WIDTH * config.spread / 2.0 + 6.0, 22.0),
        _ => (IDLE_BAR_WIDTH * config.spread / 2.0 + 6.0, 9.0),
    };
    let center = bounds.left + (bounds.right - bounds.left) / 2;
    let half = (f64::from(half) * scale).ceil() as i32;
    RECT {
        left: center - half,
        top: bounds.top,
        right: center + half,
        bottom: bounds.top + (f64::from(height) * scale).ceil() as i32,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum HudKind {
    Volume {
        muted: bool,
    },
    Brightness,
    Power {
        low: bool,
    },
    Downloaded,
    /// BERU splits in two when DuoView starts.
    Split,
}

impl HudKind {
    pub fn is_level(self) -> bool {
        matches!(self, Self::Volume { .. } | Self::Brightness)
    }

    pub fn over_fullscreen(self) -> bool {
        self.is_level() || self == Self::Power { low: true }
    }
}

#[derive(Clone, Copy)]
pub struct Hud {
    pub kind: HudKind,
    pub level: u8,
}

pub fn window() -> Result<usize> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: w!("BERU.NativeOverlay"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_win32());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!("BERU Overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            instance,
            None,
        )?;
        Ok(hwnd.0 as usize)
    }
}

unsafe extern "system" fn wnd_proc(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_CLIPBOARDUPDATE => {
            crate::clipboard::notify();
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            crate::desktop::display_changed();
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wp, lp),
    }
}

pub struct Overlay {
    hwnd: HWND,
    visible: bool,
    surface: Option<Surface>,
}

impl Overlay {
    pub fn new(window: usize) -> Self {
        Self {
            hwnd: HWND(window as *mut c_void),
            visible: false,
            surface: None,
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_HIDEWINDOW
                        | SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOACTIVATE
                        | SWP_NOZORDER
                        | SWP_ASYNCWINDOWPOS,
                );
            }
            self.visible = false;
        }
    }

    pub fn draw(&mut self, bounds: RECT, scale: f64, frame: Frame<'_>) -> Result<()> {
        let scale = scale as f32;
        let size = SIZE {
            cx: (WIDTH * scale).ceil() as i32,
            cy: (HEIGHT * scale).ceil() as i32,
        };
        if self
            .surface
            .as_ref()
            .is_none_or(|surface| surface.size != size)
        {
            self.surface = Some(Surface::new(size, scale)?);
        }
        let surface = self.surface.as_mut().unwrap();
        unsafe {
            surface.target.BeginDraw();
            surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
            if let Some((hud, opacity, elapsed)) = frame.hud {
                surface.hud(hud, elapsed, &frame);
                surface.present(self.hwnd, bounds, opacity)?;
            } else if let Some(label) = frame.ringing {
                surface.ringing(label, &frame);
                surface.present(self.hwnd, bounds, 1.0)?;
            } else if let Some(opacity) = frame.pill {
                surface.pill(frame.track, frame.signal, frame.accent());
                surface.present(self.hwnd, bounds, opacity)?;
            } else {
                // The slim bar stays lit along the edge above BERU. Taller glows go behind.
                let behind = frame.track.playing;
                if behind {
                    surface.glow(&frame);
                }
                if let Some(peek) = frame.peek {
                    surface.peek(&frame, peek);
                }
                if !behind {
                    surface.glow(&frame);
                }
                surface.tab(&frame, frame.accent())?;
                surface.present(self.hwnd, bounds, 1.0)?;
            }
            if !self.visible {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                )?;
                self.visible = true;
            }
        }
        Ok(())
    }
}

pub struct Frame<'a> {
    pub config: &'a Config,
    pub palette: &'a Palette,
    pub track: &'a Track,
    pub signal: Signal,
    pub phase: f32,
    pub pill: Option<f32>,
    /// The indicator, its opacity, and the seconds since it appeared.
    pub hud: Option<(Hud, f32, f32)>,
    /// The name of the last finished download.
    pub downloaded: &'a str,
    /// Seconds left, and whether the countdown is paused.
    pub alarm: Option<(u64, bool)>,
    pub ringing: Option<&'a str>,
    pub download: Option<&'a Progress>,
    pub peek: Option<Peek>,
    /// False when animation effects are off in Windows.
    pub moving: bool,
}

/// BERU looking out of the closed notch.
#[derive(Clone, Copy)]
pub struct Peek {
    /// How far BERU is out, from 0 to 1.
    pub out: f32,
    pub elapsed: f32,
    /// Where the eyes point.
    pub look: (f32, f32),
}

impl Frame<'_> {
    fn gesture(&self, gesture: Gesture) -> Option<f32> {
        self.config.gesture(gesture).filter(|_| self.moving)
    }

    fn accent(&self) -> Rgb {
        color::from_hex(&self.config.accent_color)
            .filter(|_| !self.config.sync_color)
            .unwrap_or_else(|| self.palette.center())
    }
}

struct Surface {
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    hud_shape: ID2D1PathGeometry,
    head_shape: ID2D1PathGeometry,
    eyes: [ID2D1PathGeometry; 2],
    brush: ID2D1SolidColorBrush,
    title: IDWriteTextFormat,
    detail: IDWriteTextFormat,
    trailing: IDWriteTextFormat,
    button: IDWriteTextFormat,
    art: Option<(Arc<Art>, ID2D1Bitmap)>,
    dc: HDC,
    dib: HBITMAP,
    previous: HGDIOBJ,
    size: SIZE,
}

impl Surface {
    fn new(size: SIZE, scale: f32) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let pixel_format = D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            };
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: pixel_format,
                usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
                dpiX: scale * 96.0,
                dpiY: scale * 96.0,
                ..Default::default()
            })?;
            let hud_shape = hud_shape(&factory)?;
            let head_shape = alerts::head_shape(&factory)?;
            let eyes = face::eye_shapes(&factory)?;
            let brush = target.CreateSolidColorBrush(&rgba([1.0; 3], 1.0), None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text_format = |size, weight| -> Result<_> {
                let text = write.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-US"),
                )?;
                text.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                text.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &write.CreateEllipsisTrimmingSign(&text)?,
                )?;
                Ok(text)
            };
            let title = text_format(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let detail = text_format(10.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let trailing = text_format(10.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            trailing.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
            let button = text_format(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            button.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            button.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(Error::from_win32());
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.cx,
                    biHeight: -size.cy,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = ptr::null_mut();
            let dib = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(dib) => dib,
                Err(error) => {
                    let _ = DeleteDC(dc);
                    return Err(error);
                }
            };
            let previous = SelectObject(dc, dib);
            let surface = Self {
                factory,
                target,
                hud_shape,
                head_shape,
                eyes,
                brush,
                title,
                detail,
                trailing,
                button,
                art: None,
                dc,
                dib,
                previous,
                size,
            };
            surface.target.BindDC(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: size.cx,
                    bottom: size.cy,
                },
            )?;
            Ok(surface)
        }
    }

    unsafe fn present(&self, hwnd: HWND, bounds: RECT, opacity: f32) -> Result<()> {
        self.target.EndDraw(None, None)?;
        let center = bounds.left + (bounds.right - bounds.left) / 2;
        let position = POINT {
            x: center - self.size.cx / 2,
            y: bounds.top,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            None,
            Some(&position),
            Some(&self.size),
            self.dc,
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
    }

    unsafe fn rounded(&self, rect: D2D_RECT_F, radius: f32, color: Rgb, alpha: f32) {
        self.brush.SetColor(&rgba(color, alpha));
        self.fill_rounded(rect, radius, &self.brush);
    }

    unsafe fn fill_rounded(&self, rect: D2D_RECT_F, radius: f32, brush: &ID2D1Brush) {
        self.target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            },
            brush,
        );
    }

    unsafe fn pill(&mut self, track: &Track, signal: Signal, color: Rgb) {
        self.rounded(
            rect(PILL_INSET, -15.0, WIDTH - PILL_INSET, PILL_HEIGHT),
            18.0,
            [0.055, 0.047, 0.061],
            0.98,
        );
        self.rounded(rect(153.0, 0.0, 187.0, 2.0), 1.0, color, 0.85);
        self.rounded(rect(20.0, 10.0, 65.0, 55.0), 7.0, color, 0.24);
        self.set_art(track.art.as_ref());
        if let Some((art, bitmap)) = &self.art {
            let src = art.width.min(art.height) as f32;
            let x = (art.width as f32 - src) / 2.0;
            let y = (art.height as f32 - src) / 2.0;
            self.target.DrawBitmap(
                bitmap,
                Some(&rect(20.0, 10.0, 65.0, 55.0)),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&rect(x, y, x + src, y + src)),
            );
        } else {
            self.rounded(rect(35.0, 24.0, 50.0, 40.0), 5.0, color, 0.82);
        }
        let title: Vec<u16> = track.title.encode_utf16().take(100).collect();
        let artist: Vec<u16> = if track.artist.is_empty() {
            "Now playing"
        } else {
            &track.artist
        }
        .encode_utf16()
        .take(100)
        .collect();
        self.brush.SetColor(&rgba([0.98, 0.93, 0.91], 1.0));
        self.target.DrawText(
            &title,
            &self.title,
            &rect(76.0, 12.0, 260.0, 34.0),
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        self.brush.SetColor(&rgba([0.72, 0.67, 0.68], 1.0));
        self.target.DrawText(
            &artist,
            &self.detail,
            &rect(76.0, 34.0, 260.0, 53.0),
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        for (index, value) in signal.bands.into_iter().enumerate() {
            let x = 269.0 + 6.0 * index as f32;
            let height = 2.0 + 12.0 * value.sqrt();
            self.rounded(
                rect(x, 32.5 - height, x + 3.0, 32.5 + height),
                1.5,
                color,
                0.75,
            );
        }
    }

    unsafe fn set_art(&mut self, art: Option<&Arc<Art>>) {
        if self
            .art
            .as_ref()
            .zip(art)
            .is_some_and(|((current, _), next)| Arc::ptr_eq(current, next))
        {
            return;
        }
        self.art = art.and_then(|art| {
            self.target
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: art.width,
                        height: art.height,
                    },
                    Some(art.bgra.as_ptr().cast()),
                    art.width * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                    },
                )
                .ok()
                .map(|bitmap| (art.clone(), bitmap))
        });
    }

    unsafe fn hud(&self, hud: Hud, elapsed: f32, frame: &Frame<'_>) {
        if hud.kind == HudKind::Split {
            return self.split(frame, elapsed);
        }
        self.brush.SetColor(&rgba([0.018, 0.015, 0.023], 0.98));
        self.target.FillGeometry(&self.hud_shape, &self.brush, None);
        let white = [0.99, 0.99, 1.0];
        match hud.kind {
            HudKind::Power { low } => return self.power_alert(low, hud.level, frame, elapsed),
            HudKind::Downloaded => return self.downloaded_alert(frame.downloaded, frame, elapsed),
            HudKind::Volume { .. } | HudKind::Brightness | HudKind::Split => {}
        }
        let track = rect(64.0, 22.0, 307.0, 29.0);
        self.rounded(track, 3.5, [0.20, 0.19, 0.21], 1.0);
        if hud.level > 0 {
            let fill = (track.right - track.left) * f32::from(hud.level.min(100)) / 100.0;
            self.rounded(
                rect(track.left, track.top, track.left + fill, track.bottom),
                3.5,
                white,
                1.0,
            );
        }
        self.brush.SetColor(&rgba(white, 1.0));
        match hud.kind {
            HudKind::Power { .. } | HudKind::Downloaded | HudKind::Split => {}
            HudKind::Brightness => {
                let center = point(43.0, 25.5);
                self.target.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: center,
                        radiusX: 4.5,
                        radiusY: 4.5,
                    },
                    &self.brush,
                    1.6,
                    None,
                );
                for step in 0..8 {
                    let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                    let (sin, cos) = angle.sin_cos();
                    self.target.DrawLine(
                        point(center.x + cos * 7.0, center.y + sin * 7.0),
                        point(center.x + cos * 9.6, center.y + sin * 9.6),
                        &self.brush,
                        1.5,
                        None,
                    );
                }
            }
            HudKind::Volume { muted } => {
                self.lines(&[
                    (34.0, 22.2),
                    (38.0, 22.2),
                    (43.0, 18.5),
                    (43.0, 32.5),
                    (38.0, 28.8),
                    (34.0, 28.8),
                    (34.0, 22.2),
                ]);
                if muted {
                    self.lines(&[(47.0, 22.5), (52.0, 28.5)]);
                    self.lines(&[(52.0, 22.5), (47.0, 28.5)]);
                } else {
                    self.lines(&[(46.0, 21.5), (48.0, 23.5), (48.0, 27.5), (46.0, 29.5)]);
                    self.lines(&[(49.0, 18.3), (52.0, 21.8), (52.0, 29.2), (49.0, 32.7)]);
                }
            }
        }
    }

    unsafe fn lines(&self, points: &[(f32, f32)]) {
        for segment in points.windows(2) {
            let [(x1, y1), (x2, y2)] = [segment[0], segment[1]];
            self.target
                .DrawLine(point(x1, y1), point(x2, y2), &self.brush, 1.6, None);
        }
    }

    unsafe fn glow(&self, frame: &Frame<'_>) {
        let config = frame.config;
        let center = WIDTH / 2.0;
        if !frame.track.playing {
            self.idle_bar(frame);
            return;
        }
        let pulse = 0.14 + (0.5 + 0.5 * (frame.phase * 2.4).sin()) * 0.26;
        let reactive = config.reactive && !frame.signal.fallback;
        let energy = if reactive {
            (frame.signal.energy * config.sensitivity).min(1.0)
        } else {
            pulse
        };
        let bands = if reactive {
            frame
                .signal
                .bands
                .map(|band| (band * config.sensitivity).clamp(0.0, 1.0))
        } else {
            std::array::from_fn(|index| {
                (pulse + (frame.phase * 2.4 + index as f32 * 0.76).sin() * 0.12).clamp(0.0, 1.0)
            })
        };
        let heights = glow_profile(config.glow_style, bands, energy, frame.phase);
        let width = if heights.is_some() {
            120.0 + energy * (ACTIVE_BAR_MAX_WIDTH - 120.0)
        } else {
            156.0
        } * config.spread;
        let left = center - width / 2.0;
        let right = center + width / 2.0;
        let colors = frame.palette.stops();
        let gradient = (colors.len() > 1)
            .then(|| self.glow_gradient(colors, left, right).ok())
            .flatten();
        self.brush.SetColor(&rgba(frame.palette.center(), 1.0));
        let brush: &ID2D1Brush = match &gradient {
            Some(gradient) => gradient,
            None => &self.brush,
        };
        let Some(heights) = heights else {
            self.track_glow(frame, brush, left, right, energy, bands, reactive);
            return;
        };
        let Ok(shape) = glow_shape(&self.factory, left, right, heights) else {
            self.idle_bar(frame);
            return;
        };
        let opacity = ((0.55 + 0.43 * energy) * config.intensity).clamp(0.0, 1.0);
        self.paint_glow(&shape, brush, opacity, config.glow_blur);
    }

    unsafe fn track_glow(
        &self,
        frame: &Frame<'_>,
        brush: &ID2D1Brush,
        left: f32,
        right: f32,
        energy: f32,
        bands: [f32; 8],
        reactive: bool,
    ) {
        let strength = frame.config.intensity.min(1.0);
        let blur = frame.config.glow_blur.min(1.0);
        let width = right - left;
        let bar = |start, y, end, height, opacity: f32| {
            let radius = height / 2.0;
            brush.SetOpacity(opacity * strength * blur * 0.13);
            self.fill_rounded(
                rect(
                    start - blur * 2.0,
                    y - blur * 2.0,
                    end + blur * 2.0,
                    y + height + blur * 2.0,
                ),
                radius + blur * 2.0,
                brush,
            );
            brush.SetOpacity(opacity * strength);
            self.fill_rounded(rect(start, y, end, y + height), radius, brush);
        };
        match frame.config.glow_style {
            GlowStyle::LevelMeter => {
                bar(left, -1.0, right, 5.5, 0.28);
                bar(left, -1.0, left + width * (0.05 + energy * 0.95), 5.5, 1.0);
            }
            GlowStyle::FrequencyLanes => {
                bar(left, -1.0, right, 12.0, 0.18);
                let peak = |group: &[f32]| group.iter().copied().fold(0.0, f32::max);
                for (index, amount) in [peak(&bands[..2]), peak(&bands[2..5]), peak(&bands[5..])]
                    .into_iter()
                    .enumerate()
                {
                    let half = width * (0.05 + amount * 0.9) / 2.0;
                    let center = (left + right) / 2.0;
                    bar(
                        center - half,
                        index as f32 * 3.5,
                        center + half,
                        2.2,
                        1.0 - index as f32 * 0.15,
                    );
                }
            }
            GlowStyle::Oscilloscope => {
                bar(left, -1.0, right, 2.5, 0.38);
                let points: [D2D_POINT_2F; 32] = std::array::from_fn(|index| {
                    let t = index as f32 / 31.0;
                    let sample = if reactive {
                        frame.signal.waveform[index] * frame.config.sensitivity * 2.4
                    } else {
                        (t * 19.0 - frame.phase * 9.0).sin() * energy
                    };
                    let envelope = (t * std::f32::consts::PI).sin();
                    point(
                        left + width * t,
                        7.0 - sample.clamp(-1.0, 1.0) * envelope * 6.0,
                    )
                });
                if let Ok(trace) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = trace.Open() {
                        sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLines(&points[1..]);
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        if sink.Close().is_ok() {
                            brush.SetOpacity(strength * blur * 0.22);
                            self.target
                                .DrawGeometry(&trace, brush, 2.5 + 3.0 * blur, None);
                            brush.SetOpacity(strength);
                            self.target.DrawGeometry(&trace, brush, 1.4, None);
                        }
                    }
                }
            }
            _ => self.pattern_glow(frame, brush, left, right, energy, bands),
        }
        brush.SetOpacity(1.0);
    }

    unsafe fn glow_gradient(
        &self,
        colors: &[Rgb],
        left: f32,
        right: f32,
    ) -> Result<ID2D1LinearGradientBrush> {
        let stops: Vec<_> = colors
            .iter()
            .enumerate()
            .map(|(index, color)| D2D1_GRADIENT_STOP {
                position: index as f32 / (colors.len() - 1) as f32,
                color: rgba(*color, 1.0),
            })
            .collect();
        let stops = self.target.CreateGradientStopCollection(
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        self.target.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: point(left, 0.0),
                endPoint: point(right, 0.0),
            },
            None,
            &stops,
        )
    }

    unsafe fn paint_glow(
        &self,
        shape: &ID2D1PathGeometry,
        brush: &ID2D1Brush,
        opacity: f32,
        blur: f32,
    ) {
        if blur > 0.0 {
            for (width, strength) in [(13.0, 0.045), (9.0, 0.07), (5.5, 0.10), (3.0, 0.15)] {
                brush.SetOpacity(opacity * strength * blur.min(1.0));
                self.target.DrawGeometry(shape, brush, width * blur, None);
            }
        }
        brush.SetOpacity(opacity);
        self.target.FillGeometry(shape, brush, None);
        brush.SetOpacity(1.0);
    }

    unsafe fn idle_bar(&self, frame: &Frame<'_>) {
        let config = frame.config;
        let center = WIDTH / 2.0;
        let half = IDLE_BAR_WIDTH * config.spread / 2.0;
        let color = frame.palette.center();
        let opacity = (0.7 * config.intensity).min(1.0);
        let halo = config.glow_blur.min(1.0);
        if halo > 0.0 {
            for (spread, alpha) in [(4.0, 0.08), (2.5, 0.12), (1.0, 0.17)] {
                let edge = halo * spread;
                self.rounded(
                    rect(
                        center - half - edge,
                        -edge,
                        center + half + edge,
                        2.5 + edge,
                    ),
                    1.25 + edge,
                    color,
                    opacity * alpha * halo,
                );
            }
        }
        self.rounded(
            rect(center - half, 0.0, center + half, 2.5),
            1.25,
            color,
            opacity,
        );
    }
}

fn glow_profile(style: GlowStyle, bands: [f32; 8], energy: f32, phase: f32) -> Option<[f32; 9]> {
    use std::f32::consts::{PI, TAU};

    if !matches!(
        style,
        GlowStyle::Single
            | GlowStyle::Mirrored
            | GlowStyle::Spectrum
            | GlowStyle::Wave
            | GlowStyle::Pulse
            | GlowStyle::Sweep
    ) {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let x = i as f32 / 8.0;
        let envelope = (PI * x).sin().max(0.0);
        let band = bands[i.min(7)];
        match style {
            GlowStyle::Single => 2.7 + energy * 2.8,
            GlowStyle::Mirrored => {
                let band = bands[(i.abs_diff(4) * 2).min(7)];
                2.4 + band * (3.0 + 5.0 * envelope)
            }
            GlowStyle::Spectrum => 2.3 + band * 7.8,
            GlowStyle::Wave => {
                2.5 + (0.5 + 0.5 * (x * TAU * 1.6 - phase * 3.8).sin()) * (2.0 + band * 6.0)
            }
            GlowStyle::Pulse => 2.3 + envelope.powi(2) * (2.0 + bands[0].max(bands[1]) * 8.0),
            GlowStyle::Sweep => {
                let crest = 0.5 + 0.48 * (phase * 2.8).sin();
                2.2 + (-22.0 * (x - crest).powi(2)).exp() * (2.0 + energy * 8.0)
            }
            _ => unreachable!("Track styles have their own renderer"),
        }
    }))
}

unsafe fn glow_shape(
    factory: &ID2D1Factory,
    left: f32,
    right: f32,
    heights: [f32; 9],
) -> Result<ID2D1PathGeometry> {
    let shape = factory.CreatePathGeometry()?;
    let sink = shape.Open()?;
    let radius = 1.5;
    let spacing = (right - left - 2.0 * radius) / (heights.len() - 1) as f32;
    let sample_x = |i| left + radius + i as f32 * spacing;
    let last = heights.len() - 1;
    sink.BeginFigure(point(left, -1.0), D2D1_FIGURE_BEGIN_FILLED);
    sink.AddLine(point(right, -1.0));
    sink.AddLine(point(right, heights[last] - radius));
    sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
        point1: point(right, heights[last]),
        point2: point(sample_x(last), heights[last]),
    });
    for i in (1..heights.len()).rev() {
        let x = sample_x(i);
        let next = sample_x(i - 1);
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: point(x - spacing / 3.0, heights[i]),
            point2: point(next + spacing / 3.0, heights[i - 1]),
            point3: point(next, heights[i - 1]),
        });
    }
    sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
        point1: point(left, heights[0]),
        point2: point(left, heights[0] - radius),
    });
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    Ok(shape)
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
        }
    }
}

unsafe fn hud_shape(factory: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    let shape = factory.CreatePathGeometry()?;
    let sink = shape.Open()?;
    let curve = |a, b, end| {
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: a,
            point2: b,
            point3: end,
        })
    };
    sink.BeginFigure(point(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
    sink.AddLine(point(WIDTH, 0.0));
    curve(point(329.0, 0.0), point(326.0, 7.0), point(326.0, 15.0));
    sink.AddLine(point(326.0, 34.0));
    curve(point(326.0, 42.0), point(320.0, 48.0), point(310.0, 48.0));
    sink.AddLine(point(30.0, 48.0));
    curve(point(20.0, 48.0), point(14.0, 42.0), point(14.0, 34.0));
    sink.AddLine(point(14.0, 15.0));
    curve(point(14.0, 7.0), point(11.0, 0.0), point(0.0, 0.0));
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    Ok(shape)
}

fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn rgba([r, g, b]: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactive_styles_keep_a_connected_core_with_a_gradient() {
        let surface = Surface::new(SIZE { cx: 340, cy: 74 }, 1.0).unwrap();
        let track = Track {
            playing: true,
            ..Track::default()
        };
        let signal = Signal {
            energy: 0.8,
            bands: [0.9, 0.3, 0.8, 0.0, 0.7, 0.3, 0.5, 0.0],
            ..Signal::default()
        };
        let mut palette = Palette::default();
        for glow_style in [
            GlowStyle::Single,
            GlowStyle::Mirrored,
            GlowStyle::Spectrum,
            GlowStyle::Wave,
            GlowStyle::Pulse,
            GlowStyle::Sweep,
        ] {
            let config = Config {
                glow_mode: crate::settings::GlowMode::Gradient,
                glow_style,
                glow_blur: 0.0,
                gradient: vec!["#ff0000".into(), "#0000ff".into()],
                ..Config::default()
            };
            palette.update(&config, None, signal);
            unsafe {
                surface.target.BeginDraw();
                surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
                surface.glow(&Frame {
                    config: &config,
                    palette: &palette,
                    track: &track,
                    signal,
                    phase: 0.7,
                    pill: None,
                    hud: None,
                    downloaded: "",
                    alarm: None,
                    ringing: None,
                    download: None,
                    peek: None,
                    moving: true,
                });
                surface.target.EndDraw(None, None).unwrap();

                let mut bitmap = DIBSECTION::default();
                let bytes = size_of::<DIBSECTION>() as i32;
                assert_eq!(
                    GetObjectW(surface.dib, bytes, Some(ptr::from_mut(&mut bitmap).cast())),
                    bytes
                );
                let bits = bitmap.dsBm.bmBits.cast::<u8>();
                assert!(!bits.is_null());
                let pixel = |x: usize| bits.add(bitmap.dsBm.bmWidthBytes as usize + x * 4);
                assert!((105..235).all(|x| *pixel(x).add(3) > 100));
                assert!(*pixel(110).add(2) > *pixel(110));
                assert!(*pixel(230) > *pixel(230).add(2));
            }
        }
    }

    #[test]
    fn visualizers_respond_to_level_bands_and_waveform_independently() {
        let surface = Surface::new(SIZE { cx: 340, cy: 74 }, 1.0).unwrap();
        let track = Track {
            playing: true,
            ..Track::default()
        };
        let mut bitmap = DIBSECTION::default();
        let bytes = size_of::<DIBSECTION>() as i32;
        unsafe {
            assert_eq!(
                GetObjectW(surface.dib, bytes, Some(ptr::from_mut(&mut bitmap).cast())),
                bytes
            );
        }
        let bits = bitmap.dsBm.bmBits.cast::<u8>();
        assert!(!bits.is_null());
        let alpha = |x: usize, y: usize| unsafe {
            *bits.add(y * bitmap.dsBm.bmWidthBytes as usize + x * 4 + 3)
        };
        let draw = |glow_style, signal| {
            let config = Config {
                glow_style,
                glow_blur: 0.0,
                ..Config::default()
            };
            unsafe {
                surface.target.BeginDraw();
                surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
                surface.glow(&Frame {
                    config: &config,
                    palette: &Palette::default(),
                    track: &track,
                    signal,
                    phase: 0.0,
                    pill: None,
                    hud: None,
                    downloaded: "",
                    alarm: None,
                    ringing: None,
                    download: None,
                    peek: None,
                    moving: true,
                });
                surface.target.EndDraw(None, None).unwrap();
            }
        };

        draw(
            GlowStyle::LevelMeter,
            Signal {
                energy: 0.2,
                ..Signal::default()
            },
        );
        assert!(alpha(105, 2) > 180 && alpha(180, 2) < 85);
        draw(
            GlowStyle::LevelMeter,
            Signal {
                energy: 0.8,
                ..Signal::default()
            },
        );
        assert!(alpha(180, 2) > 180);

        draw(
            GlowStyle::FrequencyLanes,
            Signal {
                bands: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                ..Signal::default()
            },
        );
        assert!(alpha(128, 1) > 180 && alpha(128, 8) < 85);
        draw(
            GlowStyle::FrequencyLanes,
            Signal {
                bands: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                ..Signal::default()
            },
        );
        assert!(alpha(128, 1) < 85 && alpha(128, 8) > 120);

        draw(
            GlowStyle::Oscilloscope,
            Signal {
                waveform: [0.4; 32],
                ..Signal::default()
            },
        );
        assert!((1..4).any(|y| alpha(170, y) > 120));
        draw(
            GlowStyle::Oscilloscope,
            Signal {
                waveform: [-0.4; 32],
                ..Signal::default()
            },
        );
        assert!((11..14).any(|y| alpha(170, y) > 120));
    }

    #[test]
    fn pattern_styles_stay_visible_when_quiet_and_grow_with_the_music() {
        const SCALE: usize = 4;
        let size = SIZE {
            cx: 340 * SCALE as i32,
            cy: 74 * SCALE as i32,
        };
        let surface = Surface::new(size, SCALE as f32).unwrap();
        let track = Track {
            playing: true,
            ..Track::default()
        };
        for glow_style in [
            GlowStyle::Equalizer,
            GlowStyle::LedBlocks,
            GlowStyle::Beads,
            GlowStyle::Helix,
            GlowStyle::Comet,
            GlowStyle::Ripple,
            GlowStyle::Aurora,
            GlowStyle::Sparks,
        ] {
            let config = Config {
                glow_style,
                ..Config::default()
            };
            let light = |loudness: f32| unsafe {
                surface.target.BeginDraw();
                surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
                surface.glow(&Frame {
                    config: &config,
                    palette: &Palette::default(),
                    track: &track,
                    signal: Signal {
                        energy: loudness,
                        bands: [loudness; 8],
                        ..Signal::default()
                    },
                    phase: 1.3,
                    pill: None,
                    hud: None,
                    downloaded: "",
                    alarm: None,
                    ringing: None,
                    download: None,
                    peek: None,
                    moving: true,
                });
                surface.target.EndDraw(None, None).unwrap();
                let mut bitmap = DIBSECTION::default();
                let bytes = size_of::<DIBSECTION>() as i32;
                GetObjectW(surface.dib, bytes, Some(ptr::from_mut(&mut bitmap).cast()));
                let pixels = std::slice::from_raw_parts(
                    bitmap.dsBm.bmBits.cast::<u8>(),
                    bitmap.dsBm.bmWidthBytes as usize * size.cy as usize,
                );
                let row = bitmap.dsBm.bmWidthBytes as usize;
                assert!(pixels[row * 24 * SCALE..].iter().all(|&value| value == 0));
                pixels
                    .chunks_exact(4)
                    .map(|pixel| u64::from(pixel[3]))
                    .sum::<u64>()
            };
            let (quiet, loud) = (light(0.0), light(0.9));
            assert!(quiet > 0 && loud > quiet * 11 / 10);
        }
    }

    #[test]
    fn track_pill_accepts_clicks_on_the_cover_and_title_row() {
        let bounds = RECT {
            left: 0,
            top: 0,
            right: 1500,
            bottom: 900,
        };
        let pill = hit_rect(bounds, 1.25, PanelMode::Pill, true, &Config::default());
        assert!(crate::input::contains(pill, POINT { x: 580, y: 50 }));
        let idle = hit_rect(bounds, 1.25, PanelMode::Idle, false, &Config::default());
        assert!(crate::input::contains(idle, POINT { x: 750, y: 2 }));
        assert!(!crate::input::contains(idle, POINT { x: 750, y: 50 }));
    }

    #[test]
    fn paused_spectrum_renders_one_bar_and_a_shallow_halo() {
        let surface = Surface::new(SIZE { cx: 340, cy: 74 }, 1.0).unwrap();
        let config = Config {
            glow_style: GlowStyle::Spectrum,
            ..Config::default()
        };
        let track = Track::default();
        let frame = Frame {
            config: &config,
            palette: &Palette::default(),
            track: &track,
            signal: Signal::default(),
            phase: 0.0,
            pill: None,
            hud: None,
            downloaded: "",
            alarm: None,
            ringing: None,
            download: None,
            peek: None,
            moving: true,
        };
        unsafe {
            surface.target.BeginDraw();
            surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
            surface.glow(&frame);
            surface.target.EndDraw(None, None).unwrap();

            let mut bitmap = DIBSECTION::default();
            let bytes = size_of::<DIBSECTION>() as i32;
            assert_eq!(
                GetObjectW(surface.dib, bytes, Some(ptr::from_mut(&mut bitmap).cast())),
                bytes
            );
            let bits = bitmap.dsBm.bmBits.cast::<u8>();
            assert!(!bits.is_null());
            let alpha =
                |x: usize, y: usize| *bits.add(y * bitmap.dsBm.bmWidthBytes as usize + x * 4 + 3);
            assert!((125..215).all(|x| alpha(x, 1) > 90));
            assert!((1..90).contains(&alpha(170, 4)));
            assert!((0..340).all(|x| alpha(x, 8) == 0));
        }
    }

    #[test]
    fn level_indicators_render_to_a_direct2d_surface() {
        let surface = Surface::new(SIZE { cx: 340, cy: 74 }, 1.0).unwrap();
        let frame = Frame {
            config: &Config::default(),
            palette: &Palette::default(),
            track: &Track::default(),
            signal: Signal::default(),
            phase: 0.0,
            pill: None,
            hud: None,
            downloaded: "setup.exe",
            alarm: None,
            ringing: None,
            download: None,
            peek: None,
            moving: true,
        };
        for kind in [
            HudKind::Brightness,
            HudKind::Volume { muted: false },
            HudKind::Volume { muted: true },
            HudKind::Power { low: false },
            HudKind::Power { low: true },
            HudKind::Downloaded,
            HudKind::Split,
        ] {
            unsafe {
                surface.target.BeginDraw();
                surface.target.Clear(Some(&rgba([0.0; 3], 0.0)));
                surface.hud(Hud { kind, level: 65 }, 0.5, &frame);
                surface.target.EndDraw(None, None).unwrap();
            }
        }
    }
}
