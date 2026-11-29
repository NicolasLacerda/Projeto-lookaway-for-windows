use tauri::{AppHandle, Manager};

#[cfg(windows)]
pub(crate) fn supported() -> bool {
    use windows_sys::Win32::Graphics::Dwm::DwmIsCompositionEnabled;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }
    unsafe {
        let mut os: OSVERSIONINFOW = std::mem::zeroed();
        os.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        let mut composing = 0;
        RtlGetVersion(&mut os) == 0
            && os.dwBuildNumber >= 19041
            && DwmIsCompositionEnabled(&mut composing) >= 0
            && composing != 0
    }
}

pub(crate) fn reminder_window(label: &str) -> bool {
    matches!(label, "nudge" | "dim" | "wellness-dock" | "advance" | "activity")
        || label.starts_with("wellness-mirror-")
        || label.starts_with("wellness-shade-")
}

#[cfg(windows)]
pub(crate) fn enabled(win: &tauri::WebviewWindow) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };
    let Ok(hwnd) = win.hwnd() else {
        return false;
    };
    let mut value = 0;
    unsafe {
        GetWindowDisplayAffinity(hwnd.0 as _, &mut value) != 0 && value == WDA_EXCLUDEFROMCAPTURE
    }
}

#[cfg(windows)]
pub(crate) fn apply_one(win: &tauri::WebviewWindow, hide: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let hwnd = win.hwnd().map_err(|e| e.to_string())?;
    let affinity = if hide {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    if unsafe { SetWindowDisplayAffinity(hwnd.0 as _, affinity) } == 0 {
        return Err(format!(
            "Windows could not change capture visibility for {} ({})",
            win.label(),
            std::io::Error::last_os_error()
        ));
    }
    if enabled(win) != hide {
        return Err(format!(
            "Windows could not confirm capture visibility for {}",
            win.label()
        ));
    }
    Ok(())
}

pub(crate) fn apply(app: &AppHandle, hide: bool) -> Result<(), String> {
    if hide && !supported() {
        return Err("Requires Windows 10 version 2004 or later with desktop composition.".into());
    }
    let mut changed = Vec::new();
    for (key, win) in app.webview_windows() {
        if reminder_window(&key) && enabled(&win) != hide {
            if let Err(err) = apply_one(&win, hide) {
                let _ = apply_one(&win, !hide);
                for previous in changed {
                    let _ = apply_one(&previous, !hide);
                }
                return Err(err);
            }
            changed.push(win);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn supported() -> bool {
    false
}
#[cfg(not(windows))]
pub(crate) fn enabled(_: &tauri::WebviewWindow) -> bool {
    false
}
#[cfg(not(windows))]
pub(crate) fn apply_one(_: &tauri::WebviewWindow, hide: bool) -> Result<(), String> {
    if hide {
        Err("Capture exclusion is available on Windows.".into())
    } else {
        Ok(())
    }
}
