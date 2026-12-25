#![windows_subsystem = "windows"]

mod alarm;
mod art;
mod audio;
mod bluetooth;
mod brightness;
mod clipboard;
mod color;
mod desktop;
mod downloads;
mod duoview;
mod input;
mod loopback;
mod media;
mod native_flyout;
mod overlay;
mod power;
mod quick;
mod settings;
mod stats;
mod wifi;

use desktop::{Action, Shell};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, RunEvent, State,
};

#[tauri::command]
fn shell_action(shell: State<'_, Shell>, action: Action) {
    shell.send(action);
}

#[tauri::command]
fn panel_ready(window: tauri::WebviewWindow, shell: State<'_, Shell>) {
    shell.ready(window.label().to_owned());
}

#[tauri::command]
fn panel_height(window: tauri::WebviewWindow, shell: State<'_, Shell>, height: u32) {
    if window.label() == "panel" {
        shell.panel_height(height);
    }
}

#[tauri::command]
fn panel_mode(shell: State<'_, Shell>) -> desktop::PanelMode {
    shell.mode()
}

#[tauri::command]
fn media_snapshot(media: State<'_, media::Media>) -> media::Track {
    media.get()
}

#[tauri::command]
async fn media_control(app: tauri::AppHandle, action: media::Control) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<media::Media>().control(action))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn master_volume(value: Option<f32>) -> Result<f32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        audio::master_volume(value).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn display_brightness(
    app: tauri::AppHandle,
    value: Option<u8>,
) -> Result<Option<u8>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let display = app.state::<brightness::Brightness>();
        match value {
            Some(value) => {
                let level = display.set(value).map_err(|error| error.to_string())?;
                app.state::<Shell>().hud(overlay::Hud {
                    kind: overlay::HudKind::Brightness,
                    level,
                });
                Ok(Some(level))
            }
            None => Ok(display.read()),
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn audio_snapshot(audio: State<'_, audio::Audio>) -> audio::Snapshot {
    audio.get()
}

#[tauri::command]
async fn audio_action(app: tauri::AppHandle, action: audio::Request) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<audio::Audio>().apply(action))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn stats_snapshot(stats: State<'_, stats::Stats>) -> stats::Snapshot {
    stats.get()
}

#[tauri::command]
fn clipboard_snapshot(history: State<'_, clipboard::Clipboard>) -> Vec<clipboard::Entry> {
    history.list()
}

#[tauri::command]
async fn clipboard_action(
    app: tauri::AppHandle,
    action: clipboard::Action,
) -> Result<Vec<clipboard::Entry>, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<clipboard::Clipboard>().apply(action))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn clipboard_thumbnail(app: tauri::AppHandle, id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<clipboard::Clipboard>().thumbnail(&id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn quick_alarm(alarm: State<'_, alarm::Alarm>, action: Option<alarm::Action>) -> alarm::Snapshot {
    alarm.update(action)
}

#[tauri::command]
fn bluetooth_snapshot(bluetooth: State<'_, bluetooth::Bluetooth>) -> Vec<bluetooth::Device> {
    bluetooth.get()
}

#[tauri::command]
async fn bluetooth_set(app: tauri::AppHandle, id: String, connect: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<bluetooth::Bluetooth>().set(id, connect)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn duoview_snapshot(duoview: State<'_, duoview::DuoView>) -> duoview::Snapshot {
    duoview.get()
}

#[tauri::command]
async fn duoview_action(app: tauri::AppHandle, action: duoview::Action) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<duoview::DuoView>().apply(action))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn duoview_usage(app: tauri::AppHandle) -> Option<duoview::Usage> {
    tauri::async_runtime::spawn_blocking(move || app.state::<duoview::DuoView>().usage())
        .await
        .ok()?
}

#[tauri::command]
fn windows_settings(target: quick::Target) -> Result<(), String> {
    quick::open(target)
}

#[tauri::command]
async fn wifi_control(action: wifi::Request) -> Result<wifi::Snapshot, String> {
    tauri::async_runtime::spawn_blocking(move || wifi::apply(action))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn get_config(config: State<'_, settings::Settings>) -> settings::Config {
    config.get()
}

#[tauri::command]
async fn save_config(
    app: tauri::AppHandle,
    value: settings::Config,
) -> Result<settings::Config, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let value = app.state::<settings::Settings>().save(value)?;
        app.state::<Shell>().send(Action::Configure);
        Ok(value)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn main() {
    use windows::{
        core::w,
        Win32::{
            Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
            System::Threading::CreateMutexW,
        },
    };
    let instance = unsafe { CreateMutexW(None, false, w!(r"Local\com.felix.notch")) }
        .expect("could not acquire the BERU instance guard");
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let _ = unsafe { CloseHandle(instance) };
        return;
    }

    let app = tauri::Builder::default()
        .setup(|app| {
            let settings = settings::Settings::load(app.path().app_config_dir()?);
            app.manage(settings);
            let shell = desktop::start(app.handle().clone())?;
            app.manage(shell.clone());
            let alerts = shell.clone();
            let media = media::Media::start(app.handle().clone(), shell.clone())?;
            let clipboard = clipboard::Clipboard::start(
                app.handle().clone(),
                shell.overlay_window(),
                app.path().app_local_data_dir()?.join("clipboard"),
            )?;
            let bluetooth = bluetooth::Bluetooth::start(app.handle().clone())?;
            app.manage(brightness::Brightness::default());
            brightness::watch(app.handle().clone(), shell.clone())?;
            power::watch(app.handle().clone(), shell.clone())?;
            if let Ok(folder) = app.path().download_dir() {
                downloads::watch(app.handle().clone(), shell.clone(), folder)?;
            }
            app.manage(duoview::DuoView::start(
                app.handle().clone(),
                shell.clone(),
            )?);
            let audio = audio::Audio::start(app.handle().clone(), shell)?;
            let stats = stats::Stats::start(app.handle().clone())?;
            app.manage(media);
            app.manage(audio);
            app.manage(stats);
            app.manage(clipboard);
            app.manage(bluetooth);
            app.manage(alarm::Alarm::new(move |alarm, ring_changed| {
                alerts.alarm(alarm, ring_changed)
            }));
            alarm::watch(app.handle().clone())?;

            let panel = MenuItem::with_id(app, "panel", "Open BERU", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit BERU", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&panel, &settings, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("BERU")
                .menu(&menu)
                .on_menu_event(|app, event| {
                    let action = match event.id().as_ref() {
                        "panel" => Action::Expand,
                        "settings" => Action::Settings,
                        "quit" => return app.exit(0),
                        _ => return,
                    };
                    app.state::<Shell>().send(action);
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "panel" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    window.state::<Shell>().send(Action::Collapse);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            shell_action,
            panel_ready,
            panel_height,
            panel_mode,
            media_snapshot,
            media_control,
            master_volume,
            display_brightness,
            audio_snapshot,
            audio_action,
            stats_snapshot,
            clipboard_snapshot,
            clipboard_action,
            clipboard_thumbnail,
            quick_alarm,
            bluetooth_snapshot,
            bluetooth_set,
            duoview_snapshot,
            duoview_action,
            duoview_usage,
            windows_settings,
            wifi_control,
            get_config,
            save_config
        ])
        .build(tauri::generate_context!())
        .expect("could not initialize BERU");

    app.run(|_, event| match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => native_flyout::reveal_hosts(),
        _ => {}
    });
    let _ = unsafe { CloseHandle(instance) };
}
