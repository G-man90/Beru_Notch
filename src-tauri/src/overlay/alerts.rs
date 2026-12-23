use super::*;
use crate::downloads::amount;

const TAB_HEIGHT: f32 = 28.0;
const MUTED: Rgb = [0.74, 0.70, 0.75];
const WHITE: Rgb = [0.99, 0.99, 1.0];
const BLACK: Rgb = [0.018, 0.015, 0.023];
const GREEN: Rgb = [0.333, 0.788, 0.533];
const RED: Rgb = [1.0, 0.43, 0.43];

const SNOOZE: (f32, f32) = (164.0, 256.0);
const STOP: (f32, f32) = (262.0, 318.0);
const BUTTONS: (f32, f32) = (16.5, 48.5);

/// The width of the tab under the screen edge, if there is anything to put in it.
pub(super) fn tab_width(alarm: bool, download: bool) -> Option<f32> {
    match (alarm, download) {
        (false, false) => None,
        (true, false) => Some(112.0),
        (false, true) => Some(256.0),
        (true, true) => Some(324.0),
    }
}

pub fn tab_hit(bounds: RECT, scale: f64, alarm: bool, download: bool) -> Option<RECT> {
    let half = tab_width(alarm, download)? / 2.0;
    let middle = WIDTH / 2.0;
    Some(on_screen(
        bounds,
        scale,
        (middle - half, middle + half),
        (0.0, TAB_HEIGHT),
    ))
}

/// Screen areas of the ringing alarm: the whole alert, Snooze, and Stop.
pub fn alarm_hits(bounds: RECT, scale: f64) -> [RECT; 3] {
    [
        on_screen(
            bounds,
            scale,
            (PILL_INSET, WIDTH - PILL_INSET),
            (0.0, PILL_HEIGHT),
        ),
        on_screen(bounds, scale, SNOOZE, BUTTONS),
        on_screen(bounds, scale, STOP, BUTTONS),
    ]
}

fn on_screen(bounds: RECT, scale: f64, x: (f32, f32), y: (f32, f32)) -> RECT {
    let center = bounds.left + (bounds.right - bounds.left) / 2;
    let pixels = |length: f32| (f64::from(length) * scale).round() as i32;
    RECT {
        left: center + pixels(x.0 - WIDTH / 2.0),
        top: bounds.top + pixels(y.0),
        right: center + pixels(x.1 - WIDTH / 2.0),
        bottom: bounds.top + pixels(y.1),
    }
}

pub(super) fn countdown(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// BERU's head, drawn from the same outline as the logo.
pub(super) unsafe fn head_shape(factory: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    let shape = factory.CreatePathGeometry()?;
    let sink = shape.Open()?;
    sink.BeginFigure(point(13.0, 30.0), D2D1_FIGURE_BEGIN_FILLED);
    for (x, y) in [
        (20.0, 32.0),
        (22.0, 13.0),
        (30.0, 24.0),
        (34.0, 24.0),
        (42.0, 13.0),
        (44.0, 32.0),
        (51.0, 30.0),
        (49.0, 42.0),
    ] {
        sink.AddLine(point(x, y));
    }
    for (control, end) in [((44.0, 52.0), (32.0, 53.0)), ((20.0, 52.0), (15.0, 42.0))] {
        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
            point1: point(control.0, control.1),
            point2: point(end.0, end.1),
        });
    }
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    Ok(shape)
}

impl Surface {
    pub(super) unsafe fn text(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        area: D2D_RECT_F,
        color: Rgb,
    ) {
        let text: Vec<u16> = text.encode_utf16().take(160).collect();
        self.brush.SetColor(&rgba(color, 1.0));
        self.target.DrawText(
            &text,
            format,
            &area,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn message(&self, title: &str, detail: &str, right: f32) {
        self.text(title, &self.title, rect(64.0, 5.0, right, 25.0), WHITE);
        self.text(detail, &self.detail, rect(64.0, 25.0, right, 42.0), MUTED);
    }

    pub(super) unsafe fn downloaded_alert(&self, name: &str) {
        self.brush.SetColor(&rgba(GREEN, 1.0));
        self.target.DrawEllipse(
            &D2D1_ELLIPSE {
                point: point(43.0, 24.0),
                radiusX: 9.5,
                radiusY: 9.5,
            },
            &self.brush,
            1.6,
            None,
        );
        self.lines(&[(38.8, 24.2), (41.8, 27.2), (47.4, 20.8)]);
        self.message("Download finished", name, 310.0);
    }

    /// `elapsed` is the time in seconds since the alert appeared.
    pub(super) unsafe fn power_alert(&self, low: bool, level: u8, elapsed: f32) {
        let settle = (-3.2 * elapsed).exp();
        // BERU hops when power arrives and slumps when it runs out.
        let offset = if low {
            2.5 * (1.0 - settle)
        } else {
            -7.0 * (elapsed * 9.0).sin().abs() * settle
        };
        self.head(offset, low, elapsed);

        let (title, detail, color) = if low {
            ("Battery low", format!("{level}% left. Plug in soon."), RED)
        } else {
            ("Plugged in", format!("{level}% charged"), GREEN)
        };
        self.message(title, &detail, 258.0);

        let body = rect(264.0, 15.0, 302.0, 34.0);
        self.brush.SetColor(&rgba(WHITE, 0.55));
        self.target.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: body,
                radiusX: 5.5,
                radiusY: 5.5,
            },
            &self.brush,
            1.4,
            None,
        );
        self.rounded(rect(304.0, 21.0, 306.5, 28.0), 1.2, WHITE, 0.55);
        let rise = 1.0 - (1.0 - (elapsed / 0.9).min(1.0)).powi(3);
        let fill = f32::from(level.min(100)) / 100.0 * if low { 1.0 } else { rise };
        let alpha = if low {
            0.65 + 0.35 * (elapsed * 5.0).cos()
        } else {
            1.0
        };
        let left = body.left + 3.0;
        let width = (body.right - 3.0 - left) * fill;
        self.rounded(
            rect(left, 18.0, left + width.max(3.0), 31.0),
            3.0_f32.min(width.max(3.0) / 2.0),
            color,
            alpha,
        );
        if !low {
            let x = 283.0;
            self.brush.SetColor(&rgba(WHITE, rise));
            self.lines(&[
                (x + 1.5, 18.5),
                (x - 3.0, 25.2),
                (x + 3.0, 24.2),
                (x - 1.5, 30.8),
            ]);
        }
    }

    unsafe fn head(&self, offset: f32, sleepy: bool, elapsed: f32) {
        let scale = 0.66;
        self.target.SetTransform(&Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: 41.0 - 32.0 * scale,
            M32: 24.5 - 33.0 * scale + offset,
        });
        self.brush.SetColor(&rgba([0.594, 0.333, 0.914], 1.0));
        self.target
            .FillGeometry(&self.head_shape, &self.brush, None);
        // One blink shortly after BERU appears.
        let blink = ((elapsed - 1.6).abs() / 0.09).min(1.0);
        let open = if sleepy { 0.3 } else { blink.max(0.12) };
        self.brush.SetColor(&rgba([0.984, 0.96, 1.0], 1.0));
        for (x, tilt) in [(24.0, 1.0), (40.0, -1.0)] {
            for step in 0..9 {
                let across = step as f32 - 4.0;
                let height = (5.2 - across.abs() * 0.55) * open;
                let y = 39.0 + across * 0.32 * tilt;
                self.target.DrawLine(
                    point(x + across * 1.15, y - height / 2.0),
                    point(x + across * 1.15, y + height / 2.0 + 0.4),
                    &self.brush,
                    1.4,
                    None,
                );
            }
        }
        self.target.SetTransform(&Matrix3x2::identity());
    }

    pub(super) unsafe fn ringing(&self, label: &str, phase: f32, accent: Rgb) {
        self.rounded(
            rect(PILL_INSET, -24.0, WIDTH - PILL_INSET, PILL_HEIGHT),
            24.0,
            BLACK,
            0.99,
        );
        let beat = phase % 1.1;
        let swing = if beat < 0.6 {
            (beat / 0.6 * std::f32::consts::TAU * 2.0).sin() * 0.26
        } else {
            0.0
        };
        let (sin, cos) = swing.sin_cos();
        let (x, y) = (35.0, 24.0);
        let bell = |points: &[(f32, f32)]| -> Vec<(f32, f32)> {
            points
                .iter()
                .map(|(px, py)| (x + px * cos - py * sin, y + px * sin + py * cos))
                .collect()
        };
        self.brush.SetColor(&rgba(accent, 1.0));
        self.lines(&bell(&[
            (0.0, 0.0),
            (3.8, 1.4),
            (6.0, 5.0),
            (6.0, 10.5),
            (7.8, 13.5),
            (-7.8, 13.5),
            (-6.0, 10.5),
            (-6.0, 5.0),
            (-3.8, 1.4),
            (0.0, 0.0),
        ]));
        self.lines(&bell(&[(0.0, 0.0), (0.0, -2.2)]));
        self.lines(&bell(&[(-2.0, 16.6), (2.0, 16.6)]));
        self.text(
            "Time's up",
            &self.title,
            rect(54.0, 13.0, 160.0, 33.0),
            WHITE,
        );
        self.text(label, &self.detail, rect(54.0, 33.0, 158.0, 50.0), MUTED);
        for (span, name, fill, alpha, ink) in [
            (SNOOZE, "Snooze 5 min", WHITE, 0.15, WHITE),
            (STOP, "Stop", WHITE, 1.0, [0.08, 0.06, 0.10]),
        ] {
            let area = rect(span.0, BUTTONS.0, span.1, BUTTONS.1);
            self.rounded(area, 11.0, fill, alpha);
            self.text(name, &self.button, area, ink);
        }
    }

    /// The countdown and download shown while BERU is closed.
    pub(super) unsafe fn tab(&self, frame: &Frame<'_>, accent: Rgb) -> Result<()> {
        let Some(width) = tab_width(frame.alarm.is_some(), frame.download.is_some()) else {
            return Ok(());
        };
        let mut left = (WIDTH - width) / 2.0;
        let right = left + width;
        self.rounded(rect(left, -13.0, right, TAB_HEIGHT), 13.0, BLACK, 0.98);
        if let Some((seconds, paused)) = frame.alarm {
            let x = left + 20.0;
            self.brush.SetColor(&rgba(accent, 1.0));
            if paused {
                self.lines(&[(x - 2.5, 9.5), (x - 2.5, 18.5)]);
                self.lines(&[(x + 2.5, 9.5), (x + 2.5, 18.5)]);
            } else {
                self.target.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: point(x, 15.0),
                        radiusX: 5.5,
                        radiusY: 5.5,
                    },
                    &self.brush,
                    1.5,
                    None,
                );
                self.lines(&[(x - 2.0, 7.2), (x + 2.0, 7.2)]);
                self.lines(&[(x, 11.8), (x, 15.0), (x + 2.2, 16.4)]);
            }
            let end = if frame.download.is_some() {
                left + 88.0
            } else {
                right - 8.0
            };
            self.text(
                &countdown(seconds),
                &self.title,
                rect(x + 12.0, 3.5, end, 25.0),
                if paused { MUTED } else { WHITE },
            );
            left += 78.0;
        }
        if let Some(download) = frame.download {
            self.speeds(&download.history, left + 13.0, right - 13.0, accent)?;
            let x = left + 18.0;
            self.brush.SetColor(&rgba(accent, 1.0));
            self.lines(&[(x, 7.0), (x, 16.0)]);
            self.lines(&[(x - 3.6, 12.4), (x, 16.0), (x + 3.6, 12.4)]);
            self.lines(&[(x - 4.6, 19.5), (x + 4.6, 19.5)]);
            let amounts = format!(
                "{} · {}/s",
                amount(download.received),
                amount(download.speed)
            );
            self.text(
                &download.name,
                &self.detail,
                rect(x + 11.0, 6.5, right - 119.0, 22.0),
                WHITE,
            );
            self.text(
                &amounts,
                &self.trailing,
                rect(right - 116.0, 6.5, right - 13.0, 22.0),
                MUTED,
            );
        }
        Ok(())
    }

    /// Recent download speed as a soft graph behind the text.
    unsafe fn speeds(&self, history: &[f32], left: f32, right: f32, color: Rgb) -> Result<()> {
        let peak = history.iter().copied().fold(0.0, f32::max);
        if history.len() < 2 || peak <= 0.0 {
            return Ok(());
        }
        let shape = self.factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(point(left, TAB_HEIGHT), D2D1_FIGURE_BEGIN_FILLED);
        let step = (right - left) / (history.len() - 1) as f32;
        for (index, speed) in history.iter().enumerate() {
            let y = TAB_HEIGHT - 2.0 - speed / peak * 15.0;
            sink.AddLine(point(left + index as f32 * step, y));
        }
        sink.AddLine(point(right, TAB_HEIGHT));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        self.brush.SetColor(&rgba(color, 0.26));
        self.target.FillGeometry(&shape, &self.brush, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_adds_hours_only_when_needed() {
        assert_eq!(countdown(5), "0:05");
        assert_eq!(countdown(1_800), "30:00");
        assert_eq!(countdown(3_600), "1:00:00");
    }

    #[test]
    fn alarm_buttons_sit_apart_inside_the_alert() {
        let bounds = RECT {
            left: 0,
            top: 0,
            right: 1_920,
            bottom: 1_080,
        };
        for scale in [1.0, 1.25, 1.5] {
            let [alert, snooze, stop] = alarm_hits(bounds, scale);
            assert!(alert.left < snooze.left && snooze.right < stop.left);
            assert!(stop.right < alert.right && stop.bottom < alert.bottom);
        }
    }

    #[test]
    fn closed_notch_states_render() {
        let config = Config::default();
        let palette = Palette::default();
        let track = Track::default();
        let download = Progress {
            name: "a-long-installer-name-for-windows-x64.exe".into(),
            received: 44_040_192,
            speed: 3_250_586,
            history: (0..30).map(|x| 2.0 + (x as f32 * 0.5).sin()).collect(),
        };
        let surface = Surface::new(SIZE { cx: 1020, cy: 222 }, 3.0).unwrap();
        let mut frame = Frame {
            config: &config,
            palette: &palette,
            track: &track,
            signal: Signal::default(),
            phase: 0.1,
            pill: None,
            hud: None,
            downloaded: "",
            alarm: None,
            ringing: None,
            download: None,
        };
        unsafe {
            let shot = |draw: &dyn Fn()| {
                surface.target.BeginDraw();
                surface.target.Clear(Some(&rgba([0.35, 0.45, 0.5], 1.0)));
                draw();
                surface.target.EndDraw(None, None).unwrap();
            };
            let accent = [1.0, 0.584, 0.412];
            frame.alarm = Some((754, false));
            shot(&|| surface.tab(&frame, accent).unwrap());
            frame.download = Some(&download);
            frame.alarm = Some((4_354, true));
            shot(&|| surface.tab(&frame, accent).unwrap());
            frame.alarm = None;
            shot(&|| surface.tab(&frame, accent).unwrap());
            shot(&|| surface.ringing("30 min alarm", 0.08, accent));
            for (low, level, time) in [(false, 84, 0.12), (false, 84, 1.2), (true, 12, 1.2)] {
                let kind = HudKind::Power { low };
                shot(&|| surface.hud(Hud { kind, level }, time, ""));
            }
            let kind = HudKind::Downloaded;
            shot(&|| surface.hud(Hud { kind, level: 0 }, 1.0, &download.name));
        }
    }
}
