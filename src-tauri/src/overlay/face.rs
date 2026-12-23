//! BERU's face in the closed notch. The open panel has its own copy of these moves in gestures.ts.
use super::*;
use crate::settings::IconStyle;
use std::f32::consts::PI;

const PEEK: (f32, f32) = (190.0, 40.0);

/// How far the head moves, turns and stretches, and how open each eye is.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub x: f32,
    pub y: f32,
    pub turn: f32,
    pub wide: f32,
    pub tall: f32,
    pub eyes: f32,
    pub look: (f32, f32),
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            turn: 0.0,
            wide: 1.0,
            tall: 1.0,
            eyes: 1.0,
            look: (0.0, 0.0),
        }
    }
}

fn pulse(t: f32, start: f32, end: f32) -> f32 {
    if (start..=end).contains(&t) {
        ((t - start) / (end - start) * PI).sin()
    } else {
        0.0
    }
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Pose {
    /// Closes the eyes for a moment at `at` seconds.
    pub fn blink(&mut self, elapsed: f32, at: f32) {
        self.eyes *= 1.0 - pulse(elapsed, at, at + 0.17) * 0.94;
    }

    /// Two small hops.
    pub fn hop(&mut self, elapsed: f32, amount: f32) {
        let t = elapsed / 0.95;
        let hop = pulse(t, 0.02, 0.42) + pulse(t, 0.48, 0.8) * 0.6;
        let land = pulse(t, 0.4, 0.5) + pulse(t, 0.78, 0.92) * 0.6;
        self.y -= hop * 7.0 * amount;
        self.tall += (hop * 0.07 - land * 0.16) * amount;
        self.wide += (land * 0.12 - hop * 0.04) * amount;
        self.eyes *= 1.0 - hop * 0.55;
    }

    /// Droops for as long as the alert stays.
    pub fn tire(&mut self, elapsed: f32, amount: f32) {
        let droop = smooth(elapsed / 0.7);
        self.y += droop * 2.6 * amount;
        self.turn -= droop * 6.0 * amount;
        self.tall -= droop * 0.07 * amount;
        self.eyes *= 1.0 - droop * (0.55 + 0.3 * pulse(elapsed % 2.4, 1.3, 2.1));
    }

    /// Shakes in bursts, with wide eyes in between.
    pub fn shake(&mut self, phase: f32, amount: f32) {
        let t = phase % 1.3;
        let strength = (t * 14.0).min(1.0) * (1.0 - smooth((t - 0.7) / 0.25));
        self.turn += (t * 41.0).sin() * 11.0 * strength * amount;
        self.x += (t * 41.0 + 1.0).sin() * 1.6 * strength * amount;
        self.eyes *= 1.12 + 0.1 * strength;
    }
}

pub fn peek_hit(bounds: RECT, scale: f64) -> RECT {
    let middle = WIDTH / 2.0;
    alerts::on_screen(
        bounds,
        scale,
        (middle - PEEK.0 / 2.0, middle + PEEK.0 / 2.0),
        (0.0, PEEK.1),
    )
}

/// Applies `first`, then `then`.
fn after(first: Matrix3x2, then: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: first.M11 * then.M11 + first.M12 * then.M21,
        M12: first.M11 * then.M12 + first.M12 * then.M22,
        M21: first.M21 * then.M11 + first.M22 * then.M21,
        M22: first.M21 * then.M12 + first.M22 * then.M22,
        M31: first.M31 * then.M11 + first.M32 * then.M21 + then.M31,
        M32: first.M31 * then.M12 + first.M32 * then.M22 + then.M32,
    }
}

fn shift(x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 {
        M31: x,
        M32: y,
        ..Matrix3x2::identity()
    }
}

fn stretch(x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: x,
        M22: y,
        ..Matrix3x2::identity()
    }
}

fn turn(degrees: f32) -> Matrix3x2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Matrix3x2 {
        M11: cos,
        M12: sin,
        M21: -sin,
        M22: cos,
        ..Matrix3x2::identity()
    }
}

/// How light a color looks, from 0 to 1 (the L in Oklab).
fn lightness(color: Rgb) -> f32 {
    let [r, g, b] = color.map(|value| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    0.210_45 * (0.412_22 * r + 0.536_33 * g + 0.051_45 * b).cbrt()
        + 0.793_62 * (0.211_9 * r + 0.680_7 * g + 0.107_4 * b).cbrt()
        - 0.004_07 * (0.088_3 * r + 0.281_72 * g + 0.629_98 * b).cbrt()
}

/// Dark colors would disappear on the black notch.
fn visible(mut color: Rgb) -> Rgb {
    for _ in 0..12 {
        if lightness(color) >= 0.5 {
            break;
        }
        color = color.map(|value| value + (1.0 - value) * 0.08);
    }
    color
}

const EYES: Rgb = [0.984, 0.96, 1.0];

/// The top, bottom and eye colors that Settings > Icon asks for.
fn colors(frame: &Frame<'_>) -> [Rgb; 3] {
    let hex = |value: &str| color::from_hex(value);
    let config = frame.config;
    let cover = frame.track.art.as_ref().map(|art| art.dominant);
    let one = |color: Option<Rgb>| color.map(|color| (color, color));
    let pair = match config.icon_style {
        IconStyle::Default => None,
        IconStyle::Accent => one(Some(match config.glow_mode {
            GlowMode::Custom | GlowMode::MusicGradient => {
                hex(&config.glow_color).unwrap_or_else(|| frame.palette.center())
            }
            GlowMode::Gradient => frame.palette.at(0.0),
            GlowMode::Album | GlowMode::Music => frame.palette.center(),
        })),
        IconStyle::Custom => one(hex(&config.icon_color)),
        IconStyle::Gradient => hex(&config.icon_color).zip(hex(&config.icon_to)),
        IconStyle::MusicGradient => one(cover),
    };
    let Some((top, bottom)) = pair else {
        return [[0.722, 0.478, 1.0], [0.463, 0.192, 0.827], EYES];
    };
    let (mut top, mut bottom) = (visible(top), visible(bottom));
    let eyes = if lightness(top) > 0.76 {
        top.map(|value| value * 0.1)
    } else {
        EYES
    };
    if top == bottom {
        top = top.map(|value| value + (1.0 - value) * 0.12);
        bottom = bottom.map(|value| value * 0.76);
    }
    [top, bottom, eyes]
}

pub(super) unsafe fn eye_shapes(factory: &ID2D1Factory) -> Result<[ID2D1PathGeometry; 2]> {
    let eye = |mirror: bool| -> Result<ID2D1PathGeometry> {
        let at = |x: f32, y| point(if mirror { 64.0 - x } else { x }, y);
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(at(19.0, 34.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(at(29.0, 37.0));
        sink.AddLine(at(28.0, 43.0));
        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
            point1: at(21.0, 44.0),
            point2: at(19.0, 34.0),
        });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(shape)
    };
    Ok([eye(false)?, eye(true)?])
}

impl Surface {
    pub(super) unsafe fn face(
        &self,
        frame: &Frame<'_>,
        center: (f32, f32),
        scale: f32,
        pose: Pose,
    ) {
        let [top, bottom, eyes] = colors(frame);
        // The head stands on its chin, so it squashes towards the ground.
        let head = [
            stretch(pose.wide, pose.tall),
            turn(pose.turn),
            shift(32.0 + pose.x, 50.0 + pose.y),
            shift(-32.0, -33.0),
            stretch(scale, scale),
            shift(center.0, center.1),
        ]
        .into_iter()
        .fold(shift(-32.0, -50.0), after);
        self.target.SetTransform(&head);
        self.brush.SetColor(&rgba(bottom, 1.0));
        let gradient = self.face_gradient(top, bottom).ok();
        let brush: &ID2D1Brush = match &gradient {
            Some(gradient) => gradient,
            None => &self.brush,
        };
        self.target.FillGeometry(&self.head_shape, brush, None);
        self.brush.SetColor(&rgba(eyes, 1.0));
        for (shape, middle) in self.eyes.iter().zip([24.0, 40.0]) {
            let eye = after(
                after(shift(-middle, -39.0), stretch(1.0, pose.eyes.max(0.06))),
                shift(middle + pose.look.0, 39.0 + pose.look.1),
            );
            self.target.SetTransform(&after(eye, head));
            self.target.FillGeometry(shape, &self.brush, None);
        }
        self.target.SetTransform(&Matrix3x2::identity());
    }

    unsafe fn face_gradient(&self, top: Rgb, bottom: Rgb) -> Result<ID2D1LinearGradientBrush> {
        let stops = [(0.0, top), (1.0, bottom)].map(|(position, color)| D2D1_GRADIENT_STOP {
            position,
            color: rgba(color, 1.0),
        });
        let stops = self.target.CreateGradientStopCollection(
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        self.target.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: point(22.0, 13.0),
                endPoint: point(42.0, 53.0),
            },
            None,
            &stops,
        )
    }

    /// BERU looking out of the closed notch.
    pub(super) unsafe fn peek(&self, frame: &Frame<'_>, peek: Peek) {
        let bottom = PEEK.1 * peek.out;
        let left = (WIDTH - PEEK.0) / 2.0;
        self.rounded(
            rect(left, bottom - PEEK.1 - 16.0, left + PEEK.0, bottom),
            16.0,
            alerts::BLACK,
            0.98,
        );
        let mut pose = Pose {
            look: peek.look,
            ..Pose::default()
        };
        if frame.gesture(Gesture::Blink).is_some() {
            pose.blink((peek.elapsed + 2.6) % 3.2, 3.0);
        }
        self.face(
            frame,
            (WIDTH / 2.0, bottom - PEEK.1 / 2.0 + 1.0),
            0.68,
            pose,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_icon_colors_are_lightened_until_they_show_on_black() {
        assert!(lightness([0.02, 0.02, 0.1]) < 0.3);
        assert!(lightness(visible([0.02, 0.02, 0.1])) >= 0.5);
        assert!((lightness([1.0; 3]) - 1.0).abs() < 0.01);
    }

    #[test]
    fn moves_start_and_end_at_rest() {
        for elapsed in [0.0, 1.0] {
            let mut pose = Pose::default();
            pose.hop(elapsed, 1.5);
            assert!(pose.y.abs() < 0.1 && (pose.tall - 1.0).abs() < 0.01);
        }
        let mut hopping = Pose::default();
        hopping.hop(0.2, 1.0);
        assert!(hopping.y < -5.0);
        let mut tired = Pose::default();
        tired.tire(1.0, 1.0);
        assert!(tired.eyes < 0.5 && tired.y > 2.0);
    }
}
