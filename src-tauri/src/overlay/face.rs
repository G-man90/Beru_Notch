//! BERU's face in the closed notch. The open panel has its own copy of these moves in gestures.ts.
use super::*;
use crate::settings::IconStyle;
use std::{f32::consts::PI, time::Duration};

const PEEK: (f32, f32) = (190.0, 33.0);

/// The split itself takes 2.3 seconds. The rest is for the notch to go back up.
pub const SPLIT_TIME: Duration = Duration::from_millis(2_900);
const SPLIT: f32 = 2.3;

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

/// One of the two heads while BERU is split.
struct Half {
    /// -1 on the left, 1 on the right.
    side: f32,
    pose: Pose,
    /// How far the eye next to the other head is out, from 0 to 1.
    inner: f32,
    /// Where the feet are in their stride, while running.
    step: Option<f32>,
}

/// The two heads at `t` (0 to 1), the space between their middles, and the strand that joins them.
fn halves(t: f32, amount: f32) -> ([Half; 2], f32, f32) {
    const FAR: f32 = 82.0;
    const SNAP: f32 = 0.3;
    const HIT: f32 = 0.76;
    let part = |start: f32, end: f32| ((t - start) / (end - start)).clamp(0.0, 1.0);
    let mix = |from: f32, to: f32, t: f32| from + (to - from) * t;

    let gap = if t < 0.09 {
        0.0
    } else if t < SNAP {
        54.0 * part(0.09, SNAP).powf(1.5)
    } else if t < 0.56 {
        let u = part(SNAP, 0.47);
        mix(54.0, FAR, 1.0 - (-5.0 * u).exp() * (u * 9.0).cos())
            + FAR * 0.07 * smooth(part(0.49, 0.56))
    } else {
        FAR * 1.07 * (1.0 - part(0.56, HIT).powf(1.7))
    };
    let wind = pulse(t, 0.0, 0.14);
    let (mut pull, mut jelly, mut bonk) = (0.0, 0.0, 0.0);
    if t < SNAP {
        pull = smooth(part(0.09, SNAP));
    } else if t < 0.56 {
        let u = part(SNAP, 0.56);
        jelly = (-7.0 * u).exp() * (u * 22.0).cos();
    } else if t > HIT {
        let u = part(HIT, 1.0);
        bonk = (-4.5 * u).exp() * (u * 21.0).cos();
    }
    let running = t > 0.56 && t < HIT;
    let run = f32::from(u8::from(running));
    let lean = if t < 0.56 {
        9.0 * smooth(part(0.49, 0.56))
    } else {
        0.0
    };
    let stride = part(0.56, HIT) * PI * 9.0;
    let size = mix(1.0, 0.84, smooth(gap / 40.0));
    let eyes = if t > HIT {
        mix(0.12, 1.0, smooth(part(HIT + 0.05, HIT + 0.13)))
    } else if t > SNAP && t < 0.45 {
        1.42
    } else if running {
        0.72
    } else {
        1.0 - pulse(t, 0.45, 0.485) * 0.94 + pull * 0.12
    };
    let heads = [-1.0_f32, 1.0].map(|side| {
        let right = side.max(0.0);
        Half {
            side,
            pose: Pose {
                x: side * gap / 2.0,
                y: -((stride + right * 0.9).sin().abs() * 7.0 * run + pulse(t, SNAP, 0.4) * 9.0)
                    * amount,
                turn: side * (lean - run * 13.0 + pull * 5.0) * amount.min(1.25),
                wide: size
                    * (1.0 + (wind * 0.13 + pull * 0.16 - jelly * 0.17 - bonk * 0.2) * amount),
                tall: size
                    * (1.0 - (wind * 0.16 + pull * 0.17 - jelly * 0.2 - bonk * 0.24) * amount),
                eyes,
                look: (
                    if gap > 4.0 {
                        -side * 3.2 * smooth(part(0.36, 0.41))
                    } else {
                        0.0
                    },
                    0.0,
                ),
            },
            inner: smooth((gap - 11.0) / 13.0),
            step: running.then_some(stride + right * 1.3),
        }
    });
    // The strand between them thins until it snaps.
    let neck = if gap > 1.0 && t < SNAP {
        mix(1.2, 17.0, 1.0 - smooth(part(0.15, SNAP)))
    } else if gap > 1.0 && t > HIT - 0.012 {
        17.0
    } else {
        0.0
    };
    (heads, gap, neck)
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

/// The head stands on its chin, so it squashes towards the ground.
fn head_place(pose: Pose, center: (f32, f32), scale: f32) -> Matrix3x2 {
    [
        stretch(pose.wide, pose.tall),
        turn(pose.turn),
        shift(32.0 + pose.x, 50.0 + pose.y),
        shift(-32.0, -33.0),
        stretch(scale, scale),
        shift(center.0, center.1),
    ]
    .into_iter()
    .fold(shift(-32.0, -50.0), after)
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
        let head = head_place(pose, center, scale);
        let gradient = self.face_gradient(top, bottom).ok();
        self.head(&gradient, bottom, &head);
        self.eyes(eyes, pose, [1.0; 2], &head);
        self.target.SetTransform(&Matrix3x2::identity());
    }

    /// Selects the solid color too, for when there is no gradient.
    unsafe fn head_brush<'a>(
        &'a self,
        gradient: &'a Option<ID2D1LinearGradientBrush>,
        bottom: Rgb,
    ) -> &'a ID2D1Brush {
        self.brush.SetColor(&rgba(bottom, 1.0));
        match gradient {
            Some(gradient) => gradient,
            None => &self.brush,
        }
    }

    unsafe fn head(
        &self,
        gradient: &Option<ID2D1LinearGradientBrush>,
        bottom: Rgb,
        head: &Matrix3x2,
    ) {
        self.target.SetTransform(head);
        self.target
            .FillGeometry(&self.head_shape, self.head_brush(gradient, bottom), None);
    }

    /// `out` is the size of the left and the right eye, from 0 to 1.
    unsafe fn eyes(&self, color: Rgb, pose: Pose, out: [f32; 2], head: &Matrix3x2) {
        self.brush.SetColor(&rgba(color, 1.0));
        for ((shape, middle), out) in self.eyes.iter().zip([24.0, 40.0]).zip(out) {
            if out < 0.02 {
                continue;
            }
            let eye = after(
                after(
                    shift(-middle, -39.0),
                    stretch(out, (pose.eyes * out).max(0.06)),
                ),
                shift(middle + pose.look.0, 39.0 + pose.look.1),
            );
            self.target.SetTransform(&after(eye, *head));
            self.target.FillGeometry(shape, &self.brush, None);
        }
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
            14.0,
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
            0.58,
            pose,
        );
    }

    /// BERU stretches, splits in two, and the two run back together.
    pub(super) unsafe fn split(&self, frame: &Frame<'_>, elapsed: f32) {
        const SCALE: f32 = 0.66;
        let amount = frame.gesture(Gesture::Split).unwrap_or(1.0);
        let (heads, gap, neck) = halves((elapsed / SPLIT).min(1.0), amount);
        let out = smooth(elapsed / 0.14) - smooth((elapsed - SPLIT - 0.3) / 0.3);
        let half = 95.0 + 30.0 * smooth(gap / 60.0);
        let middle = WIDTH / 2.0;
        let bottom = 44.0 - 48.0 * (1.0 - out);
        self.rounded(
            rect(middle - half, bottom - 64.0, middle + half, bottom),
            14.0,
            alerts::BLACK,
            0.98,
        );

        let [top, dark, eyes] = colors(frame);
        let center = (middle, bottom - 20.2);
        let gradient = self.face_gradient(top, dark).ok();
        self.target
            .SetTransform(&head_place(Pose::default(), center, SCALE));
        if neck > 0.0 {
            if let Ok(strand) = self.strand(heads[0].pose.x + 32.0, heads[1].pose.x + 32.0, neck) {
                self.target
                    .FillGeometry(&strand, self.head_brush(&gradient, dark), None);
            }
        }
        for head in &heads {
            if let Some(step) = head.step {
                self.target
                    .SetTransform(&head_place(Pose::default(), center, SCALE));
                self.brush.SetColor(&rgba(color::mix(dark, top, 0.3), 1.0));
                for foot in [0.0, 1.0] {
                    let (lift, reach) = (step * 1.6 + foot * PI).sin_cos();
                    self.target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: point(
                                32.0 + head.pose.x - 6.0 + foot * 12.0 + reach * 6.0,
                                53.0 + head.pose.y * 0.55 - lift.max(0.0) * 4.0,
                            ),
                            radiusX: 4.6,
                            radiusY: 3.4,
                        },
                        &self.brush,
                    );
                }
            }
            self.head(&gradient, dark, &head_place(head.pose, center, SCALE));
        }
        for head in &heads {
            let out = if head.side < 0.0 {
                [1.0, head.inner]
            } else {
                [head.inner, 1.0]
            };
            self.eyes(eyes, head.pose, out, &head_place(head.pose, center, SCALE));
        }
        self.target.SetTransform(&Matrix3x2::identity());
    }

    /// What still joins the two heads, `thick` in the middle.
    unsafe fn strand(&self, left: f32, right: f32, thick: f32) -> Result<ID2D1PathGeometry> {
        let (top, bottom, middle) = (33.0, 50.0, 41.5);
        let curve = |edge: f32, waist: f32, end: f32| D2D1_QUADRATIC_BEZIER_SEGMENT {
            point1: point((left + right) / 2.0, waist + (waist - edge) * 0.9),
            point2: point(end, edge),
        };
        let shape = self.factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(point(left, top), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddQuadraticBezier(&curve(top, middle - thick / 2.0, right));
        sink.AddLine(point(right, bottom));
        sink.AddQuadraticBezier(&curve(bottom, middle + thick / 2.0, left));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(shape)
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
    fn halves_part_and_become_one_again() {
        for amount in [0.55, 1.0, 1.5] {
            for t in [0.0, 1.0] {
                let ([left, right], gap, neck) = halves(t, amount);
                assert_eq!((gap, neck, left.inner, right.inner), (0.0, 0.0, 0.0, 0.0));
                for pose in [left.pose, right.pose] {
                    assert!(pose.x.abs() + pose.y.abs() + pose.turn.abs() < 0.01);
                    assert!((pose.wide - 1.0).abs() < 0.01 && (pose.tall - 1.0).abs() < 0.01);
                    assert!((pose.eyes - 1.0).abs() < 0.01);
                }
            }
            let ([left, right], gap, neck) = halves(0.4, amount);
            assert!(gap > 60.0 && neck == 0.0 && left.inner == 1.0);
            assert_eq!(left.pose.x, -right.pose.x);
            assert!(halves(0.65, amount)
                .0
                .iter()
                .all(|head| head.step.is_some()));
        }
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
