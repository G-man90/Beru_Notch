use windows::{
    core::{s, w},
    Win32::{
        Foundation::{BOOL, HWND, RECT},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::WindowsAndMessaging::*,
    },
};

const ABOVE_LOCK_BAND: u32 = 18;

pub fn hide_visible() -> Option<usize> {
    unsafe {
        let library = GetModuleHandleW(w!("user32.dll")).ok()?;
        let procedure = GetProcAddress(library, s!("GetWindowBand"))?;
        let get_band: unsafe extern "system" fn(HWND, *mut u32) -> BOOL =
            std::mem::transmute(procedure);
        let mut shell_pid = 0;
        let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_else(|_| GetShellWindow());
        GetWindowThreadProcessId(shell, Some(&mut shell_pid));
        if shell_pid == 0 {
            return None;
        }

        for (host_class, child_class, child_title, modern) in [
            (
                w!("XamlExplorerHostIslandWindow"),
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                w!("DesktopWindowXamlSource"),
                true,
            ),
            (w!("NativeHWNDHost"), w!("DirectUIHWND"), w!(""), false),
        ] {
            let mut after = HWND::default();
            while let Ok(host) = FindWindowExW(None, after, host_class, None) {
                after = host;
                if !IsWindowVisible(host).as_bool() {
                    continue;
                }
                let mut pid = 0;
                let mut band = 0;
                GetWindowThreadProcessId(host, Some(&mut pid));
                let mut rect = RECT::default();
                let compact = modern
                    && GetWindowTextLengthW(host) == 0
                    && GetWindowLongW(host, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0
                    && GetWindowRect(host, &mut rect).is_ok()
                    && (1..GetSystemMetrics(SM_CXSCREEN) / 2).contains(&(rect.right - rect.left))
                    && (1..GetSystemMetrics(SM_CYSCREEN) / 3).contains(&(rect.bottom - rect.top))
                    && FindWindowExW(host, None, child_class, None).is_ok();
                let exact = get_band(host, &mut band).as_bool()
                    && band == ABOVE_LOCK_BAND
                    && FindWindowExW(host, None, child_class, child_title).is_ok();
                if pid == shell_pid
                    && (exact || compact)
                    && ShowWindowAsync(host, SW_HIDE).as_bool()
                {
                    return Some(host.0 as usize);
                }
            }
        }
        None
    }
}

pub fn hidden(window: usize) -> bool {
    unsafe { !IsWindowVisible(HWND(window as _)).as_bool() }
}
