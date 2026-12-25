use crate::{
    alarm::{self, Alarm},
    audio::Audio,
    bluetooth::Bluetooth,
    brightness::{self, Brightness},
    color::{self, Palette},
    downloads::Progress,
    input::{self, Event, HitRegions},
    loopback::{Capture, Signal},
    media::Track,
    native_flyout,
    overlay::{self, Frame, Hud, HudKind, Overlay, Peek},
    settings::{Config, Gesture, Module, Settings},
    stats::Stats,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use windows::{
    core::w,
    Win32::{
        Foundation::{BOOL, HWND, POINT, RECT},
        Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_LOOP, SND_NODEFAULT},
        UI::WindowsAndMessaging::{
            GetCursorPos, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        },
    },
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Expand,
    Collapse,
    TogglePin,
    Settings,
    Configure,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelMode {
    Idle,
    Pill,
    Mini,
    Expanded,
}

enum Message {
    Input(Event),
    Action(Action),
    Ready(String),
    PanelHeight(u32),
    Media(Track, bool),
    Frame,
    OutputChanged,
    Hud(Hud),
    NativeHud(Hud),
    Alarm(alarm::Snapshot),
    Downloads(Option<Progress>),
    Downloaded(String),
    Split,
    DisplayChanged,
}

static DISPLAY: OnceLock<Sender<Message>> = OnceLock::new();

/// Called when Windows changes the resolution, scaling or layout of the screens.
pub fn display_changed() {
    if let Some(queue) = DISPLAY.get() {
        let _ = queue.send(Message::DisplayChanged);
    }
}

#[derive(Clone)]
pub struct Shell {
    queue: Sender<Message>,
    mode: Arc<Mutex<PanelMode>>,
    overlay_window: usize,
}

impl Shell {
    pub fn send(&self, action: Action) {
        let _ = self.queue.send(Message::Action(action));
    }

    pub fn overlay_window(&self) -> usize {
        self.overlay_window
    }

    pub fn ready(&self, label: String) {
        let _ = self.queue.send(Message::Ready(label));
    }

    pub fn panel_height(&self, height: u32) {
        let _ = self.queue.send(Message::PanelHeight(height));
    }

    pub fn media(&self, track: Track, changed: bool) {
        let _ = self.queue.send(Message::Media(track, changed));
    }

    pub fn output_changed(&self) {
        let _ = self.queue.send(Message::OutputChanged);
    }

    pub fn hud(&self, hud: Hud) {
        let _ = self.queue.send(Message::Hud(hud));
    }

    pub fn alarm(&self, alarm: alarm::Snapshot, ring_changed: bool) {
        if ring_changed {
            ring(alarm.state == alarm::State::Ringing);
        }
        let _ = self.queue.send(Message::Alarm(alarm));
    }

    pub fn downloads(&self, progress: Option<Progress>) {
        let _ = self.queue.send(Message::Downloads(progress));
    }

    pub fn downloaded(&self, name: String) {
        let _ = self.queue.send(Message::Downloaded(name));
    }

    /// BERU splits in two and comes back together.
    pub fn split(&self) {
        let _ = self.queue.send(Message::Split);
    }

    pub fn native_hud(&self, hud: Hud) {
        let _ = self.queue.send(Message::NativeHud(hud));
    }

    pub fn mode(&self) -> PanelMode {
        *self.mode.lock().unwrap()
    }

    pub fn panel_open(&self) -> bool {
        matches!(self.mode(), PanelMode::Mini | PanelMode::Expanded)
    }
}

/// Repeats the Windows alarm sound until it is turned off.
fn ring(on: bool) {
    unsafe {
        if !on {
            let _ = PlaySoundW(None, None, SND_ASYNC);
            return;
        }
        let flags = SND_ALIAS | SND_ASYNC | SND_LOOP | SND_NODEFAULT;
        if !PlaySoundW(w!("Notification.Looping.Alarm"), None, flags).as_bool() {
            let _ = PlaySoundW(w!("SystemNotification"), None, flags);
        }
    }
}

pub fn start(app: AppHandle) -> Result<Shell, String> {
    let (queue, messages) = mpsc::channel();
    let mode = Arc::new(Mutex::new(PanelMode::Idle));
    let regions = Arc::new(Mutex::new(HitRegions::default()));
    let input_queue = queue.clone();
    input::install(regions.clone(), move |event| {
        let _ = input_queue.send(Message::Input(event));
    })?;
    native_flyout::conceal_hosts();
    let window = overlay::window().map_err(|error| error.to_string())?;
    let worker_mode = mode.clone();
    let worker_queue = queue.clone();
    thread::Builder::new()
        .name("beru-desktop".into())
        .spawn(move || {
            let now = Instant::now();
            let mut desktop = Desktop {
                config: app.state::<Settings>().get(),
                app,
                mode: worker_mode,
                regions,
                queue: worker_queue,
                edge: false,
                over_panel: false,
                pinned: false,
                manual_open: false,
                measured_height: None,
                panel_ready: false,
                deadline: None,
                closing: None,
                bounds: None,
                suppressed: false,
                pill_until: None,
                track: Track::default(),
                capture: None,
                signal: Arc::default(),
                overlay: Overlay::new(window),
                palette: Palette::default(),
                started: now,
                accent_at: now,
                published_colors: None,
                draw_at: now,
                hud: None,
                hud_redraw: false,
                pending_hud: None,
                unclaimed_flyout: None,
                last_signal: Signal::default(),
                alarm: alarm::Snapshot::default(),
                alarm_seconds: None,
                download: None,
                downloaded: String::new(),
                display_check: None,
                near: false,
                peek: None,
            };
            desktop.update_edge();
            desktop.refresh_suppression();
            desktop.redraw();
            if let Err(error) = desktop.prepare_panel() {
                eprintln!("BERU panel preload: {error}");
            }
            desktop.run(messages);
        })
        .map_err(|error| error.to_string())?;
    let _ = DISPLAY.set(queue.clone());
    Ok(Shell {
        queue,
        mode,
        overlay_window: window,
    })
}

const HUD_DURATION: Duration = Duration::from_millis(1_300);
const ALERT_DURATION: Duration = Duration::from_secs(5);

/// Windows can report the new scaling a moment after the new resolution.
const DISPLAY_SETTLE: Duration = Duration::from_millis(700);

/// Windows can show its flyout well after it reports the new level.
const NATIVE_FLYOUT_WAIT: Duration = Duration::from_millis(800);

/// How long a concealed flyout waits for a level change before it is shown.
const UNCLAIMED_FLYOUT_WAIT: Duration = Duration::from_millis(400);

struct PendingHud {
    hud: Hud,
    until: Instant,
    retry_at: Instant,
    window: Option<usize>,
}

struct ActiveHud {
    value: Hud,
    appeared: Instant,
    expires: Instant,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct GlowColors {
    accent: String,
    music_color: Option<String>,
}

struct Desktop {
    app: AppHandle,
    mode: Arc<Mutex<PanelMode>>,
    regions: Arc<Mutex<HitRegions>>,
    config: Config,
    edge: bool,
    over_panel: bool,
    pinned: bool,
    manual_open: bool,
    measured_height: Option<u32>,
    panel_ready: bool,
    deadline: Option<Instant>,
    closing: Option<Instant>,
    queue: Sender<Message>,
    bounds: Option<(RECT, f64)>,
    suppressed: bool,
    pill_until: Option<Instant>,
    track: Track,
    capture: Option<Capture>,
    signal: Arc<Mutex<Option<Signal>>>,
    overlay: Overlay,
    palette: Palette,
    started: Instant,
    accent_at: Instant,
    published_colors: Option<GlowColors>,
    draw_at: Instant,
    hud: Option<ActiveHud>,
    hud_redraw: bool,
    pending_hud: Option<PendingHud>,
    unclaimed_flyout: Option<(usize, Instant)>,
    last_signal: Signal,
    alarm: alarm::Snapshot,
    alarm_seconds: Option<u64>,
    download: Option<Progress>,
    downloaded: String,
    display_check: Option<Instant>,
    near: bool,
    peek: Option<PeekState>,
}

/// BERU coming out of the closed notch, or going back in.
struct PeekState {
    out: bool,
    since: Instant,
    /// How far out BERU was at `since`.
    from: f32,
    appeared: Instant,
}

impl PeekState {
    fn level(&self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.since).as_secs_f32() / 0.14).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (f32::from(u8::from(self.out)) - self.from) * eased
    }
}

/// Whether Windows allows animation effects.
fn animations() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

impl Desktop {
    fn run(&mut self, messages: Receiver<Message>) {
        loop {
            self.tick();
            let next = self
                .deadline
                .into_iter()
                .chain(self.closing)
                .chain(self.pill_until)
                .chain(self.hud.as_ref().map(|_| self.draw_at))
                .chain(self.peek.as_ref().map(|_| self.draw_at))
                .chain((self.hud_redraw || self.ringing()).then_some(self.draw_at))
                .chain(self.next_second())
                .chain(self.display_check)
                .chain(self.pending_hud.as_ref().map(|pending| pending.retry_at))
                .chain(self.unclaimed_flyout.map(|(_, reveal_at)| reveal_at))
                .min();
            let result = match next {
                Some(deadline) => {
                    messages.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                }
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match result {
                Ok(Message::Input(event)) => self.input(event),
                Ok(Message::Action(action)) => self.action(action),
                Ok(Message::Ready(label)) => self.ready(&label),
                Ok(Message::PanelHeight(height)) => self.resize_panel(height),
                Ok(Message::Hud(hud)) => self.show_hud(hud),
                Ok(Message::NativeHud(hud)) => self.wait_for_native_hud(hud),
                Ok(Message::Alarm(alarm)) => self.alarm(alarm),
                Ok(Message::Downloads(progress)) => {
                    self.download = progress;
                    self.redraw();
                }
                Ok(Message::Downloaded(name)) => {
                    self.downloaded = name;
                    let _ = self.app.emit("downloaded", ());
                    self.show_hud(Hud {
                        kind: HudKind::Downloaded,
                        level: 0,
                    });
                }
                Ok(Message::Split) => self.split(),
                Ok(Message::DisplayChanged) => {
                    self.display_check = Some(Instant::now() + DISPLAY_SETTLE);
                    self.recenter();
                }
                Ok(Message::Media(track, changed)) => self.media(track, changed),
                Ok(Message::OutputChanged) => {
                    self.capture = None;
                    self.media(self.track.clone(), false);
                }
                Ok(Message::Frame) => {
                    let signal = { self.signal.lock().unwrap().take() };
                    if let Some(signal) = signal {
                        self.publish_levels(signal);
                        self.render(signal);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.check_native_hud(now);
        if let Some((window, _)) = self.unclaimed_flyout.filter(|(_, at)| *at <= now) {
            self.unclaimed_flyout = None;
            native_flyout::reveal(HWND(window as _));
        }
        if self.pill_until.is_some_and(|end| end <= now) {
            self.cancel_pill();
            self.redraw();
        }
        if self.hud.as_ref().is_some_and(|hud| hud.expires <= now) {
            self.hud = None;
            self.redraw();
        } else if (self.hud.is_some() || self.peek.is_some() || self.hud_redraw || self.ringing())
            && self.draw_at <= now
        {
            self.hud_redraw = false;
            self.render(self.last_signal);
        }
        let seconds = self.countdown();
        if self.alarm_seconds != seconds {
            self.alarm_seconds = seconds;
            self.redraw();
        }
        if self.display_check.is_some_and(|at| at <= now) {
            self.display_check = None;
            self.recenter();
        }
        if self.closing.is_some_and(|end| end <= now) {
            self.finish_close();
        }
        if self.deadline.is_some_and(|end| end <= now) {
            self.deadline = None;
            match self.hover_target() {
                Some(PanelMode::Mini) => {
                    self.refresh_suppression();
                    if !self.suppressed {
                        self.panel(PanelMode::Mini);
                    }
                }
                Some(PanelMode::Idle) => self.collapse(),
                _ => {}
            }
        }
    }

    fn current(&self) -> PanelMode {
        *self.mode.lock().unwrap()
    }

    fn panel_visible(&self) -> bool {
        matches!(self.current(), PanelMode::Mini | PanelMode::Expanded)
    }

    fn ringing(&self) -> bool {
        self.alarm.state == alarm::State::Ringing
    }

    fn closed(&self) -> bool {
        !self.suppressed
            && self.closing.is_none()
            && matches!(self.current(), PanelMode::Idle | PanelMode::Pill)
    }

    /// The seconds on the closed notch, while an alarm is counting down there.
    fn countdown(&self) -> Option<u64> {
        (self.alarm.state == alarm::State::Running && self.closed())
            .then(|| self.alarm.remaining().div_ceil(1_000))
    }

    fn next_second(&self) -> Option<Instant> {
        self.countdown()?;
        let wait = (self.alarm.remaining().checked_sub(1)?) % 1_000 + 1;
        Some(Instant::now() + Duration::from_millis(wait))
    }

    fn alarm(&mut self, alarm: alarm::Snapshot) {
        self.alarm = alarm;
        let _ = self.app.emit("alarm", alarm);
        if self.ringing() {
            self.deadline = None;
            if self
                .hud
                .as_ref()
                .is_some_and(|hud| !hud.value.kind.is_level())
            {
                self.hud = None;
            }
        }
        self.redraw();
    }

    fn set_mode(&self, mode: PanelMode) {
        *self.mode.lock().unwrap() = mode;
        let _ = self.app.emit("panel-mode", mode);
    }

    fn input(&mut self, event: Event) {
        match event {
            Event::Edge(edge) => {
                self.edge = edge;
                self.update_peek();
            }
            Event::Near(near) => {
                self.near = near;
                self.update_peek();
                return;
            }
            Event::Panel(inside) => self.over_panel = inside,
            Event::GlowClick
                if !self.suppressed
                    && matches!(
                        self.current(),
                        PanelMode::Idle | PanelMode::Pill | PanelMode::Mini
                    ) =>
            {
                return self.open_expanded()
            }
            Event::Outside if outside_dismisses(self.current(), self.pinned) => {
                return self.collapse()
            }
            Event::Foreground => {
                self.refresh_suppression();
                self.drop_suppressed_hud();
                if self.suppressed && !self.manual_open {
                    self.collapse();
                    self.finish_close();
                    self.cancel_pill();
                    if self.hud.is_none() && !self.ringing() {
                        self.overlay.hide();
                    }
                    self.update_glow_hit();
                } else {
                    self.redraw();
                }
                return;
            }
            Event::OpenPanel => return self.open_expanded(),
            Event::TogglePanel => {
                if matches!(self.current(), PanelMode::Mini | PanelMode::Expanded) {
                    return self.collapse();
                }
                return self.open_expanded();
            }
            Event::AlarmButton(snooze) => {
                if let Some(alarm) = self.app.try_state::<Alarm>() {
                    alarm.update(Some(if snooze {
                        alarm::Action::Snooze
                    } else {
                        alarm::Action::Stop
                    }));
                }
                return;
            }
            Event::Volume(key) => {
                if let Some(audio) = self.app.try_state::<Audio>() {
                    audio.volume_key(key);
                }
                return;
            }
            Event::NativeFlyout(window) => return self.native_flyout(window),
            Event::Brightness(amount) => {
                let app = self.app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Ok(level) = app.state::<Brightness>().step(amount) {
                        app.state::<Shell>().hud(Hud {
                            kind: HudKind::Brightness,
                            level,
                        });
                    }
                });
                return;
            }
            _ => return,
        }

        self.schedule_hover();
    }

    /// BERU looks out while the cursor is on the closed notch.
    /// With music playing the small player opens there instead.
    fn update_peek(&mut self) {
        let now = Instant::now();
        let out = (self.edge || self.near)
            && self.closed()
            && !self.track.playing
            && self.current() == PanelMode::Idle
            && !self.ringing()
            && self.alarm.state == alarm::State::Idle
            && self.download.is_none()
            && self.config.gesture(Gesture::Peek).is_some()
            && animations();
        if self.peek.as_ref().is_some_and(|peek| peek.out) == out {
            return;
        }
        let previous = self.peek.take();
        self.peek = Some(PeekState {
            out,
            since: now,
            from: previous.as_ref().map_or(0.0, |peek| peek.level(now)),
            appeared: previous.map_or(now, |peek| peek.appeared),
        });
        self.redraw();
    }

    /// Where BERU's eyes point to follow the cursor.
    fn look(&self, bounds: RECT, scale: f64) -> (f32, f32) {
        let mut cursor = POINT::default();
        if self.config.gesture(Gesture::Look).is_none()
            || unsafe { GetCursorPos(&mut cursor) }.is_err()
        {
            return (0.0, 0.0);
        }
        let x = (f64::from(cursor.x - (bounds.left + bounds.right) / 2) / scale) as f32;
        let y = (f64::from(cursor.y - bounds.top) / scale) as f32 - 20.0;
        let reach = x.hypot(y).max(1.0);
        let near = (reach / 60.0).min(1.0);
        (x / reach * 2.6 * near, y / reach * 2.0 * near)
    }

    fn hover_target(&self) -> Option<PanelMode> {
        hover_target(
            self.current(),
            self.edge,
            self.over_panel,
            self.pinned,
            self.track.playing,
        )
    }

    fn schedule_hover(&mut self) {
        // Reaching for Stop must not open the panel over it.
        if self.ringing() && matches!(self.current(), PanelMode::Idle | PanelMode::Pill) {
            self.deadline = None;
            return;
        }
        let wait = self.hover_target().map(|target| {
            if target == PanelMode::Mini {
                self.config.dwell_ms.into()
            } else {
                290
            }
        });
        self.deadline = wait.map(|ms| Instant::now() + Duration::from_millis(ms));
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Expand => self.open_expanded(),
            Action::Collapse => self.collapse(),
            Action::TogglePin => self.toggle_pin(),
            Action::Settings => self.settings(),
            Action::Configure => {
                let config = self.app.state::<Settings>().get();
                let resize = (self.config.panel_width, self.config.panel_height)
                    != (config.panel_width, config.panel_height);
                self.config = config;
                self.update_edge();
                self.refresh_suppression();
                self.drop_suppressed_hud();
                let _ = self.app.emit("config", &self.config);
                self.accent_at = Instant::now();
                self.redraw();
                if self.current() == PanelMode::Expanded {
                    if resize {
                        self.panel(PanelMode::Expanded);
                    }
                    self.watch(PanelMode::Expanded);
                }
            }
        }
    }

    fn ready(&mut self, label: &str) {
        if label == "settings" {
            let _ = self
                .app
                .emit_to("settings", "glow-color", self.glow_colors());
            return;
        }
        if label != "panel" {
            return;
        }
        self.panel_ready = true;
        let mode = self.current();
        if matches!(mode, PanelMode::Mini | PanelMode::Expanded) {
            if let Some(window) = self.app.get_webview_window(label) {
                self.show_panel(&window, mode, mode == PanelMode::Expanded);
            }
        }
    }

    fn prepare_panel(&mut self) -> tauri::Result<WebviewWindow> {
        if let Some(window) = self.app.get_webview_window("panel") {
            return Ok(window);
        }
        self.panel_ready = false;
        WebviewWindowBuilder::new(&self.app, "panel", WebviewUrl::App("index.html".into()))
            .title("BERU")
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .transparent(true)
            .visible(false)
            .focused(false)
            .focusable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()
    }

    fn show_panel(&mut self, window: &WebviewWindow, mode: PanelMode, focus: bool) {
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.set_focusable(mode == PanelMode::Expanded);
        if let Err(error) = window.show() {
            eprintln!("BERU show panel: {error}");
            self.collapse();
            return;
        }
        self.overlay.hide();
        self.watch(mode);
        let _ = self.app.emit("glow-color", self.glow_colors());
        if focus {
            let _ = window.set_focus();
        }
    }

    fn monitor(&self) -> Option<(RECT, f64)> {
        let monitor = self.app.primary_monitor().ok()??;
        let position = monitor.position();
        let size = monitor.size();
        Some((
            RECT {
                left: position.x,
                top: position.y,
                right: position.x + size.width as i32,
                bottom: position.y + size.height as i32,
            },
            monitor.scale_factor(),
        ))
    }

    fn update_edge(&mut self) {
        self.bounds = self.monitor();
        if let Some((bounds, scale)) = self.bounds {
            let center = (bounds.left + bounds.right) / 2;
            let half = (f64::from(self.config.hover_width) * scale / 2.0).round() as i32;
            let mut regions = self.regions.lock().unwrap();
            regions.edge = RECT {
                left: center - half,
                right: center + half,
                top: bounds.top,
                bottom: bounds.top + 1,
            };
        }
    }

    /// Moves BERU back to the top centre after the screen changed.
    fn recenter(&mut self) {
        self.update_edge();
        self.refresh_suppression();
        match self.current() {
            PanelMode::Expanded => self.panel(PanelMode::Expanded),
            PanelMode::Mini => self.collapse(),
            _ => {}
        }
        self.redraw();
    }

    fn update_glow_hit(&self) {
        let mode = self.current();
        let hit = self.bounds.and_then(|(bounds, scale)| {
            if self.suppressed
                || !matches!(mode, PanelMode::Idle | PanelMode::Pill | PanelMode::Mini)
                || self.hud.is_some()
                || self.ringing()
                || self.closing.is_some()
            {
                return None;
            }
            if mode == PanelMode::Idle {
                let tab = overlay::tab_hit(
                    bounds,
                    scale,
                    self.alarm.state != alarm::State::Idle,
                    self.download.is_some(),
                );
                if tab.is_some() {
                    return tab;
                }
                if self.peek.as_ref().is_some_and(|peek| peek.out) {
                    return Some(overlay::peek_hit(bounds, scale));
                }
            }
            (self.config.intensity > 0.0)
                .then(|| overlay::hit_rect(bounds, scale, mode, self.track.playing, &self.config))
        });
        let alarm = self
            .bounds
            .filter(|_| self.ringing() && self.hud.is_none())
            .map(|(bounds, scale)| overlay::alarm_hits(bounds, scale));
        let mut regions = self.regions.lock().unwrap();
        regions.glow = hit;
        regions.alarm = alarm;
    }

    fn refresh_suppression(&mut self) {
        self.suppressed = self.config.hide_fullscreen
            && self
                .bounds
                .is_some_and(|(bounds, _)| input::fullscreen(bounds));
    }

    fn cancel_pill(&mut self) {
        self.pill_until = None;
        if self.current() == PanelMode::Pill {
            self.set_mode(PanelMode::Idle);
        }
    }

    fn media(&mut self, track: Track, changed: bool) {
        let was_playing = self.track.playing;
        self.track = track;
        if self.track.playing && self.capture.is_none() {
            let signal = self.signal.clone();
            let queue = self.queue.clone();
            match Capture::start(move |frame| {
                let mut signal = signal.lock().unwrap();
                if signal.replace(frame).is_none() {
                    let _ = queue.send(Message::Frame);
                }
            }) {
                Ok(capture) => self.capture = Some(capture),
                Err(error) => eprintln!("BERU capture thread: {error}"),
            }
        } else if !self.track.playing {
            self.capture = None;
            self.cancel_pill();
        }
        if changed
            && self.track.playing
            && !self.suppressed
            && matches!(self.current(), PanelMode::Idle | PanelMode::Pill)
        {
            self.pill_until = Some(Instant::now() + Duration::from_secs(3));
            self.set_mode(PanelMode::Pill);
        }
        self.last_signal = Signal {
            fallback: true,
            ..Signal::default()
        };
        if self.track.playing != was_playing {
            self.update_peek();
            if self.edge {
                self.schedule_hover();
            }
        }
        self.redraw();
    }

    /// Levels and low battery stay visible over fullscreen apps. Other alerts do not.
    fn drop_suppressed_hud(&mut self) {
        if self.suppressed
            && self
                .hud
                .as_ref()
                .is_some_and(|hud| !hud.value.kind.over_fullscreen())
        {
            self.hud = None;
        }
    }

    /// Windows can show its flyout after BERU's, or without any level change.
    fn native_flyout(&mut self, window: usize) {
        let now = Instant::now();
        if let Some(pending) = &mut self.pending_hud {
            pending.retry_at = now;
        } else if self
            .hud
            .as_ref()
            .is_some_and(|hud| hud.value.kind.is_level())
        {
            native_flyout::hide(window);
        } else if let Some(level) = brightness::at_limit() {
            self.wait_for_native_hud(Hud {
                kind: HudKind::Brightness,
                level,
            });
        } else {
            self.unclaimed_flyout = Some((window, now + UNCLAIMED_FLYOUT_WAIT));
        }
    }

    /// Feeds the wave in the media view.
    fn publish_levels(&self, signal: Signal) {
        if self.track.playing && self.panel_visible() {
            let levels = (!signal.fallback).then_some(signal.bands);
            let _ = self.app.emit_to("panel", "audio-levels", levels);
        }
    }

    fn split(&mut self) {
        if self.panel_visible() {
            let _ = self.app.emit_to("panel", "split", ());
        } else if self.config.gesture(Gesture::Split).is_some() && animations() {
            self.show_hud(Hud {
                kind: HudKind::Split,
                level: 0,
            });
        }
    }

    fn show_hud(&mut self, hud: Hud) {
        if self.suppressed && !hud.kind.over_fullscreen() || self.ringing() && !hud.kind.is_level()
        {
            return;
        }
        self.pending_hud = None;
        let now = Instant::now();
        let appeared = self
            .hud
            .as_ref()
            .filter(|previous| {
                previous.value.kind == hud.kind
                    && previous.expires.saturating_duration_since(now) > Duration::from_millis(160)
            })
            .map_or(now, |previous| previous.appeared);
        self.hud = Some(ActiveHud {
            value: hud,
            appeared,
            expires: now
                + match hud.kind {
                    HudKind::Split => overlay::SPLIT_TIME,
                    kind if kind.is_level() => HUD_DURATION,
                    _ => ALERT_DURATION,
                },
        });
        self.render(self.last_signal);
    }

    fn wait_for_native_hud(&mut self, hud: Hud) {
        self.unclaimed_flyout = None;
        let now = Instant::now();
        let window = self.pending_hud.as_ref().and_then(|pending| pending.window);
        self.pending_hud = Some(PendingHud {
            hud,
            window,
            until: now + NATIVE_FLYOUT_WAIT,
            retry_at: now,
        });
    }

    fn check_native_hud(&mut self, now: Instant) {
        if !self
            .pending_hud
            .as_ref()
            .is_some_and(|pending| pending.retry_at <= now)
        {
            return;
        }
        let mut pending = self.pending_hud.take().unwrap();
        if let Some(window) = pending.window {
            if native_flyout::hidden(window) {
                self.show_hud(pending.hud);
                return;
            }
        } else {
            pending.window = native_flyout::hide_visible();
        }
        if now < pending.until {
            pending.retry_at = (now + Duration::from_millis(18)).min(pending.until);
            self.pending_hud = Some(pending);
        }
    }

    fn render(&mut self, signal: Signal) {
        let signal = if self.track.playing {
            signal
        } else {
            Signal {
                fallback: true,
                ..Signal::default()
            }
        };
        self.last_signal = signal;
        self.update_glow_hit();
        self.palette.update(
            &self.config,
            self.track.art.as_ref().map(|art| art.dominant),
            signal,
        );
        let now = Instant::now();
        let mode = self.current();
        if now >= self.accent_at {
            self.accent_at = now + Duration::from_millis(170);
            if matches!(mode, PanelMode::Mini | PanelMode::Expanded)
                || self.app.get_webview_window("settings").is_some()
            {
                let colors = self.glow_colors();
                if self.published_colors.as_ref() != Some(&colors) {
                    let _ = self.app.emit("glow-color", &colors);
                    self.published_colors = Some(colors);
                }
            }
        }
        if self.hud.is_none()
            && !self.ringing()
            && (self.suppressed
                || !matches!(mode, PanelMode::Idle | PanelMode::Pill)
                || self.closing.is_some())
        {
            self.peek = None;
            self.overlay.hide();
            return;
        }
        if now < self.draw_at {
            return;
        }
        self.draw_at = now + Duration::from_micros(33_334);
        if mode != PanelMode::Idle
            || self.ringing()
            || self.alarm.state != alarm::State::Idle
            || self.download.is_some()
            || self
                .peek
                .as_ref()
                .is_some_and(|peek| !peek.out && peek.level(now) <= 0.01)
        {
            self.peek = None;
        }
        if self.peek.is_some()
            || self
                .hud
                .as_ref()
                .is_some_and(|hud| hud.value.kind == HudKind::Split)
        {
            // These moves are smoother than the glow.
            self.draw_at = now + Duration::from_micros(16_667);
        }
        if let Some((bounds, scale)) = self.bounds {
            let pill = self.pill_until.map(|end| {
                let remaining = end.saturating_duration_since(now).as_secs_f32();
                ((3.0 - remaining) / 0.12)
                    .min(remaining / 0.23)
                    .clamp(0.0, 1.0)
            });
            let ringing = self.ringing().then(|| self.alarm.label());
            let result = self.overlay.draw(
                bounds,
                scale,
                Frame {
                    config: &self.config,
                    palette: &self.palette,
                    track: &self.track,
                    signal,
                    phase: now.duration_since(self.started).as_secs_f32(),
                    pill,
                    hud: self.hud.as_ref().map(|hud| {
                        let elapsed = now.saturating_duration_since(hud.appeared).as_secs_f32();
                        let remaining = hud.expires.saturating_duration_since(now).as_secs_f32();
                        (
                            hud.value,
                            (elapsed / 0.085).min(remaining / 0.16).clamp(0.0, 1.0),
                            elapsed,
                        )
                    }),
                    downloaded: &self.downloaded,
                    alarm: (self.alarm.state != alarm::State::Idle).then(|| {
                        (
                            self.alarm.remaining().div_ceil(1_000),
                            self.alarm.state == alarm::State::Paused,
                        )
                    }),
                    ringing: ringing.as_deref(),
                    download: self.download.as_ref(),
                    peek: self.peek.as_ref().map(|peek| Peek {
                        out: peek.level(now),
                        elapsed: now.saturating_duration_since(peek.appeared).as_secs_f32(),
                        look: self.look(bounds, scale),
                    }),
                    moving: animations(),
                },
            );
            if result.is_err() {
                self.overlay.hide();
            }
        }
    }

    fn glow_colors(&self) -> GlowColors {
        GlowColors {
            accent: color::hex(self.palette.center()),
            music_color: self.palette.music_color().map(color::hex),
        }
    }

    fn redraw(&mut self) {
        if Instant::now() < self.draw_at {
            self.hud_redraw = true;
        } else {
            self.hud_redraw = false;
            self.render(self.last_signal);
        }
    }

    fn toggle_pin(&mut self) {
        if matches!(self.current(), PanelMode::Mini | PanelMode::Expanded) {
            self.pinned = !self.pinned;
            self.schedule_hover();
            let _ = self.app.emit("panel-pin", self.pinned);
        }
    }

    fn collapse(&mut self) {
        self.deadline = None;
        self.manual_open = false;
        self.measured_height = None;
        self.over_panel = false;
        if self.pinned {
            self.pinned = false;
            let _ = self.app.emit("panel-pin", false);
        }
        self.regions.lock().unwrap().panel = None;
        if !matches!(self.current(), PanelMode::Mini | PanelMode::Expanded) {
            return;
        }
        self.set_mode(PanelMode::Idle);
        self.watch(PanelMode::Idle);
        if let Some(window) = self
            .app
            .get_webview_window("panel")
            .filter(|_| self.panel_ready)
        {
            let _ = window.set_ignore_cursor_events(true);
            self.closing = Some(Instant::now() + Duration::from_millis(170));
            self.update_glow_hit();
        } else {
            self.redraw();
        }
    }

    fn finish_close(&mut self) {
        if self.closing.take().is_some() {
            if let Some(window) = self.app.get_webview_window("panel") {
                let _ = window.hide();
            }
            self.redraw();
        }
    }

    fn open_expanded(&mut self) {
        self.manual_open = true;
        self.panel(PanelMode::Expanded);
    }

    fn panel(&mut self, mode: PanelMode) {
        let Some((bounds, scale)) = self.monitor() else {
            return;
        };
        self.closing = None;
        self.pill_until = None;
        self.peek = None;
        if self
            .hud
            .as_ref()
            .is_some_and(|hud| hud.value.kind == HudKind::Split)
        {
            self.hud = None;
        }
        let mini = mode == PanelMode::Mini;
        if self.current() != mode {
            self.measured_height = None;
        }
        let (width, height) = if mini {
            (MINI_WIDTH, MINI_HEIGHT)
        } else {
            (self.config.panel_width, self.config.panel_height)
        };
        let height = self
            .measured_height
            .map_or(height, |measured| measured.clamp(48, height));
        let pixels = |length| (f64::from(length) * scale).round() as i32;
        let width = pixels(width).min(bounds.right - bounds.left);
        let height = pixels(height)
            .min(bounds.bottom - bounds.top - pixels(45))
            .max(1);
        let left = centered(bounds, width);
        let top = bounds.top;
        self.deadline = None;
        self.regions.lock().unwrap().panel = Some(RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        });

        let needs_focus = !mini && self.current() != PanelMode::Expanded;
        self.set_mode(mode);
        self.update_glow_hit();
        match self.prepare_panel() {
            Ok(window) => {
                let _ = window.set_position(PhysicalPosition::new(left, top));
                let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
                if self.panel_ready {
                    self.show_panel(&window, mode, needs_focus);
                }
            }
            Err(error) => {
                eprintln!("BERU panel: {error}");
                self.collapse();
            }
        }
    }

    fn resize_panel(&mut self, height: u32) {
        let maximum = match self.current() {
            PanelMode::Mini => MINI_HEIGHT,
            PanelMode::Expanded => self.config.panel_height,
            _ => return,
        };
        let (Some((bounds, scale)), Some(window)) =
            (self.bounds, self.app.get_webview_window("panel"))
        else {
            return;
        };
        let mut regions = self.regions.lock().unwrap();
        let Some(mut panel) = regions.panel else {
            return;
        };
        let logical_height = height.clamp(48, maximum);
        self.measured_height = Some(logical_height);
        let height = (f64::from(logical_height) * scale).ceil() as i32;
        let bottom = (panel.top + height).min(bounds.bottom - (45.0 * scale).round() as i32);
        if bottom > panel.top && bottom != panel.bottom {
            panel.bottom = bottom;
            regions.panel = Some(panel);
            drop(regions);
            let _ = window.set_size(PhysicalSize::new(
                (panel.right - panel.left) as u32,
                (bottom - panel.top) as u32,
            ));
        }
    }

    fn watch(&self, mode: PanelMode) {
        if let Some(stats) = self.app.try_state::<Stats>() {
            stats.show(matches!(mode, PanelMode::Mini | PanelMode::Expanded));
        }
        if let Some(bluetooth) = self.app.try_state::<Bluetooth>() {
            bluetooth.show(mode == PanelMode::Expanded && self.config.has(Module::Bluetooth));
        }
        if let Some(audio) = self.app.try_state::<Audio>() {
            audio.show(
                mode == PanelMode::Expanded
                    && (self.config.has(Module::Mixer) || self.config.has(Module::Output)),
            );
        }
    }

    fn settings(&mut self) {
        self.collapse();
        self.finish_close();
        self.published_colors = None;
        if let Some(window) = self.app.get_webview_window("settings") {
            let _ = window.set_focus();
            return;
        }
        if let Err(error) = WebviewWindowBuilder::new(
            &self.app,
            "settings",
            WebviewUrl::App("index.html?view=settings".into()),
        )
        .title("BERU Settings")
        .inner_size(760.0, 650.0)
        .min_inner_size(420.0, 400.0)
        .center()
        .build()
        {
            eprintln!("BERU settings: {error}");
        }
    }
}

fn outside_dismisses(mode: PanelMode, pinned: bool) -> bool {
    !pinned && matches!(mode, PanelMode::Mini | PanelMode::Expanded)
}

/// The small player: the song-change pill and its two shoulders. It is 65 tall,
/// and the rest is room for an error line.
const MINI_WIDTH: u32 = 372;
const MINI_HEIGHT: u32 = 110;

/// The left edge that puts something `width` wide in the middle of the screen.
fn centered(bounds: RECT, width: i32) -> i32 {
    (bounds.left + bounds.right - width) / 2
}

fn hover_target(
    mode: PanelMode,
    edge: bool,
    panel: bool,
    pinned: bool,
    playing: bool,
) -> Option<PanelMode> {
    match mode {
        PanelMode::Idle | PanelMode::Pill if edge && playing => Some(PanelMode::Mini),
        PanelMode::Mini if !edge && !panel && !pinned => Some(PanelMode::Idle),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_and_glow_stay_centered_on_every_resolution() {
        for (right, bottom, scale) in [(1920, 1080, 1.0), (1280, 720, 1.0), (1920, 1080, 1.5)] {
            let bounds = RECT {
                left: 0,
                top: 0,
                right,
                bottom,
            };
            let width = (620.0 * scale) as i32;
            assert_eq!(centered(bounds, width) * 2 + width, right);
            let glow = overlay::hit_rect(bounds, scale, PanelMode::Idle, false, &Config::default());
            assert_eq!(glow.left + glow.right, right);
        }
    }

    #[test]
    fn hover_can_interrupt_idle_and_track_pill() {
        for mode in [PanelMode::Idle, PanelMode::Pill] {
            assert!(hover_target(mode, true, false, false, true) == Some(PanelMode::Mini));
            assert!(hover_target(mode, false, false, false, true).is_none());
        }
    }

    #[test]
    fn hover_opens_nothing_without_music_and_pausing_keeps_the_player() {
        for mode in [PanelMode::Idle, PanelMode::Pill, PanelMode::Mini] {
            assert!(hover_target(mode, true, false, false, false).is_none());
        }
        assert!(hover_target(PanelMode::Mini, false, false, false, false) == Some(PanelMode::Idle));
    }

    #[test]
    fn mini_holds_at_edge_or_inside_panel_and_collapses_after_leaving() {
        assert!(hover_target(PanelMode::Mini, true, false, false, true).is_none());
        assert!(hover_target(PanelMode::Mini, false, true, false, true).is_none());
        assert!(hover_target(PanelMode::Mini, false, false, false, true) == Some(PanelMode::Idle));
    }

    #[test]
    fn pin_holds_mini_and_expanded_when_the_pointer_leaves() {
        assert!(hover_target(PanelMode::Mini, false, false, true, true).is_none());
        for mode in [PanelMode::Mini, PanelMode::Expanded] {
            assert!(outside_dismisses(mode, false));
            assert!(!outside_dismisses(mode, true));
        }
    }

    #[test]
    fn leaving_expanded_does_not_collapse_it() {
        assert!(hover_target(PanelMode::Expanded, true, false, false, true).is_none());
        assert!(hover_target(PanelMode::Expanded, false, false, false, true).is_none());
    }
}
