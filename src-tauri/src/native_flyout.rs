use windows::{
    core::{s, w},
    Win32::{
        Foundation::{BOOL, COLORREF, HWND, RECT},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::WindowsAndMessaging::*,
    },
};

const ABOVE_LOCK_BAND: u32 = 18;

/// Makes the flyout's reusable host window transparent, so Windows can show it
/// without a flash before BERU hides it.
pub fn conceal_hosts() {
    each_host(|host| conceal(host));
}

pub fn conceal(host: HWND) {
    unsafe {
        if is_host(host) {
            let style = GetWindowLongW(host, GWL_EXSTYLE);
            SetWindowLongW(host, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
            let _ = SetLayeredWindowAttributes(host, COLORREF(0), 0, LWA_ALPHA);
        }
    }
}

/// Lets Windows draw flyouts that BERU does not replace, such as airplane mode.
pub fn reveal(host: HWND) {
    unsafe {
        if is_host(host) {
            let _ = SetLayeredWindowAttributes(host, COLORREF(0), 255, LWA_ALPHA);
            let style = GetWindowLongW(host, GWL_EXSTYLE);
            SetWindowLongW(host, GWL_EXSTYLE, style & !(WS_EX_LAYERED.0 as i32));
        }
    }
}

pub fn reveal_hosts() {
    each_host(|host| reveal(host));
}

fn each_host(action: impl Fn(HWND)) {
    let mut after = HWND::default();
    while let Ok(host) =
        unsafe { FindWindowExW(None, after, w!("XamlExplorerHostIslandWindow"), None) }
    {
        after = host;
        action(host);
    }
}

fn is_host(host: HWND) -> bool {
    unsafe {
        let mut name = [0u16; 64];
        let length = GetClassNameW(host, &mut name) as usize;
        String::from_utf16_lossy(&name[..length]) == "XamlExplorerHostIslandWindow"
            && GetWindowTextLengthW(host) == 0
            && band(host) == Some(ABOVE_LOCK_BAND)
            && owned_by_shell(host)
    }
}

unsafe fn owned_by_shell(host: HWND) -> bool {
    let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_else(|_| GetShellWindow());
    let (mut pid, mut shell_pid) = (0, 0);
    GetWindowThreadProcessId(host, Some(&mut pid));
    GetWindowThreadProcessId(shell, Some(&mut shell_pid));
    shell_pid != 0 && pid == shell_pid
}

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
        if !IsWindowVisible(host).as_bool() || !owned_by_shell(host) {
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
