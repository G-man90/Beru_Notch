use crate::{art::Art, desktop::Shell};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::{Error, Result as WinResult},
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::*,
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

type Session = GlobalSystemMediaTransportControlsSession;
type ManagerHandle = GlobalSystemMediaTransportControlsSessionManager;
const TICKS: f64 = 10_000_000.0;

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source: String,
    pub sources: Vec<String>,
    pub preferred_source: Option<String>,
    pub playing: bool,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
    pub start: f64,
    pub end: f64,
    pub position: f64,
    pub rate: f64,
    pub updated_at: u64,
    pub cover: Option<Arc<str>>,
    pub album_color: Option<String>,
    #[serde(skip)]
    pub art: Option<Arc<Art>>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Control {
    Toggle,
    Next,
    Previous,
    Seek { seconds: f64 },
    Source { id: Option<String> },
}

enum Event {
    Session,
    Properties,
    Playback,
    Timeline,
    Command(Control, Sender<Result<(), String>>),
}

pub struct Media {
    queue: Sender<Event>,
    snapshot: Arc<Mutex<Track>>,
}

impl Media {
    pub fn start(app: AppHandle, shell: Shell) -> Result<Self, std::io::Error> {
        let (queue, events) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(Track::default()));
        let worker_queue = queue.clone();
        let worker_snapshot = snapshot.clone();
        thread::Builder::new()
            .name("beru-media".into())
            .spawn(move || {
                if let Err(error) = monitor(&app, &shell, worker_queue, events, worker_snapshot) {
                    eprintln!("BERU media: {error}");
                }
            })?;
        Ok(Self { queue, snapshot })
    }

    pub fn get(&self) -> Track {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn control(&self, action: Control) -> Result<(), String> {
        let (reply, receive) = mpsc::channel();
        self.queue
            .send(Event::Command(action, reply))
            .map_err(|_| "Windows media service is unavailable")?;
        receive
            .recv()
            .map_err(|_| "Windows media service is unavailable")?
    }
}

struct Subscriptions {
    session: Session,
    properties: Option<EventRegistrationToken>,
    playback: Option<EventRegistrationToken>,
    timeline: Option<EventRegistrationToken>,
}

impl Subscriptions {
    fn new(session: Session, queue: &Sender<Event>) -> Self {
        let send = queue.clone();
        let properties = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = send.send(Event::Properties);
                Ok(())
            }))
            .ok();
        let send = queue.clone();
        let playback = session
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                let _ = send.send(Event::Playback);
                Ok(())
            }))
            .ok();
        let send = queue.clone();
        let timeline = session
            .TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = send.send(Event::Timeline);
                Ok(())
            }))
            .ok();
        Self {
            session,
            properties,
            playback,
            timeline,
        }
    }
}

impl Drop for Subscriptions {
    fn drop(&mut self) {
        if let Some(token) = self.properties {
            let _ = self.session.RemoveMediaPropertiesChanged(token);
        }
        if let Some(token) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(token);
        }
        if let Some(token) = self.timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(token);
        }
    }
}

fn monitor(
    app: &AppHandle,
    shell: &Shell,
    queue: Sender<Event>,
    events: Receiver<Event>,
    snapshot: Arc<Mutex<Track>>,
) -> WinResult<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }
    let _apartment = Apartment;
    let manager = ManagerHandle::RequestAsync()?.get()?;
    let send = queue.clone();
    let current = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = send.send(Event::Session);
        Ok(())
    }))?;
    let send = queue.clone();
    let sessions = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = send.send(Event::Session);
        Ok(())
    }))?;
    let mut subscriptions: Option<Subscriptions> = None;
    let mut track = Track::default();
    let mut preferred_source = None;
    let _ = queue.send(Event::Session);

    for event in events {
        let session_changed = matches!(event, Event::Session);
        let mut properties = matches!(event, Event::Properties);
        let mut playback = matches!(event, Event::Playback);
        let mut timeline = matches!(event, Event::Timeline | Event::Playback | Event::Properties);
        let previous_playing = track.playing;
        let previous_key = (
            track.source.clone(),
            track.title.clone(),
            track.artist.clone(),
        );
        let mut selection_reply = None;
        match event {
            Event::Command(Control::Source { id }, reply) => selection_reply = Some((id, reply)),
            Event::Command(action, reply) => {
                let result = subscriptions
                    .as_ref()
                    .ok_or_else(|| "No Windows media session".to_owned())
                    .and_then(|active| control(&active.session, action, &track));
                playback = result.is_ok();
                timeline = playback;
                let _ = reply.send(result);
            }
            _ => {}
        }

        let mut reply_after_update = None;
        if session_changed || selection_reply.is_some() {
            let current = manager.GetCurrentSession().ok();
            let mut sessions: Vec<_> = manager
                .GetSessions()
                .into_iter()
                .flat_map(|sessions| sessions.into_iter())
                .filter_map(|session| source_id(&session).map(|id| (id, session)))
                .collect();
            if let Some((id, session)) = current
                .as_ref()
                .and_then(|session| source_id(session).map(|id| (id, session)))
            {
                if !sessions.iter().any(|(_, item)| item == session) {
                    sessions.push((id, session.clone()));
                }
            }
            let mut sources: Vec<_> = sessions.iter().map(|(id, _)| id.clone()).collect();
            sources.sort_unstable();
            sources.dedup();
            if let Some((requested, reply)) = selection_reply {
                if requested.as_ref().is_some_and(|id| !sources.contains(id)) {
                    let _ = reply.send(Err(
                        "That Windows media source is no longer available".into()
                    ));
                } else {
                    preferred_source = requested;
                    reply_after_update = Some(reply);
                }
            }
            if preferred_source
                .as_ref()
                .is_some_and(|id| !sources.contains(id))
            {
                preferred_source = None;
            }
            let session = preferred_source
                .as_ref()
                .and_then(|id| {
                    current
                        .as_ref()
                        .filter(|session| source_id(session).as_ref() == Some(id))
                        .or_else(|| {
                            subscriptions
                                .as_ref()
                                .map(|active| &active.session)
                                .filter(|active| {
                                    sessions
                                        .iter()
                                        .any(|(source, item)| source == id && item == *active)
                                })
                        })
                        .or_else(|| {
                            sessions
                                .iter()
                                .find(|(source, _)| source == id)
                                .map(|(_, item)| item)
                        })
                })
                .cloned()
                .or(current);
            if subscriptions.as_ref().map(|active| &active.session) != session.as_ref() {
                subscriptions = session.map(|session| Subscriptions::new(session, &queue));
                track = Track::default();
                properties = true;
                playback = true;
                timeline = true;
            }
            track.sources = sources;
            track.preferred_source.clone_from(&preferred_source);
        }

        if let Some(active) = &subscriptions {
            if properties {
                refresh_metadata(&active.session, &mut track);
            }
            if playback {
                refresh_playback(&active.session, &mut track);
            }
            if timeline {
                refresh_timeline(&active.session, &mut track);
            }
        }
        let changed = !track.title.is_empty()
            && (
                track.source.as_str(),
                track.title.as_str(),
                track.artist.as_str(),
            ) != (
                previous_key.0.as_str(),
                previous_key.1.as_str(),
                previous_key.2.as_str(),
            );
        *snapshot.lock().unwrap() = track.clone();
        if changed || properties || track.playing != previous_playing {
            shell.media(track.clone(), changed);
        }
        if ["panel", "player", "settings"]
            .into_iter()
            .any(|label| app.get_webview_window(label).is_some())
        {
            let _ = app.emit("media", &track);
        }
        if let Some(reply) = reply_after_update {
            let _ = reply.send(Ok(()));
        }
    }
    let _ = manager.RemoveCurrentSessionChanged(current);
    let _ = manager.RemoveSessionsChanged(sessions);
    Ok(())
}

fn source_id(session: &Session) -> Option<String> {
    session
        .SourceAppUserModelId()
        .ok()
        .map(|value| value.to_string_lossy())
        .filter(|id| !id.is_empty())
}

fn refresh_metadata(session: &Session, track: &mut Track) {
    track.source = source_id(session).unwrap_or_default();
    if let Ok(properties) = session
        .TryGetMediaPropertiesAsync()
        .and_then(|operation| operation.get())
    {
        track.title = properties
            .Title()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        track.artist = properties
            .Artist()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        track.album = properties
            .AlbumTitle()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        let art = properties
            .Thumbnail()
            .ok()
            .and_then(|thumbnail| thumbnail_art(&thumbnail).ok().flatten());
        track.cover = art.as_ref().map(|art| Arc::from(art.data_uri()));
        track.album_color = art.as_ref().map(|art| crate::color::hex(art.dominant));
        track.art = art.map(Arc::new);
    } else {
        track.title.clear();
        track.artist.clear();
        track.album.clear();
        track.art = None;
        track.cover = None;
        track.album_color = None;
    }
}

fn thumbnail_art(thumbnail: &IRandomAccessStreamReference) -> WinResult<Option<Art>> {
    let stream = thumbnail.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > 12 * 1024 * 1024 {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let count = reader.LoadAsync(size as u32)?.get()?;
    let mut encoded = vec![0; count as usize];
    reader.ReadBytes(&mut encoded)?;
    Ok(Some(Art::decode(&encoded)?))
}

fn refresh_playback(session: &Session, track: &mut Track) {
    if let Ok(info) = session.GetPlaybackInfo() {
        track.playing = info.PlaybackStatus().is_ok_and(|status| {
            status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
        });
        track.rate = info
            .PlaybackRate()
            .and_then(|rate| rate.Value())
            .unwrap_or(1.0);
        if let Ok(controls) = info.Controls() {
            track.can_toggle = controls.IsPlayPauseToggleEnabled().unwrap_or(false)
                || controls.IsPlayEnabled().unwrap_or(false)
                || controls.IsPauseEnabled().unwrap_or(false);
            track.can_next = controls.IsNextEnabled().unwrap_or(false);
            track.can_previous = controls.IsPreviousEnabled().unwrap_or(false);
            track.can_seek = controls.IsPlaybackPositionEnabled().unwrap_or(false);
        }
    }
}

fn refresh_timeline(session: &Session, track: &mut Track) {
    if let Ok(timeline) = session.GetTimelineProperties() {
        track.start = timeline
            .StartTime()
            .map(|time| time.Duration as f64 / TICKS)
            .unwrap_or(0.0);
        track.end = timeline
            .EndTime()
            .map(|time| time.Duration as f64 / TICKS)
            .unwrap_or(0.0);
        track.position = timeline
            .Position()
            .map(|time| time.Duration as f64 / TICKS)
            .unwrap_or(track.start);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let updated = timeline
            .LastUpdatedTime()
            .ok()
            .and_then(|time| u64::try_from(time.UniversalTime / 10_000 - 11_644_473_600_000).ok())
            .filter(|&time| time > 0 && time <= now)
            .unwrap_or(now);
        track.updated_at = if track.playing { updated } else { now };
    }
}

fn control(session: &Session, action: Control, track: &Track) -> Result<(), String> {
    let result = match action {
        Control::Toggle if track.playing => session.TryPauseAsync(),
        Control::Toggle => session.TryPlayAsync(),
        Control::Next => session.TrySkipNextAsync(),
        Control::Previous => session.TrySkipPreviousAsync(),
        Control::Seek { seconds }
            if seconds.is_finite() && track.can_seek && track.end > track.start =>
        {
            session.TryChangePlaybackPositionAsync(
                (seconds.clamp(track.start, track.end) * TICKS) as i64,
            )
        }
        Control::Seek { .. } => {
            return Err("This Windows media session does not support seeking".into())
        }
        Control::Source { .. } => {
            return Err("Media sources are handled by the session manager".into())
        }
    };
    match result
        .and_then(|operation| operation.get())
        .map_err(|error: Error| error.to_string())?
    {
        true => Ok(()),
        false => Err("The media app declined the action".into()),
    }
}
