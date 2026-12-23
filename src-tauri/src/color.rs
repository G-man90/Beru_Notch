use crate::{
    loopback::Signal,
    settings::{Config, GlowMode},
};

pub type Rgb = [f32; 3];

pub fn from_hex(hex: &str) -> Option<Rgb> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(
        [
            (value >> 16) as f32,
            (value >> 8 & 255) as f32,
            (value & 255) as f32,
        ]
        .map(|channel| channel / 255.0),
    )
}

pub fn hex(rgb: Rgb) -> String {
    let [r, g, b] = rgb.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn mix(a: Rgb, b: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * amount)
}

pub struct Palette {
    colors: Vec<Rgb>,
    hue: f32,
    music_color: Option<Rgb>,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            colors: vec![[1.0, 0.58, 0.41]],
            hue: 27.0,
            music_color: None,
        }
    }
}

impl Palette {
    pub fn update(&mut self, config: &Config, art: Option<Rgb>, signal: Signal) {
        let chosen = from_hex(&config.glow_color).unwrap_or([1.0, 0.58, 0.41]);
        let mut targets = [chosen; 8];
        let needs_music = matches!(config.glow_mode, GlowMode::Music | GlowMode::MusicGradient);
        let sample =
            if needs_music && (!signal.fallback || matches!(config.glow_mode, GlowMode::Music)) {
                Some(self.sample_music(signal))
            } else {
                None
            };
        self.music_color = sample
            .filter(|_| !signal.fallback)
            .map(|target| mix(self.music_color.unwrap_or(target), target, 0.11));
        let length = match config.glow_mode {
            GlowMode::Custom => 1,
            GlowMode::Album => {
                if let Some(art) = art {
                    targets[0] = album_glow(art);
                }
                1
            }
            GlowMode::Music => {
                targets[0] = sample.unwrap_or(chosen);
                1
            }
            GlowMode::MusicGradient => {
                targets[1] = self
                    .music_color
                    .or_else(|| art.map(album_glow))
                    .unwrap_or(chosen);
                2
            }
            GlowMode::Gradient => {
                for (slot, color) in targets.iter_mut().zip(&config.gradient) {
                    *slot = from_hex(color).unwrap_or(chosen);
                }
                config.gradient.len().clamp(1, 8)
            }
        };
        let prior = self.center();
        self.colors.resize(length, prior);
        for (color, target) in self.colors.iter_mut().zip(targets) {
            let speed = match config.glow_mode {
                GlowMode::Custom | GlowMode::Gradient | GlowMode::MusicGradient => 1.0,
                _ => 0.11,
            };
            *color = mix(*color, target, speed);
        }
    }

    fn sample_music(&mut self, signal: Signal) -> Rgb {
        let [bass, low, low_mid, mid, high_mid, high, presence, air] = signal.bands;
        let warm = (bass * 0.65 + low * 0.35).clamp(0.0, 1.0);
        let body = (low_mid + mid + high_mid) / 3.0;
        let cool = ((high + presence + air) / 2.0).clamp(0.0, 1.0);
        let target = 38.0 - 32.0 * warm + 110.0 * body + 170.0 * cool;
        self.hue += ((target - self.hue + 540.0).rem_euclid(360.0) - 180.0) * 0.055;
        hsv(
            self.hue,
            0.62 + 0.28 * signal.energy,
            0.68 + 0.32 * signal.energy,
        )
    }

    pub fn stops(&self) -> &[Rgb] {
        &self.colors
    }

    pub fn music_color(&self) -> Option<Rgb> {
        self.music_color
    }

    pub fn at(&self, offset: f32) -> Rgb {
        let index = offset.clamp(0.0, 1.0) * (self.colors.len() - 1) as f32;
        let start = index as usize;
        mix(
            self.colors[start],
            self.colors[(start + 1).min(self.colors.len() - 1)],
            index.fract(),
        )
    }

    pub fn center(&self) -> Rgb {
        self.at(0.5)
    }
}

fn album_glow(art: Rgb) -> Rgb {
    let max = art.into_iter().fold(0.0f32, f32::max).max(0.16);
    art.map(|value| (value / max * 0.8 + 0.14).min(1.0))
}

fn hsv(hue: f32, saturation: f32, value: f32) -> Rgb {
    let hue = hue.rem_euclid(360.0) / 60.0;
    let chroma = value * saturation;
    let other = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let color = match hue as u8 {
        0 => [chroma, other, 0.0],
        1 => [other, chroma, 0.0],
        2 => [0.0, chroma, other],
        3 => [0.0, other, chroma],
        4 => [other, 0.0, chroma],
        _ => [chroma, 0.0, other],
    };
    color.map(|component| component + value - chroma)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_background_does_not_enable_audio_color_for_a_fixed_glow() {
        let config = Config {
            background: crate::settings::Background::MusicGradient,
            glow_mode: GlowMode::Custom,
            glow_color: "#6743df".into(),
            ..Config::default()
        };
        let mut palette = Palette::default();
        let signal = Signal {
            energy: 0.8,
            bands: [1.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..Signal::default()
        };
        palette.update(&config, None, signal);
        assert_eq!(hex(palette.center()), config.glow_color);
        assert_eq!(palette.music_color(), None);
    }

    #[test]
    fn music_gradient_keeps_the_start_color_and_updates_the_end() {
        let config = Config {
            glow_mode: GlowMode::MusicGradient,
            glow_color: "#6743df".into(),
            ..Config::default()
        };
        let mut palette = Palette::default();
        for _ in 0..60 {
            palette.update(
                &config,
                None,
                Signal {
                    energy: 0.8,
                    bands: [1.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    ..Signal::default()
                },
            );
        }
        let bass_color = hex(palette.stops()[1]);
        for _ in 0..60 {
            palette.update(
                &config,
                None,
                Signal {
                    energy: 0.8,
                    bands: [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    ..Signal::default()
                },
            );
        }
        assert_eq!(hex(palette.stops()[0]), config.glow_color);
        assert_ne!(hex(palette.stops()[1]), bass_color);
        assert_eq!(palette.music_color(), Some(palette.stops()[1]));
    }
}
