//! Glow styles built from repeated shapes instead of one connected bar.

use super::*;
use std::f32::consts::{PI, TAU};

impl Surface {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn pattern_glow(
        &self,
        frame: &Frame<'_>,
        brush: &ID2D1Brush,
        left: f32,
        right: f32,
        energy: f32,
        bands: [f32; 8],
    ) {
        let strength = frame.config.intensity.min(1.0);
        let blur = frame.config.glow_blur.min(1.0);
        let phase = frame.phase;
        let width = right - left;
        // Every shape is a capsule: a dot is one with equal sides.
        let capsule = |x: f32, y: f32, half_width: f32, half_height: f32, opacity: f32| {
            for (grow, alpha) in [(3.0, 0.10), (1.5, 0.18), (0.0, 1.0)] {
                if grow > 0.0 && blur == 0.0 {
                    continue;
                }
                let (dx, dy) = (half_width + grow * blur, half_height + grow * blur);
                let fade = if grow > 0.0 { alpha * blur } else { alpha };
                brush.SetOpacity(opacity * strength * fade);
                self.fill_rounded(rect(x - dx, y - dy, x + dx, y + dy), dx.min(dy), brush);
            }
        };
        let dot = |x, y, radius, opacity| capsule(x, y, radius, radius, opacity);
        let columns = |step: f32| {
            let count = (width / step).floor().max(2.0) as usize;
            (0..count).map(move |index| (index as f32 + 0.5) / count as f32)
        };

        match frame.config.glow_style {
            GlowStyle::Equalizer => {
                for t in columns(7.0) {
                    let half = 1.6 + level(bands, t) * 6.0;
                    capsule(left + width * t, half - 0.5, 1.8, half, 1.0);
                }
            }
            GlowStyle::LedBlocks => {
                const ROWS: usize = 5;
                for t in columns(8.0) {
                    let lit = level(bands, t) * ROWS as f32;
                    let x = left + width * t;
                    for row in 0..ROWS {
                        let on = (lit - row as f32 + 0.35).clamp(0.0, 1.0);
                        brush.SetOpacity((0.14 + 0.86 * on) * strength);
                        let top = row as f32 * 3.1;
                        self.fill_rounded(rect(x - 3.0, top, x + 3.0, top + 2.2), 0.7, brush);
                    }
                }
            }
            GlowStyle::Beads => {
                for t in columns(9.0) {
                    let amount = level(bands, t);
                    let radius = 1.2 + amount * 2.8;
                    dot(left + width * t, 5.5, radius, 0.5 + amount * 0.5);
                }
            }
            GlowStyle::Helix => {
                let height = |t: f32, side: f32| {
                    let swing = 1.6 + energy.max(level(bands, t)) * 4.2;
                    7.0 + side * (t * TAU * 2.5 - phase * 3.0).sin() * swing * (PI * t).sin()
                };
                brush.SetOpacity(0.35 * strength);
                for t in columns(6.0) {
                    let x = left + width * t;
                    let (from, to) = (point(x, height(t, 1.0)), point(x, height(t, -1.0)));
                    self.target.DrawLine(from, to, brush, 0.9, None);
                }
                for (side, opacity) in [(-1.0, 0.65), (1.0, 1.0)] {
                    let strand: [D2D_POINT_2F; 49] = std::array::from_fn(|index| {
                        let t = index as f32 / 48.0;
                        point(left + width * t, height(t, side))
                    });
                    let Ok(path) = open_path(&self.factory, &strand) else {
                        continue;
                    };
                    brush.SetOpacity(opacity * strength * blur * 0.2);
                    self.target
                        .DrawGeometry(&path, brush, 2.0 + 3.0 * blur, None);
                    brush.SetOpacity(opacity * strength);
                    self.target.DrawGeometry(&path, brush, 1.7, None);
                }
            }
            GlowStyle::Comet => {
                capsule((left + right) / 2.0, 0.5, width / 2.0, 1.0, 0.3);
                const TRAIL: usize = 14;
                let position =
                    |age: f32| left + width * (0.5 + 0.46 * ((phase - age * 0.6) * 1.9).sin());
                let head = position(0.0);
                let radius = 2.6 + energy * 2.4;
                // Overlapping strips, all starting at the head, build a tail that fades out.
                for step in (1..=TRAIL).rev() {
                    let age = step as f32 / TRAIL as f32;
                    let (tail, thickness) = (position(age), radius * (1.0 - age * 0.85));
                    let (start, end) = (head.min(tail), head.max(tail));
                    brush.SetOpacity(0.13 * strength);
                    self.fill_rounded(
                        rect(
                            start - thickness,
                            5.0 - thickness,
                            end + thickness,
                            5.0 + thickness,
                        ),
                        thickness,
                        brush,
                    );
                }
                dot(head, 5.0, radius, 1.0);
            }
            GlowStyle::Ripple => {
                const RIPPLES: usize = 4;
                let center = (left + right) / 2.0;
                let bass = bands[0].max(bands[1]);
                capsule(center, 0.5, width / 2.0, 1.0, 0.35);
                for index in 0..RIPPLES {
                    let age = (phase * 0.55 + index as f32 / RIPPLES as f32).fract();
                    let fade = (1.0 - age) * (age * 8.0).min(1.0);
                    let half = 1.4 + (1.0 - age) * (1.2 + bass * 4.4);
                    for side in [-1.0, 1.0] {
                        let x = center + side * age * (width / 2.0 - 4.0);
                        capsule(x, half - 0.5, 1.4 + (1.0 - age) * 3.0, half, fade);
                    }
                }
            }
            GlowStyle::Aurora => {
                for (layer, opacity) in [(0.0, 0.32), (1.0, 0.42), (2.0, 0.62)] {
                    let heights = std::array::from_fn(|index| {
                        let x = index as f32 / 8.0;
                        let drift =
                            phase * (0.7 + layer * 0.35) * if layer == 1.0 { -1.0 } else { 1.0 };
                        let fold = (x * TAU * (1.5 + layer * 0.35) + drift + layer * 2.1).sin();
                        let curtain = (0.5 + 0.5 * fold).powf(1.4);
                        let reach = 15.0 - layer * 3.4;
                        2.4 + curtain
                            * (0.4 + 0.6 * level(bands, x))
                            * reach
                            * (PI * x).sin().max(0.0).sqrt()
                    });
                    if let Ok(shape) = glow_shape(&self.factory, left, right, heights) {
                        self.paint_glow(&shape, brush, opacity * strength, frame.config.glow_blur);
                    }
                }
            }
            GlowStyle::Sparks => {
                capsule((left + right) / 2.0, 0.5, width / 2.0, 1.2, 0.8);
                for index in 0..26 {
                    let seed = index as f32;
                    let life = phase * (0.55 + noise(seed) * 0.6) + noise(seed + 40.0);
                    let age = life.fract();
                    let t = 0.03 + 0.94 * noise(seed * 3.7 + (life.floor() % 997.0) * 1.3);
                    let amount = level(bands, t);
                    let y = 3.0 + age * (6.0 + amount * 8.0);
                    let opacity = (1.0 - age * age) * (0.45 + 0.55 * amount);
                    dot(left + width * t, y, 1.0 + amount * 1.2, opacity);
                }
            }
            _ => {}
        }
        brush.SetOpacity(1.0);
    }
}

/// The level at `t` (0 is the lowest band, 1 the highest), blended between neighbours.
fn level(bands: [f32; 8], t: f32) -> f32 {
    let position = t.clamp(0.0, 1.0) * 7.0;
    let index = (position as usize).min(6);
    let blend = (1.0 - ((position - index as f32) * PI).cos()) / 2.0;
    bands[index] * (1.0 - blend) + bands[index + 1] * blend
}

/// A repeatable value from 0 to 1.
fn noise(seed: f32) -> f32 {
    ((seed * 12.9898 + 4.1).sin() * 43_758.547).rem_euclid(1.0)
}

unsafe fn open_path(factory: &ID2D1Factory, points: &[D2D_POINT_2F]) -> Result<ID2D1PathGeometry> {
    let path = factory.CreatePathGeometry()?;
    let sink = path.Open()?;
    sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_HOLLOW);
    sink.AddLines(&points[1..]);
    sink.EndFigure(D2D1_FIGURE_END_OPEN);
    sink.Close()?;
    Ok(path)
}
