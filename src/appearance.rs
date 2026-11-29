use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(super) fn native(mode: &str) -> Option<tauri::Theme> {
    match mode {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

pub(super) fn resolved(mode: &str) -> &'static str {
    if mode == "light" { return "light"; }
    if mode == "dark" { return "dark"; }
    static STYLE: OnceLock<Mutex<(Instant, bool)>> = OnceLock::new();
    let mut cached = STYLE.get_or_init(|| Mutex::new((Instant::now(), apps_use_light()))).lock().unwrap();
    if cached.0.elapsed() >= Duration::from_secs(2) {
        *cached = (Instant::now(), apps_use_light());
    }
    if cached.1 { "light" } else { "dark" }
}

fn apps_use_light() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let key: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0".encode_utf16().collect();
    let name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut value = 1u32;
    let mut len = 4u32;
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD,
        std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut len) };
    status != 0 || value != 0
}
