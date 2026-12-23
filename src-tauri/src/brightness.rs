use crate::{
    desktop::Shell,
    overlay::{Hud, HudKind},
};
use std::{
    ptr,
    sync::{
        atomic::{AtomicU8, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use windows::{
    core::{w, Error, Result, BSTR, HRESULT, PCWSTR, VARIANT},
    Win32::System::{
        Com::{
            CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize,
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
        },
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Wmi::*,
    },
};

const UNKNOWN: u8 = u8::MAX;
static LEVEL: AtomicU8 = AtomicU8::new(UNKNOWN);
static OWN_CHANGE: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

/// The current level when it is 0 or 100. A brightness key cannot change it any
/// further there, so Windows shows its flyout without reporting a new level.
pub fn at_limit() -> Option<u8> {
    Some(LEVEL.load(Ordering::Relaxed)).filter(|level| matches!(level, 0 | 100))
}

#[derive(Default)]
pub struct Brightness(Mutex<()>);

impl Brightness {
    pub fn read(&self) -> Option<u8> {
        let _guard = self.0.lock().unwrap();
        let _apartment = Apartment::new().ok()?;
        let service = unsafe { connect().ok()? };
        unsafe { current(&service).ok() }
    }

    pub fn set(&self, value: u8) -> Result<u8> {
        self.change(|_| value)
    }

    pub fn step(&self, amount: i16) -> Result<u8> {
        self.change(|current| (i16::from(current) + amount).clamp(0, 100) as u8)
    }

    fn change(&self, change: impl FnOnce(u8) -> u8) -> Result<u8> {
        let _guard = self.0.lock().unwrap();
        let _apartment = Apartment::new()?;
        unsafe {
            let service = connect()?;
            let previous = current(&service)?;
            let next = change(previous).min(100);
            if previous != next {
                *OWN_CHANGE.lock().unwrap() = Some((next, Instant::now()));
                if let Err(error) = set(&service, next) {
                    *OWN_CHANGE.lock().unwrap() = None;
                    return Err(error);
                }
            }
            let actual = current(&service).unwrap_or(next);
            if previous != next && actual == previous {
                thread::sleep(Duration::from_millis(100));
                return Ok(current(&service).unwrap_or(actual));
            }
            Ok(actual)
        }
    }
}

pub fn watch(app: AppHandle, shell: Shell) -> std::io::Result<()> {
    thread::Builder::new()
        .name("beru-brightness".into())
        .spawn(move || loop {
            if let Err(error) = monitor(&app, &shell) {
                eprintln!("BERU brightness notifications: {error}");
                thread::sleep(Duration::from_secs(5));
            }
        })
        .map(|_| ())
}

fn monitor(app: &AppHandle, shell: &Shell) -> Result<()> {
    let _apartment = Apartment::new()?;
    unsafe {
        let service = connect()?;
        LEVEL.store(current(&service).unwrap_or(UNKNOWN), Ordering::Relaxed);
        let events = service.ExecNotificationQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        loop {
            let event = next(&events, WBEM_INFINITE)?;
            let level = u32::try_from(&property(&event, w!("Brightness"))?)?.min(100) as u8;
            let changed = LEVEL.swap(level, Ordering::Relaxed) != level;
            if changed && shell.panel_open() {
                let _ = app.emit("brightness", level);
            }
            let mut own = OWN_CHANGE.lock().unwrap();
            let owned = own.is_some_and(|(expected, time)| {
                time.elapsed() < Duration::from_millis(500) && level.abs_diff(expected) <= 2
            });
            if owned {
                *own = None;
            }
            drop(own);
            if !owned {
                shell.native_hud(Hud {
                    kind: HudKind::Brightness,
                    level,
                });
            }
        }
    }
}

unsafe fn connect() -> Result<IWbemServices> {
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let empty = BSTR::new();
    let service = locator.ConnectServer(
        &BSTR::from(r"root\WMI"),
        &empty,
        &empty,
        &empty,
        WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
        &empty,
        None,
    )?;
    CoSetProxyBlanket(
        &service,
        RPC_C_AUTHN_WINNT,
        RPC_C_AUTHZ_NONE,
        None,
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    )?;
    Ok(service)
}

unsafe fn query(service: &IWbemServices, expression: &str) -> Result<IWbemClassObject> {
    let values = service.ExecQuery(
        &BSTR::from("WQL"),
        &BSTR::from(expression),
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    )?;
    next(&values, 1_500)
}

unsafe fn next(values: &IEnumWbemClassObject, timeout: i32) -> Result<IWbemClassObject> {
    let mut result = [None];
    let mut count = 0;
    values.Next(timeout, &mut result, &mut count).ok()?;
    result[0]
        .take()
        .ok_or_else(|| unavailable("This display does not expose Windows brightness controls"))
}

unsafe fn property(object: &IWbemClassObject, key: PCWSTR) -> Result<VARIANT> {
    let mut value = VARIANT::default();
    object.Get(key, 0, &mut value, None, None)?;
    Ok(value)
}

unsafe fn current(service: &IWbemServices) -> Result<u8> {
    let instance = query(
        service,
        "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE",
    )?;
    Ok(u32::try_from(&property(&instance, w!("CurrentBrightness"))?)?.min(100) as u8)
}

unsafe fn set(service: &IWbemServices, level: u8) -> Result<()> {
    let instance = query(
        service,
        "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE",
    )?;
    let path = BSTR::try_from(&property(&instance, w!("__PATH"))?)?;
    let mut class = None;
    service.GetObject(
        &BSTR::from("WmiMonitorBrightnessMethods"),
        WBEM_GENERIC_FLAG_TYPE(0),
        None,
        Some(&mut class),
        None,
    )?;
    let class = class.ok_or_else(|| unavailable("Windows brightness method is unavailable"))?;
    let mut signature = None;
    class.GetMethod(w!("WmiSetBrightness"), 0, &mut signature, ptr::null_mut())?;
    let params = signature
        .ok_or_else(|| unavailable("Windows brightness parameters are unavailable"))?
        .SpawnInstance(0)?;
    params.Put(w!("Brightness"), 0, &VARIANT::from(level), 0)?;
    // WMI stores CIM_UINT32 method parameters as VT_I4.
    params.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
    let mut output = None;
    service.ExecMethod(
        &path,
        &BSTR::from("WmiSetBrightness"),
        WBEM_GENERIC_FLAG_TYPE(0),
        None,
        &params,
        Some(&mut output),
        None,
    )?;
    // Some display drivers apply a successful call without an output object.
    if let Some(output) = output {
        if let Ok(value) = property(&output, w!("ReturnValue")) {
            if u32::try_from(&value).is_ok_and(|status| status != 0) {
                return Err(unavailable("Windows declined the brightness change"));
            }
        }
    }
    Ok(())
}

fn unavailable(message: &str) -> Error {
    Error::new(HRESULT(0x80070490u32 as i32), message)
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
