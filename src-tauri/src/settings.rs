use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowMode {
    Custom,
    Album,
    Music,
    Gradient,
    MusicGradient,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowStyle {
    Single,
    Mirrored,
    Spectrum,
    Wave,
    Pulse,
    Sweep,
    LevelMeter,
    FrequencyLanes,
    Oscilloscope,
    Equalizer,
    LedBlocks,
    Beads,
    Helix,
    Comet,
    Ripple,
    Aurora,
    Sparks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    Default,
    Accent,
    Custom,
    Gradient,
    MusicGradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Blink,
    Look,
    Wake,
    Tap,
    Music,
    Alarm,
    Peek,
    Charge,
    Low,
    Sleep,
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureStrength {
    Subtle,
    Normal,
    Playful,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Dark,
    Light,
    Glass,
    Amoled,
    Custom,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Theme,
    Solid,
    Gradient,
    MusicGradient,
    Image,
    Album,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    Media,
    System,
    Network,
    Output,
    Mixer,
    Bluetooth,
    Clipboard,
    #[serde(alias = "focus")]
    Alarm,
    Quick,
    Wifi,
    Calculator,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ModuleSetting {
    id: Module,
    enabled: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub hover_width: u32,
    pub dwell_ms: u32,
    pub hide_fullscreen: bool,
    pub battery_alerts: bool,
    pub download_progress: bool,
    pub panel_width: u32,
    pub panel_height: u32,
    pub theme: Theme,
    pub background: Background,
    pub background_color: String,
    pub background_to: String,
    pub background_image: Option<String>,
    pub accent_color: String,
    pub radius: u32,
    pub panel_blur: u32,
    pub opacity: f32,
    pub modules: Vec<ModuleSetting>,
    pub glow_mode: GlowMode,
    pub glow_style: GlowStyle,
    pub glow_color: String,
    pub gradient: Vec<String>,
    pub favorites: Vec<String>,
    pub intensity: f32,
    pub spread: f32,
    pub glow_blur: f32,
    pub sensitivity: f32,
    pub reactive: bool,
    pub sync_color: bool,
    pub icon_style: IconStyle,
    pub icon_color: String,
    pub icon_to: String,
    pub gestures_enabled: bool,
    pub gesture_strength: GestureStrength,
    /// Only the gestures that are turned off, so new ones start on.
    pub gestures_off: Vec<Gesture>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hover_width: 200,
            dwell_ms: 150,
            hide_fullscreen: true,
            battery_alerts: true,
            download_progress: true,
            panel_width: 620,
            panel_height: 300,
            theme: Theme::Dark,
            background: Background::Theme,
            background_color: "#201c22".into(),
            background_to: "#36222d".into(),
            background_image: None,
            accent_color: "#ff9569".into(),
            radius: 25,
            panel_blur: 22,
            opacity: 1.0,
            modules: [
                Module::Media,
                Module::System,
                Module::Network,
                Module::Quick,
                Module::Output,
                Module::Clipboard,
                Module::Mixer,
                Module::Bluetooth,
                Module::Alarm,
                Module::Calculator,
                Module::Wifi,
            ]
            .into_iter()
            .map(|id| ModuleSetting { id, enabled: true })
            .collect(),
            glow_mode: GlowMode::Album,
            glow_style: GlowStyle::Single,
            glow_color: "#ff9569".into(),
            gradient: vec!["#ff9569".into(), "#b797ff".into()],
            favorites: Vec::new(),
            intensity: 0.95,
            spread: 1.0,
            glow_blur: 0.65,
            sensitivity: 1.0,
            reactive: true,
            sync_color: true,
            icon_style: IconStyle::Default,
            icon_color: "#ff9569".into(),
            icon_to: "#b797ff".into(),
            gestures_enabled: true,
            gesture_strength: GestureStrength::Normal,
            gestures_off: Vec::new(),
        }
    }
}

pub struct Settings {
    path: PathBuf,
    value: Mutex<Config>,
}

impl Settings {
    pub fn load(directory: PathBuf) -> Self {
        let path = directory.join("settings.json");
        let mut value: Config = fs::read(&path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        value.normalize();
        Self {
            path,
            value: Mutex::new(value),
        }
    }

    pub fn get(&self) -> Config {
        self.value.lock().unwrap().clone()
    }

    pub fn enabled(&self, module: Module) -> bool {
        self.value.lock().unwrap().has(module)
    }

    pub fn battery_alerts(&self) -> bool {
        self.value.lock().unwrap().battery_alerts
    }

    pub fn download_progress(&self) -> bool {
        self.value.lock().unwrap().download_progress
    }

    pub fn save(&self, mut value: Config) -> Result<Config, String> {
        value.normalize();
        let mut current = self.value.lock().unwrap();
        let bytes = serde_json::to_vec_pretty(&value).map_err(|error| error.to_string())?;
        fs::create_dir_all(self.path.parent().unwrap()).map_err(|error| error.to_string())?;
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.path).map_err(|error| error.to_string())?;
        *current = value.clone();
        Ok(value)
    }
}

impl Config {
    pub fn has(&self, module: Module) -> bool {
        self.modules
            .iter()
            .any(|setting| setting.id == module && setting.enabled)
    }

    /// How far BERU moves for a gesture, or nothing when it is turned off.
    pub fn gesture(&self, gesture: Gesture) -> Option<f32> {
        (self.gestures_enabled && !self.gestures_off.contains(&gesture)).then_some(
            match self.gesture_strength {
                GestureStrength::Subtle => 0.55,
                GestureStrength::Normal => 1.0,
                GestureStrength::Playful => 1.5,
            },
        )
    }

    fn normalize(&mut self) {
        self.hover_width = self.hover_width.clamp(50, 600);
        self.dwell_ms = self.dwell_ms.clamp(60, 1200);
        self.panel_width = self.panel_width.clamp(420, 900);
        self.panel_height = self.panel_height.clamp(220, 760);
        self.radius = self.radius.clamp(0, 44);
        self.panel_blur = self.panel_blur.min(50);
        self.opacity = self.opacity.clamp(0.55, 1.0);
        let defaults = Self::default();
        for (value, fallback) in [
            (&mut self.accent_color, defaults.accent_color),
            (&mut self.background_color, defaults.background_color),
            (&mut self.background_to, defaults.background_to),
            (&mut self.icon_color, defaults.icon_color),
            (&mut self.icon_to, defaults.icon_to),
        ] {
            if crate::color::from_hex(value).is_none() {
                *value = fallback;
            }
        }
        if self.background_image.as_ref().is_some_and(|image| {
            !image.starts_with("data:image/jpeg;base64,") || image.len() > 2_000_000
        }) {
            self.background_image = None;
        }
        let mut modules: Vec<ModuleSetting> = Vec::new();
        for setting in self.modules.drain(..).chain(defaults.modules) {
            if !modules.iter().any(|module| module.id == setting.id) {
                modules.push(setting);
            }
        }
        self.modules = modules;
        let mut off = Vec::new();
        for gesture in self.gestures_off.drain(..) {
            if !off.contains(&gesture) {
                off.push(gesture);
            }
        }
        self.gestures_off = off;
        self.intensity = self.intensity.clamp(0.05, 1.5);
        self.spread = self.spread.clamp(0.5, 1.6);
        self.glow_blur = self.glow_blur.clamp(0.0, 1.4);
        self.sensitivity = self.sensitivity.clamp(0.25, 3.0);
        let valid = |color: &String| crate::color::from_hex(color).is_some();
        if !valid(&self.glow_color) {
            self.glow_color = Config::default().glow_color;
        }
        self.gradient.retain(valid);
        self.gradient.truncate(8);
        if self.gradient.len() < 2 {
            self.gradient = Config::default().gradient;
        }
        self.favorites.retain(valid);
        self.favorites.truncate(16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_keep_defaults_for_missing_fields() {
        let directory =
            std::env::temp_dir().join(format!("felix-config-test-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");
        fs::write(&path, br##"{"hoverWidth":300,"glowColor":"#cc6644"}"##).unwrap();
        let settings = Settings::load(directory.clone());
        let mut value = settings.get();
        assert_eq!(value.hover_width, 300);
        assert_eq!(value.dwell_ms, 150);
        assert!(value.has(Module::Media));
        value.hover_width = 400;
        settings.save(value.clone()).unwrap();
        assert_eq!(value.icon_style, IconStyle::Default);
        value.icon_style = IconStyle::MusicGradient;
        value.icon_color = "red".into();
        assert_eq!(value.gesture(Gesture::Peek), Some(1.0));
        value.gestures_off = vec![Gesture::Peek, Gesture::Peek];
        value.gesture_strength = GestureStrength::Playful;
        value.glow_color = "#de5414".into();
        settings.save(value).unwrap();
        let reloaded = Settings::load(directory.clone()).get();
        assert_eq!(reloaded.hover_width, 400);
        assert_eq!(reloaded.glow_color, "#de5414");
        assert_eq!(reloaded.icon_style, IconStyle::MusicGradient);
        assert_eq!(reloaded.icon_color, "#ff9569");
        assert_eq!(reloaded.gestures_off, [Gesture::Peek]);
        assert_eq!(reloaded.gesture(Gesture::Peek), None);
        assert_eq!(reloaded.gesture(Gesture::Tap), Some(1.5));
        fs::write(&path, br#"{"modules":[{"id":"focus","enabled":false}]}"#).unwrap();
        let older = Settings::load(directory.clone()).get();
        assert!(!older.has(Module::Alarm) && older.has(Module::Media));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
