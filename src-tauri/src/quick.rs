use serde::Deserialize;
use windows::{
    core::w,
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Sound,
    Bluetooth,
    Wifi,
    Notifications,
}

pub fn open(target: Target) -> Result<(), String> {
    let uri = match target {
        Target::Sound => w!("ms-settings:sound"),
        Target::Bluetooth => w!("ms-settings:bluetooth"),
        Target::Wifi => w!("ms-settings:network-wifi"),
        Target::Notifications => w!("ms-settings:notifications"),
    };
    let result = unsafe { ShellExecuteW(None, w!("open"), uri, None, None, SW_SHOWNORMAL) };
    if result.0 as isize <= 32 {
        return Err("Windows could not open Settings".into());
    }
    Ok(())
}
