//! Starts and controls DuoView, the second screen app, through its named pipe.
use crate::desktop::Shell;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, ErrorKind, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

const PIPE: &str = r"\\.\pipe\DuoView.Command";
const CHECK_EVERY: Duration = Duration::from_secs(2);
const CHECK_WHILE_STARTING: Duration = Duration::from_millis(250);
const START_LIMIT: Duration = Duration::from_secs(20);

/// The pipe's owner may learn who BERU is, but cannot act as BERU.
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
const PIPE_BUSY: i32 = 231;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Stopped,
    Starting,
    /// DuoView runs, but its second screen is off.
    Off,
    /// The second screen waits for an iPad.
    Waiting,
    Streaming,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    state: State,
    #[serde(default)]
    sound_on_viewer: bool,
    /// Whether touches on the iPad count. An older DuoView does not say, and always takes them.
    #[serde(default = "touch_on")]
    touch: bool,
    /// The picture settings. An older DuoView does not have them.
    #[serde(default)]
    resolution: Option<String>,
    #[serde(default)]
    quality: Option<String>,
    #[serde(default)]
    fps: Option<u32>,
}

/// What DuoView used in the last second.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// A share of the whole laptop.
    cpu_percent: f64,
    memory_mb: f64,
    stream: Option<Stream>,
    network: Option<Network>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stream {
    width: u32,
    height: u32,
    fps: f64,
    mbps: f64,
    max_mbps: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Network {
    round_trip_ms: f64,
    loss_percent: f64,
}

fn touch_on() -> bool {
    true
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            state: State::Stopped,
            sound_on_viewer: false,
            touch: true,
            resolution: None,
            quality: None,
            fps: None,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start,
    Open,
    Quit,
    SoundLaptop,
    SoundViewer,
    TouchOn,
    TouchOff,
    ResolutionLarge,
    ResolutionBalanced,
    ResolutionSharp,
    QualityLow,
    QualityStandard,
    QualityHigh,
    #[serde(rename = "fps_30")]
    Fps30,
    #[serde(rename = "fps_60")]
    Fps60,
}

pub struct DuoView {
    app: AppHandle,
    shell: Shell,
    now: Arc<Mutex<(Snapshot, Option<Instant>)>>,
}

impl DuoView {
    pub fn start(app: AppHandle, shell: Shell) -> io::Result<Self> {
        let duoview = Self {
            app,
            shell,
            now: Arc::default(),
        };
        let watcher = Self {
            app: duoview.app.clone(),
            shell: duoview.shell.clone(),
            now: duoview.now.clone(),
        };
        thread::Builder::new()
            .name("beru-duoview".into())
            .spawn(move || watcher.watch())?;
        Ok(duoview)
    }

    pub fn get(&self) -> Snapshot {
        self.now.lock().unwrap().0.clone()
    }

    /// Nothing while DuoView is busy, closing, or too old to say.
    pub fn usage(&self) -> Option<Usage> {
        send(PIPE, "usage").ok().and_then(|answer| usage(&answer))
    }

    pub fn apply(&self, action: Action) -> Result<(), String> {
        let command = match action {
            Action::Start => return self.launch(),
            Action::Open => {
                // Windows only lets DuoView come to the front if BERU allows it.
                let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
                "open"
            }
            Action::Quit => "quit",
            Action::SoundLaptop => "sound laptop",
            Action::SoundViewer => "sound viewer",
            Action::TouchOn => "touch on",
            Action::TouchOff => "touch off",
            Action::ResolutionLarge => "resolution large",
            Action::ResolutionBalanced => "resolution balanced",
            Action::ResolutionSharp => "resolution sharp",
            Action::QualityLow => "quality low",
            Action::QualityStandard => "quality standard",
            Action::QualityHigh => "quality high",
            Action::Fps30 => "fps 30",
            Action::Fps60 => "fps 60",
        };
        send(PIPE, command)
            .map(drop)
            .map_err(|error| match error.kind() {
                ErrorKind::Unsupported => "This DuoView cannot do that yet. Update it.".into(),
                _ => "DuoView did not answer.".into(),
            })
    }

    fn launch(&self) -> Result<(), String> {
        if matches!(connect(PIPE), Err(error) if error.kind() == ErrorKind::PermissionDenied) {
            return Err("This DuoView is too old for BERU. Update it and open it once.".into());
        }
        let program = std::env::var_os("LOCALAPPDATA")
            .and_then(|folder| program(&PathBuf::from(folder).join(r"DuoView\path.txt")))
            .or_else(|| installed(std::env::var_os("ProgramFiles")?.as_ref()))
            .ok_or(
                "BERU cannot find DuoView. Get it at github.com/G-man90/DuoView/releases/latest",
            )?;
        {
            let mut now = self.now.lock().unwrap();
            if now.0.state != State::Stopped {
                return Ok(());
            }
            now.0.state = State::Starting;
            now.1 = Some(Instant::now());
        }
        let started = Command::new(&program)
            .current_dir(program.parent().unwrap_or(Path::new(".")))
            .spawn();
        if let Err(error) = started {
            self.update(Snapshot::default());
            return Err(format!("DuoView could not start: {error}"));
        }
        let _ = self.app.emit("duoview", self.get());
        self.shell.split();
        Ok(())
    }

    fn update(&self, snapshot: Snapshot) {
        let mut now = self.now.lock().unwrap();
        now.1 = None;
        if now.0 != snapshot {
            now.0 = snapshot.clone();
            let _ = self.app.emit("duoview", snapshot);
        }
    }

    fn watch(&self) {
        // DuoView can already be running when BERU opens. That is not a start.
        let mut was_stopped = false;
        loop {
            match connect(PIPE).and_then(subscribe) {
                Ok(lines) => {
                    let starting = self.get().state == State::Starting;
                    let mut first = was_stopped && !starting;
                    follow(lines, |snapshot| {
                        self.update(snapshot);
                        if std::mem::take(&mut first) {
                            self.shell.split();
                        }
                    });
                    self.update(Snapshot::default());
                    was_stopped = true;
                }
                Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => {}
                Err(_) => {
                    was_stopped = true;
                    let started = self.now.lock().unwrap().1;
                    if started.is_none_or(|start| start.elapsed() > START_LIMIT) {
                        self.update(Snapshot::default());
                    }
                }
            }
            thread::sleep(if self.get().state == State::Starting {
                CHECK_WHILE_STARTING
            } else {
                CHECK_EVERY
            });
        }
    }
}

fn connect(pipe: &str) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pipe)
}

fn subscribe(mut pipe: File) -> io::Result<BufReader<File>> {
    pipe.write_all(b"watch\n")?;
    Ok(BufReader::new(pipe))
}

/// Reports every state DuoView sends, until DuoView closes the pipe.
fn follow(lines: impl BufRead, mut change: impl FnMut(Snapshot)) {
    for line in lines.lines().map_while(Result::ok) {
        if let Ok(snapshot) = serde_json::from_str(&line) {
            change(snapshot);
        }
    }
}

fn send(pipe: &str, command: &str) -> io::Result<String> {
    let mut attempts = 0;
    let mut pipe = loop {
        match connect(pipe) {
            // Another command is using the pipe right now.
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) && attempts < 20 => {
                attempts += 1;
                thread::sleep(Duration::from_millis(50));
            }
            result => break result?,
        }
    };
    pipe.write_all(format!("{command}\n").as_bytes())?;
    // The answer says that DuoView has read the command. Quitting can close the pipe first.
    let mut answer = String::new();
    match BufReader::new(pipe).read_line(&mut answer) {
        Ok(_) if refused(&answer) => Err(ErrorKind::Unsupported.into()),
        Ok(0) if command != "quit" => Err(ErrorKind::UnexpectedEof.into()),
        Err(error) if command != "quit" => Err(error),
        _ => Ok(answer),
    }
}

fn usage(answer: &str) -> Option<Usage> {
    let mut answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    serde_json::from_value(answer.get_mut("usage")?.take()).ok()
}

/// DuoView answers a command it does not know with an "error" field.
fn refused(answer: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(answer)
        .is_ok_and(|answer| answer.get("error").is_some_and(|error| !error.is_null()))
}

/// DuoView writes down where it is each time it opens.
fn program(note: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(note).ok()?;
    let path = PathBuf::from(text.trim_start_matches('\u{feff}').trim());
    let is_exe = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    (path.is_absolute() && is_exe && path.is_file()).then_some(path)
}

/// Where DuoView's installer puts it. Until its first run there is no note.
fn installed(programs: &Path) -> Option<PathBuf> {
    let path = programs.join(r"DuoView\DuoView.exe");
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_states_and_skips_lines_it_does_not_know() {
        let lines = concat!(
            r#"{"version":1,"state":"off","soundOnViewer":false}"#,
            "\nnot json\n",
            r#"{"version":2,"state":"dancing"}"#,
            "\n",
            r#"{"version":2,"state":"waiting","new":[1]}"#,
            "\r\n",
            r#"{"version":1,"state":"streaming","soundOnViewer":true}"#,
            "\n"
        );
        let mut seen = Vec::new();
        follow(lines.as_bytes(), |snapshot| {
            seen.push((snapshot.state, snapshot.sound_on_viewer))
        });
        assert_eq!(
            seen,
            [
                (State::Off, false),
                (State::Waiting, false),
                (State::Streaming, true)
            ]
        );
    }

    #[test]
    fn touch_is_on_unless_duoview_says_otherwise() {
        let read = |line| serde_json::from_str::<Snapshot>(line).unwrap().touch;
        assert!(read(r#"{"version":1,"state":"streaming"}"#));
        assert!(!read(r#"{"version":1,"state":"streaming","touch":false}"#));
    }

    #[test]
    fn reads_picture_settings_and_usage_only_when_duoview_has_them() {
        let read = |line| serde_json::from_str::<Snapshot>(line).unwrap();
        assert_eq!(read(r#"{"state":"streaming"}"#).resolution, None);
        let new = read(r#"{"state":"streaming","resolution":"sharp","quality":"low","fps":30}"#);
        assert_eq!(new.resolution.as_deref(), Some("sharp"));
        assert_eq!((new.quality.as_deref(), new.fps), (Some("low"), Some(30)));

        let full = r#"{"state":"streaming","usage":{"cpuPercent":5.4,"memoryMb":176,"stream":{"width":1440,"height":1080,"fps":58.7,"mbps":7.8,"maxMbps":8},"network":null}}"#;
        let full = usage(full).unwrap();
        assert_eq!((full.memory_mb, full.stream.unwrap().max_mbps), (176., 8.));
        assert!(full.network.is_none());
        assert!(usage(r#"{"state":"streaming","error":"unknown command"}"#).is_none());
    }

    #[test]
    fn picture_actions_match_the_names_the_panel_sends() {
        for name in ["resolution_large", "quality_standard", "fps_30", "fps_60"] {
            assert!(
                serde_json::from_value::<Action>(name.into()).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn notices_a_refused_command() {
        assert!(refused(r#"{"state":"waiting","error":"unknown command"}"#));
        assert!(!refused(r#"{"state":"waiting","error":null}"#));
        assert!(!refused(r#"{"state":"waiting"}"#) && !refused(""));
    }

    #[test]
    fn only_starts_a_program_that_exists() {
        let folder = std::env::temp_dir().join(format!("beru-duoview-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (note, exe) = (folder.join("path.txt"), folder.join("DuoView.exe"));
        assert_eq!(program(&note), None);
        fs::write(&note, format!("\u{feff}{}\r\n", exe.display())).unwrap();
        assert_eq!(program(&note), None);
        fs::write(&exe, "").unwrap();
        assert_eq!(program(&note), Some(exe));
        fs::write(&note, note.display().to_string()).unwrap();
        assert_eq!(program(&note), None);

        let setup = folder.join(r"DuoView\DuoView.exe");
        assert_eq!(installed(&folder), None);
        fs::create_dir_all(setup.parent().unwrap()).unwrap();
        fs::write(&setup, "").unwrap();
        assert_eq!(installed(&folder), Some(setup));
        fs::remove_dir_all(&folder).unwrap();
    }
}
