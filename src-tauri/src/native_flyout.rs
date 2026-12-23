use windows::{
    core::{s, w},
    Win32::{
        Foundation::{BOOL, HWND, RECT},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::WindowsAndMessaging::*,
    },
};

const ABOVE_LOCK_BAND: u32 = 18;

/// Finds and hides the Windows volume or brightness flyout if it is on screen.
pub fn hide_visible() -> Option<usize> {
    unsafe {
        for class in [w!("XamlExplorerHostIslandWindow"), w!("NativeHWNDHost")] {
            let mut after = HWND::default();
            while let Ok(host) = FindWindowExW(None, after, class, None) {
                after = host;
                if is_flyout(host) && hide(host.0 as usize) {
                    return Some(host.0 as usize);
                }
            }
        }
        None
    }
}

pub fn hide(window: usize) -> bool {
    unsafe { ShowWindowAsync(HWND(window as _), SW_HIDE).as_bool() }
}

pub fn hidden(window: usize) -> bool {
    unsafe { !IsWindowVisible(HWND(window as _)).as_bool() }
}

pub fn is_flyout(host: HWND) -> bool {
    unsafe {
        let mut name = [0u16; 64];
        let length = GetClassNameW(host, &mut name) as usize;
        let (child_class, child_title, modern) =
            match String::from_utf16_lossy(&name[..length]).as_str() {
                "XamlExplorerHostIslandWindow" => (
                    w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                    w!("DesktopWindowXamlSource"),
                    true,
                ),
                "NativeHWNDHost" => (w!("DirectUIHWND"), w!(""), false),
                _ => return false,
            };
        if !IsWindowVisible(host).as_bool() {
            return false;
        }
        let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_else(|_| GetShellWindow());
        let (mut pid, mut shell_pid) = (0, 0);
        GetWindowThreadProcessId(host, Some(&mut pid));
        GetWindowThreadProcessId(shell, Some(&mut shell_pid));
        if shell_pid == 0 || pid != shell_pid {
            return false;
        }
        let mut rect = RECT::default();
        let compact = modern
            && GetWindowTextLengthW(host) == 0
            && GetWindowLongW(host, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0
            && GetWindowRect(host, &mut rect).is_ok()
            && (1..GetSystemMetrics(SM_CXSCREEN) / 2).contains(&(rect.right - rect.left))
            && (1..GetSystemMetrics(SM_CYSCREEN) / 3).contains(&(rect.bottom - rect.top))
            && FindWindowExW(host, None, child_class, None).is_ok();
        compact
            || (band(host) == Some(ABOVE_LOCK_BAND)
                && FindWindowExW(host, None, child_class, child_title).is_ok())
    }
}

unsafe fn band(window: HWND) -> Option<u32> {
    let library = GetModuleHandleW(w!("user32.dll")).ok()?;
    let procedure = GetProcAddress(library, s!("GetWindowBand"))?;
    let get_band: unsafe extern "system" fn(HWND, *mut u32) -> BOOL =
        std::mem::transmute(procedure);
    let mut band = 0;
    get_band(window, &mut band).as_bool().then_some(band)
}
