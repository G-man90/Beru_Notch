use crate::native_flyout;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex, OnceLock,
    },
    thread,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONULL},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Accessibility::SetWinEventHook,
        Input::KeyboardAndMouse::{
            RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_NEXT, VK_PRIOR, VK_VOLUME_DOWN,
            VK_VOLUME_MUTE, VK_VOLUME_UP,
        },
        WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy)]
pub enum Event {
    Edge(bool),
    Panel(bool),
    /// The cursor is over the closed notch, where a click opens it.
    Near(bool),
    GlowClick,
    /// A click on the ringing alarm: true for Snooze, false for Stop.
    AlarmButton(bool),
    Outside,
    Foreground,
    OpenPanel,
    TogglePanel,
    Brightness(i16),
    Volume(VolumeKey),
    NativeFlyout(usize),
}

#[derive(Clone, Copy)]
pub enum VolumeKey {
    Up,
    Down,
    Mute,
}

#[derive(Default)]
pub struct HitRegions {
    pub edge: RECT,
    pub glow: Option<RECT>,
    /// The ringing alarm, its Snooze button, and its Stop button.
    pub alarm: Option<[RECT; 3]>,
    pub panel: Option<RECT>,
}

struct Hook {
    regions: Arc<Mutex<HitRegions>>,
    send: Box<dyn Fn(Event) + Send + Sync>,
    hits: Mutex<(bool, bool, bool)>,
}

static HOOK: OnceLock<Hook> = OnceLock::new();
static VOLUME_KEYS: AtomicBool = AtomicBool::new(false);
static MUTE_HELD: AtomicBool = AtomicBool::new(false);
static GLOW_PRESSED: AtomicBool = AtomicBool::new(false);

pub fn volume_keys(enabled: bool) {
    VOLUME_KEYS.store(enabled, Ordering::Relaxed);
}

pub fn install(
    regions: Arc<Mutex<HitRegions>>,
    send: impl Fn(Event) + Send + Sync + 'static,
) -> Result<(), String> {
    HOOK.set(Hook {
        regions,
        send: Box::new(send),
        hits: Mutex::default(),
    })
    .map_err(|_| "mouse hook is already running".to_owned())?;
    let (ready, result) = mpsc::channel();
    thread::Builder::new()
        .name("felix-input".into())
        .spawn(move || run(ready))
        .map_err(|error| error.to_string())?;
    result.recv().map_err(|error| error.to_string())?
}

fn run(ready: Sender<Result<(), String>>) {
    unsafe {
        let hook = GetModuleHandleW(None)
            .and_then(|module| SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0));
        let Ok(hook) = hook else {
            let _ = ready.send(Err(hook.unwrap_err().to_string()));
            return;
        };
        let keyboard_hook = GetModuleHandleW(None)
            .and_then(|module| SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0))
            .ok();
        let _foreground = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let _location = SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let _flyout = SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_HIDE,
            None,
            Some(flyout),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let _ = RegisterHotKey(
            None,
            1,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            u32::from(b'P'),
        );
        if let Err(error) = RegisterHotKey(
            None,
            4,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            u32::from(b'B'),
        ) {
            eprintln!("BERU could not register Ctrl+Alt+B: {error}");
        }
        for (id, key) in [(2, VK_PRIOR), (3, VK_NEXT)] {
            let _ = RegisterHotKey(
                None,
                id,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                u32::from(key.0),
            );
        }
        let _ = ready.send(Ok(()));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_HOTKEY {
                let event = match message.wParam.0 {
                    1 => Event::TogglePanel,
                    2 => Event::Brightness(5),
                    3 => Event::Brightness(-5),
                    4 => Event::OpenPanel,
                    _ => continue,
                };
                (HOOK.get().unwrap().send)(event);
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = UnhookWindowsHookEx(hook);
        if let Some(keyboard_hook) = keyboard_hook {
            let _ = UnhookWindowsHookEx(keyboard_hook);
        }
    }
}

unsafe extern "system" fn foreground(
    _: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND
        || (object == 0 && child == 0 && window == GetForegroundWindow())
    {
        (HOOK.get().unwrap().send)(Event::Foreground);
    }
}

unsafe extern "system" fn flyout(
    _: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || child != 0 {
        return;
    }
    native_flyout::conceal(window);
    if event == EVENT_OBJECT_SHOW && native_flyout::is_flyout(window) {
        (HOOK.get().unwrap().send)(Event::NativeFlyout(window.0 as usize));
    }
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && VOLUME_KEYS.load(Ordering::Relaxed) {
        let key = (*(data.0 as *const KBDLLHOOKSTRUCT)).vkCode;
        let volume = if key == u32::from(VK_VOLUME_UP.0) {
            Some(VolumeKey::Up)
        } else if key == u32::from(VK_VOLUME_DOWN.0) {
            Some(VolumeKey::Down)
        } else if key == u32::from(VK_VOLUME_MUTE.0) {
            Some(VolumeKey::Mute)
        } else {
            None
        };
        if let Some(volume) = volume {
            let down = matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let was_held =
                matches!(volume, VolumeKey::Mute) && MUTE_HELD.swap(down, Ordering::Relaxed);
            if down && !was_held {
                (HOOK.get().unwrap().send)(Event::Volume(volume));
            }
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, message, data)
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && message.0 as u32 == WM_LBUTTONUP && GLOW_PRESSED.swap(false, Ordering::Relaxed)
    {
        return LRESULT(1);
    }
    if code >= 0
        && matches!(
            message.0 as u32,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
        )
    {
        let mut point = (*(data.0 as *const MSLLHOOKSTRUCT)).pt;
        let hook = HOOK.get().unwrap();
        let Ok(regions) = hook.regions.try_lock() else {
            return CallNextHookEx(None, code, message, data);
        };
        if point.y < regions.edge.top {
            let on_screen = !MonitorFromPoint(point, MONITOR_DEFAULTTONULL).is_invalid();
            point = settle(point, regions.edge.top, on_screen);
        }
        let edge = contains(regions.edge, point);
        let panel = regions.panel.is_some_and(|rect| contains(rect, point));
        let has_panel = regions.panel.is_some();
        let glow = regions.glow.is_some_and(|rect| contains(rect, point));
        let alarm = regions
            .alarm
            .map(|rects| rects.map(|rect| contains(rect, point)));
        drop(regions);

        let mut hits = hook.hits.lock().unwrap();
        if hits.0 != edge {
            hits.0 = edge;
            (hook.send)(Event::Edge(edge));
        }
        if hits.1 != panel {
            hits.1 = panel;
            (hook.send)(Event::Panel(panel));
        }
        if hits.2 != glow {
            hits.2 = glow;
            (hook.send)(Event::Near(glow));
        }
        if let Some([true, snooze, stop]) = alarm {
            if message.0 as u32 == WM_LBUTTONDOWN {
                GLOW_PRESSED.store(true, Ordering::Relaxed);
                if snooze || stop {
                    (hook.send)(Event::AlarmButton(snooze));
                }
                return LRESULT(1);
            }
        }
        if message.0 as u32 == WM_LBUTTONDOWN && glow {
            GLOW_PRESSED.store(true, Ordering::Relaxed);
            (hook.send)(Event::GlowClick);
            return LRESULT(1);
        }
        if message.0 as u32 != WM_MOUSEMOVE && has_panel && !panel {
            (hook.send)(Event::Outside);
        }
    }
    CallNextHookEx(None, code, message, data)
}

/// Pushing the mouse against the top of the screen reports points above it,
/// where the cursor never goes. Those count as the top row.
fn settle(point: POINT, top: i32, on_screen: bool) -> POINT {
    if on_screen {
        point
    } else {
        POINT {
            y: point.y.max(top),
            ..point
        }
    }
}

pub fn contains(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

pub fn fullscreen(bounds: RECT) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() || hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
            return false;
        }
        let mut process = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut process));
        if process == std::process::id() {
            return false;
        }
        // A maximized framed window can reach every edge with an auto-hidden taskbar.
        if IsZoomed(hwnd).as_bool()
            && (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0) == WS_CAPTION.0
        {
            return false;
        }
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).is_ok()
            && rect.left <= bounds.left
            && rect.top <= bounds.top
            && rect.right >= bounds.right
            && rect.bottom >= bounds.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushing_past_the_top_of_the_screen_stays_on_the_edge() {
        let edge = RECT {
            left: 800,
            top: 0,
            right: 1100,
            bottom: 1,
        };
        for y in [0, -1, -40] {
            assert!(contains(edge, settle(POINT { x: 900, y }, 0, false)));
        }
        assert!(!contains(edge, settle(POINT { x: 900, y: 5 }, 0, false)));
        // A second screen above the notch is a real place.
        assert!(!contains(edge, settle(POINT { x: 900, y: -40 }, 0, true)));
    }
}
