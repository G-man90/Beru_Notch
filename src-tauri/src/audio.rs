use crate::{
    desktop::Shell,
    input::{self, VolumeKey},
    overlay::{Hud, HudKind},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    path::Path,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
};
use tauri::{AppHandle, Emitter};
use windows::{
    core::{implement, Error, IUnknown, Interface, Result, GUID, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::{CloseHandle, BOOL},
        Media::Audio::{Endpoints::*, *},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, COINIT_MULTITHREADED,
                STGM_READ,
            },
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::Shell::PropertiesSystem::PROPERTYKEY,
    },
};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    default_output: String,
    outputs: Vec<Output>,
    sessions: Vec<SessionInfo>,
    master: Option<f32>,
}

#[derive(Clone, Serialize)]
struct Output {
    id: String,
    name: String,
}

#[derive(Clone, Serialize)]
struct SessionInfo {
    id: String,
    name: String,
    volume: f32,
    muted: bool,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Output { id: String },
    Volume { id: String, volume: f32 },
    Mute { id: String, muted: bool },
}

enum Event {
    Show(bool),
    Device { changed_default: bool },
    Sessions,
    Volume,
    Key(VolumeKey),
    Master(Hud, bool),
    Command(Request, Sender<std::result::Result<(), String>>),
}

pub struct Audio {
    queue: Sender<Event>,
    snapshot: Arc<Mutex<Snapshot>>,
}

impl Audio {
    pub fn start(app: AppHandle, shell: Shell) -> std::io::Result<Self> {
        let (queue, events) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let worker_queue = queue.clone();
        let worker_snapshot = snapshot.clone();
        thread::Builder::new()
            .name("beru-audio".into())
            .spawn(move || {
                if let Err(error) = run(app, shell, events, worker_queue, worker_snapshot) {
                    eprintln!("BERU audio: {error}");
                }
            })?;
        Ok(Self { queue, snapshot })
    }

    pub fn volume_key(&self, key: VolumeKey) {
        let _ = self.queue.send(Event::Key(key));
    }

    pub fn show(&self, visible: bool) {
        let _ = self.queue.send(Event::Show(visible));
    }

    pub fn get(&self) -> Snapshot {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn apply(&self, request: Request) -> std::result::Result<(), String> {
        let (reply, result) = mpsc::channel();
        self.queue
            .send(Event::Command(request, reply))
            .map_err(|_| "Windows audio service unavailable")?;
        result
            .recv()
            .map_err(|_| "Windows audio service unavailable")?
    }
}

pub fn master_volume(value: Option<f32>) -> Result<f32> {
    let _apartment = Apartment::new()?;
    unsafe {
        let volume = default_volume(&enumerator()?)?;
        if let Some(value) = value {
            volume.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), &BERU_CONTEXT)?;
        }
        volume.GetMasterVolumeLevelScalar()
    }
}

fn run(
    app: AppHandle,
    shell: Shell,
    events: Receiver<Event>,
    queue: Sender<Event>,
    snapshot: Arc<Mutex<Snapshot>>,
) -> Result<()> {
    let _apartment = Apartment::new()?;
    unsafe {
        let devices = enumerator()?;
        let callback: IMMNotificationClient = Callback(queue).into();
        devices.RegisterEndpointNotificationCallback(&callback)?;
        let mut master = MasterEndpoint::new(&devices, &callback).ok();
        input::volume_keys(master.is_some());
        let mut watched: Option<WatchedEndpoint> = None;
        let mut visible = false;
        for event in events {
            match event {
                Event::Show(next) => {
                    if visible == next {
                        continue;
                    }
                    visible = next;
                    watched = visible
                        .then(|| WatchedEndpoint::new(&devices, &callback).ok())
                        .flatten();
                }
                Event::Device { changed_default } => {
                    if changed_default || master.is_none() {
                        master = MasterEndpoint::new(&devices, &callback).ok();
                        input::volume_keys(master.is_some());
                    }
                    if changed_default {
                        shell.output_changed();
                    }
                    if visible {
                        watched = WatchedEndpoint::new(&devices, &callback).ok();
                    }
                }
                Event::Sessions => {
                    if let Some(endpoint) = &mut watched {
                        endpoint.refresh_sessions();
                    }
                }
                Event::Volume => {}
                Event::Master(hud, owned) => {
                    if !owned {
                        shell.native_hud(hud);
                    }
                }
                Event::Key(key) => {
                    if let Some(endpoint) = &master {
                        if let Ok(hud) = apply_key(&endpoint.volume, key) {
                            shell.hud(hud);
                        }
                    }
                }
                Event::Command(request, reply) => {
                    let result = apply(&devices, watched.as_ref(), request);
                    let _ = reply.send(result.map_err(|error| error.to_string()));
                }
            }
            if visible {
                let default_output = devices
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .and_then(|device| device.GetId())
                    .map(take_string)
                    .unwrap_or_default();
                let value = Snapshot {
                    default_output,
                    outputs: outputs(&devices).unwrap_or_default(),
                    sessions: watched
                        .as_ref()
                        .map(|endpoint| {
                            endpoint.sessions.iter().filter_map(Session::info).collect()
                        })
                        .unwrap_or_default(),
                    master: master
                        .as_ref()
                        .and_then(|endpoint| endpoint.volume.GetMasterVolumeLevelScalar().ok()),
                };
                *snapshot.lock().unwrap() = value.clone();
                let _ = app.emit("audio", value);
            }
        }
        input::volume_keys(false);
        let _ = devices.UnregisterEndpointNotificationCallback(&callback);
    }
    Ok(())
}

const BERU_CONTEXT: GUID = GUID::from_u128(0xcc6827aa_486d_48d1_beec_6dc4ef8daf6a);

unsafe fn default_volume(devices: &IMMDeviceEnumerator) -> Result<IAudioEndpointVolume> {
    devices
        .GetDefaultAudioEndpoint(eRender, eMultimedia)?
        .Activate(CLSCTX_ALL, None)
}

unsafe fn apply_key(volume: &IAudioEndpointVolume, key: VolumeKey) -> Result<Hud> {
    match key {
        VolumeKey::Up => {
            volume.VolumeStepUp(&BERU_CONTEXT)?;
            if volume.GetMute()?.as_bool() {
                volume.SetMute(false, &BERU_CONTEXT)?;
            }
        }
        VolumeKey::Down => {
            volume.VolumeStepDown(&BERU_CONTEXT)?;
            if volume.GetMute()?.as_bool() {
                volume.SetMute(false, &BERU_CONTEXT)?;
            }
        }
        VolumeKey::Mute => volume.SetMute(!volume.GetMute()?.as_bool(), &BERU_CONTEXT)?,
    }
    let muted = volume.GetMute()?.as_bool();
    let value = volume.GetMasterVolumeLevelScalar()?;
    Ok(volume_hud(value, muted))
}

fn volume_hud(level: f32, muted: bool) -> Hud {
    Hud {
        kind: HudKind::Volume { muted },
        level: if muted {
            0
        } else {
            (level.clamp(0.0, 1.0) * 100.0).round() as u8
        },
    }
}

struct MasterEndpoint {
    volume: IAudioEndpointVolume,
    notify: IAudioEndpointVolumeCallback,
}

impl MasterEndpoint {
    unsafe fn new(devices: &IMMDeviceEnumerator, callback: &IMMNotificationClient) -> Result<Self> {
        let volume = default_volume(devices)?;
        let notify = callback.cast()?;
        volume.RegisterControlChangeNotify(&notify)?;
        Ok(Self { volume, notify })
    }
}

impl Drop for MasterEndpoint {
    fn drop(&mut self) {
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.notify);
        }
    }
}

unsafe fn enumerator() -> Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
}

unsafe fn outputs(devices: &IMMDeviceEnumerator) -> Result<Vec<Output>> {
    let collection = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut items = Vec::new();
    for index in 0..collection.GetCount()? {
        let endpoint = collection.Item(index)?;
        let id = take_string(endpoint.GetId()?);
        let name = endpoint
            .OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
            .and_then(|value| PropVariantToStringAlloc(&value))
            .map(take_string)
            .unwrap_or_else(|_| "Audio output".into());
        items.push(Output { id, name });
    }
    Ok(items)
}

fn take_string(value: PWSTR) -> String {
    if value.is_null() {
        return String::new();
    }
    unsafe {
        let text = value.to_string().unwrap_or_default();
        CoTaskMemFree(Some(value.0.cast()));
        text
    }
}

struct WatchedEndpoint {
    manager: IAudioSessionManager2,
    created: IAudioSessionNotification,
    changed: IAudioSessionEvents,
    sessions: Vec<Session>,
}

impl WatchedEndpoint {
    unsafe fn new(devices: &IMMDeviceEnumerator, callback: &IMMNotificationClient) -> Result<Self> {
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let mut endpoint = Self {
            manager,
            created: callback.cast()?,
            changed: callback.cast()?,
            sessions: Vec::new(),
        };
        endpoint
            .manager
            .RegisterSessionNotification(&endpoint.created)?;
        endpoint.refresh_sessions();
        Ok(endpoint)
    }

    unsafe fn refresh_sessions(&mut self) {
        let Ok(list) = self.manager.GetSessionEnumerator() else {
            return;
        };
        let Ok(count) = list.GetCount() else { return };
        let mut sessions = Vec::new();
        for index in 0..count {
            if let Ok(control) = list.GetSession(index) {
                if let Ok(session) = Session::new(control, &self.changed) {
                    sessions.push(session);
                }
            }
        }
        self.sessions = sessions;
    }
}

impl Drop for WatchedEndpoint {
    fn drop(&mut self) {
        unsafe {
            self.sessions.clear();
            let _ = self.manager.UnregisterSessionNotification(&self.created);
        }
    }
}

struct Session {
    control: IAudioSessionControl2,
    callback: IAudioSessionEvents,
    volume: ISimpleAudioVolume,
    id: String,
    fallback_name: String,
}

impl Session {
    unsafe fn new(control: IAudioSessionControl, callback: &IAudioSessionEvents) -> Result<Self> {
        let control: IAudioSessionControl2 = control.cast()?;
        let id = take_string(control.GetSessionInstanceIdentifier()?);
        let volume = control.cast()?;
        let pid = control.GetProcessId().unwrap_or_default();
        let fallback_name = if pid == 0 {
            "System sounds".into()
        } else {
            process_name(pid)
        };
        control.RegisterAudioSessionNotification(callback)?;
        Ok(Self {
            control,
            callback: callback.clone(),
            volume,
            id,
            fallback_name,
        })
    }

    fn info(&self) -> Option<SessionInfo> {
        unsafe {
            if self.control.GetState().ok()? == AudioSessionStateExpired {
                return None;
            }
            let name = self
                .control
                .GetDisplayName()
                .map(take_string)
                .unwrap_or_default();
            Some(SessionInfo {
                id: self.id.clone(),
                name: if name.is_empty() || name.starts_with('@') {
                    self.fallback_name.clone()
                } else {
                    name
                },
                volume: self.volume.GetMasterVolume().ok()?,
                muted: self.volume.GetMute().ok()?.as_bool(),
            })
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .control
                .UnregisterAudioSessionNotification(&self.callback);
        }
    }
}

unsafe fn process_name(pid: u32) -> String {
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return format!("Process {pid}");
    };
    let mut path = [0u16; 1024];
    let mut size = path.len() as u32;
    let result = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(path.as_mut_ptr()),
        &mut size,
    );
    let _ = CloseHandle(process);
    if result.is_err() {
        return format!("Process {pid}");
    }
    let path = String::from_utf16_lossy(&path[..size as usize]);
    Path::new(&path)
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("Process {pid}"))
}

unsafe fn apply(
    devices: &IMMDeviceEnumerator,
    watched: Option<&WatchedEndpoint>,
    request: Request,
) -> Result<()> {
    let session = |id: &str| {
        watched
            .and_then(|endpoint| endpoint.sessions.iter().find(|session| session.id == id))
            .ok_or_else(|| Error::new(HRESULT(0x80070490u32 as i32), "The audio session has ended"))
    };
    match request {
        Request::Output { id } => {
            if !outputs(devices)?.iter().any(|output| output.id == id) {
                return Err(Error::new(
                    HRESULT(0x80070490u32 as i32),
                    "The output device is unavailable",
                ));
            }
            set_default_output(devices, &id)
        }
        Request::Volume { id, volume } => session(&id)?
            .volume
            .SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null()),
        Request::Mute { id, muted } => session(&id)?.volume.SetMute(muted, std::ptr::null()),
    }
}

#[repr(C)]
struct PolicyVtable {
    base: windows::core::IUnknown_Vtbl,
    preceding_methods: [usize; 10],
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}

#[repr(transparent)]
#[derive(Clone)]
struct PolicyConfig(IUnknown);

unsafe impl Interface for PolicyConfig {
    type Vtable = PolicyVtable;
    const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
}

unsafe fn set_default_output(devices: &IMMDeviceEnumerator, id: &str) -> Result<()> {
    const CLASS: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let policy: PolicyConfig = CoCreateInstance(&CLASS, None, CLSCTX_ALL)?;
    let set = |id: &str, role| {
        let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
        (policy.vtable().set_default_endpoint)(policy.as_raw(), PCWSTR(wide.as_ptr()), role).ok()
    };
    let prior = devices
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .and_then(|device| device.GetId())
        .ok()
        .map(take_string);
    set(id, eConsole)?;
    if let Err(error) = set(id, eMultimedia) {
        if let Some(prior) = prior {
            let _ = set(&prior, eConsole);
        }
        return Err(error);
    }
    Ok(())
}

#[implement(
    IMMNotificationClient,
    IAudioSessionNotification,
    IAudioSessionEvents,
    IAudioEndpointVolumeCallback
)]
struct Callback(Sender<Event>);

impl Callback {
    fn publish(&self, event: Event) -> Result<()> {
        let _ = self.0.send(event);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Callback_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.publish(Event::Device {
            changed_default: false,
        })
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.publish(Event::Device {
            changed_default: false,
        })
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.publish(Event::Device {
            changed_default: false,
        })
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            return self.publish(Event::Device {
                changed_default: true,
            });
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, key: &PROPERTYKEY) -> Result<()> {
        if key == &PKEY_Device_FriendlyName {
            return self.publish(Event::Device {
                changed_default: false,
            });
        }
        Ok(())
    }
}

impl IAudioSessionNotification_Impl for Callback_Impl {
    fn OnSessionCreated(&self, _: Option<&IAudioSessionControl>) -> Result<()> {
        self.publish(Event::Sessions)
    }
}

impl IAudioSessionEvents_Impl for Callback_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        self.publish(Event::Volume)
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.publish(Event::Volume)
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.publish(Event::Volume)
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.publish(Event::Sessions)
    }
}

impl IAudioEndpointVolumeCallback_Impl for Callback_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(data) = unsafe { data.as_ref() } {
            let hud = volume_hud(data.fMasterVolume, data.bMuted.as_bool());
            return self.publish(Event::Master(hud, data.guidEventContext == BERU_CONTEXT));
        }
        Ok(())
    }
}

struct Apartment;

impl Apartment {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
