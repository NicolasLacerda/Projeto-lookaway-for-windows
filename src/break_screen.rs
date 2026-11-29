use super::{hide, now_epoch, now_epoch_ms, Eng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex, OnceLock},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct MessageSets {
    short: Vec<String>,
    long: Vec<String>,
}

impl MessageSets {
    pub(super) fn normalize(&mut self) {
        for list in [&mut self.short, &mut self.long] {
            for item in list.iter_mut() { *item = item.trim().chars().take(240).collect(); }
            list.retain(|item| !item.is_empty());
        }
    }
    pub(super) fn choose(&self, long: bool) -> Option<String> {
        use std::hash::{BuildHasher, RandomState};
        let list = if long { &self.long } else { &self.short };
        if list.is_empty() { return None; }
        let index = RandomState::new().hash_one(now_epoch_ms()) % list.len() as u64;
        Some(list[index as usize].clone())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Appearance {
    pub style: String,
    pub display: String,
    texture: String,
    color: String,
    title: String,
    message: String,
    show_clock: bool,
    show_timer: bool,
    rotate_messages: bool,
    lock_on_start: bool,
    end_early: bool,
    pub hold_at_end: bool,
    pub escape_action: String,
    pub hide_title: bool,
    pub hide_subtitle: bool,
    pub photo_name: String,
    pub photo_revision: String,
    pub gradient: String,
    pub gradient_start: String,
    pub gradient_end: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            style: "cover".into(),
            display: "all".into(),
            texture: "linen".into(),
            color: "tan".into(),
            title: String::new(),
            message: String::new(),
            show_clock: true,
            show_timer: true,
            rotate_messages: false,
            lock_on_start: false,
            end_early: false,
            hold_at_end: false,
            escape_action: "skip".into(),
            hide_title: false,
            hide_subtitle: false,
            photo_name: String::new(),
            photo_revision: String::new(),
            gradient: "time".into(),
            gradient_start: "#46328b".into(),
            gradient_end: "#fa8985".into(),
        }
    }
}

impl Appearance {
    pub(super) fn can_end(&self, elapsed: u32, duration: u32) -> bool {
        self.end_early && elapsed >= 8 && elapsed < duration && u64::from(elapsed) * 5 >= u64::from(duration) * 4
    }

    pub(super) fn lock_if_enabled(&self) {
        #[cfg(windows)]
        if self.lock_on_start { unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation(); } }
    }

    pub(super) fn normalize(&mut self) {
        if !matches!(self.style.as_str(), "split" | "cover") { self.style = "cover".into(); }
        if !matches!(self.display.as_str(), "active" | "primary" | "all")
            && !(self.display.starts_with("display:") && self.display.len() <= 160) { self.display = "all".into(); }
        if !matches!(self.texture.as_str(), "linen" | "leather" | "mat" | "metal") {
            self.texture = "linen".into();
        }
        if !matches!(self.color.as_str(), "tan" | "black" | "blue" | "green" | "red" | "purple" | "slate" | "gray") {
            self.color = "tan".into();
        }
        if self.color == "slate" { self.color = "gray".into(); }
        if !matches!(self.escape_action.as_str(), "skip" | "60" | "300" | "900" | "none") { self.escape_action = "skip".into(); }
        self.title = self.title.trim().chars().take(90).collect();
        self.message = self.message.trim().chars().take(240).collect();
        self.photo_name = self.photo_name.chars().filter(|c| !c.is_control()).take(120).collect();
        self.photo_revision = self.photo_revision.chars().filter(char::is_ascii_hexdigit).take(32).collect();
        if !matches!(self.gradient.as_str(), "time" | "custom") && !self.gradient.parse::<u8>().is_ok_and(|n| (1..=30).contains(&n)) {
            self.gradient = "time".into();
        }
        for (color, fallback) in [(&mut self.gradient_start, "#46328b"), (&mut self.gradient_end, "#fa8985")] {
            if color.len() != 7 || !color.starts_with('#') || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit) { *color = fallback.into(); }
        }
    }
}

pub(super) fn valid_background(name: &str) -> bool {
    matches!(name, "wallpaper" | "photo" | "gradient" | "vortex" | "nebula" | "galaxy" |
        "hyperspace" | "starfield" | "star-trails" | "starscape" | "aurora" | "rays" | "plasma-marble" |
        "plasma-ghost" | "stacked-waves" | "gentle-glow" | "glow-dots" | "silk-curtain" | "slipstream" | "fireflies" | "topography")
}

// Only raster content from the file chooser is accepted. The original user's photo
// never moves, and preferences store only its display name and a small revision.
fn photo_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map(|dir| dir.join("break-photo.webp")).map_err(|e| e.to_string())
}

#[tauri::command]
pub(super) async fn import_break_photo(window: WebviewWindow, app: AppHandle, image: String) -> Result<String, String> {
    use base64::Engine as _;
    use std::{hash::{Hash, Hasher}, io::{Cursor, Write}};
    if window.label() != "settings" { return Err("Open Settings to import a photo.".into()); }
    if image.len() > 32 * 1024 * 1024 { return Err("Choose a smaller image.".into()); }
    let bytes = base64::engine::general_purpose::STANDARD.decode(image).map_err(|_| "Invalid image data.")?;
    let reader = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::WebP);
    let (width, height) = reader.into_dimensions().map_err(|_| "This image could not be read.")?;
    if width == 0 || height == 0 || width > 8192 || height > 8192 || u64::from(width) * u64::from(height) > 40_000_000 {
        return Err("This image is too large to display.".into());
    }
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hash);
    let revision = format!("{:x}", hash.finish());
    let target = photo_path(&app)?;
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    let temp = target.with_extension(format!("{}-{}.tmp", std::process::id(), now_epoch_ms()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e| e.to_string())?;
    let result = file.write_all(&bytes).and_then(|()| { drop(file); std::fs::rename(&temp, &target) });
    if let Err(e) = result { let _ = std::fs::remove_file(temp); return Err(e.to_string()); }
    Ok(revision)
}

#[tauri::command]
pub(super) async fn break_photo_data(window: WebviewWindow, app: AppHandle) -> Option<String> {
    use base64::Engine as _;
    if window.label() != "settings" && !is_surface(window.label()) { return None; }
    let path = photo_path(&app).ok()?;
    if std::fs::metadata(&path).ok()?.len() > 24 * 1024 * 1024 { return None; }
    let bytes = std::fs::read(path).ok()?;
    Some(format!("data:image/webp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[tauri::command]
pub(super) async fn remove_break_photo(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    if window.label() != "settings" { return Err("Open Settings to remove the imported photo.".into()); }
    match std::fs::remove_file(photo_path(&app)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

// The preview reuses the real overlay, without starting a scheduled break or writing statistics.
#[tauri::command]
pub(super) fn preview_break_screen(app: AppHandle, eng: State<Eng>) {
    let e = eng.0.lock().unwrap();
    if e.brk.is_some() || e.returning != 0 { return; }
    let mut snap = e.snap(now_epoch());
    snap["preview_message"] = json!(e.s.break_messages.choose(false));
    show_surfaces(&app, &e.s.break_appearance.display, Some(json!({
        "snap": snap, "expires_at": now_epoch_ms() + 12_000
    })));
}

#[tauri::command]
pub(super) fn close_break_preview(app: AppHandle, eng: State<Eng>) {
    let e = eng.0.lock().unwrap();
    if e.brk.is_none() && preview_state().lock().unwrap().is_some() { hide(&app, "overlay"); }
}

#[tauri::command]
pub(super) fn break_displays(app: AppHandle) -> Vec<Value> { super::wellness::displays(&app) }

static PRESENTATION: AtomicU64 = AtomicU64::new(0);
static PREVIEW: OnceLock<Mutex<Option<Value>>> = OnceLock::new();
fn preview_state() -> &'static Mutex<Option<Value>> { PREVIEW.get_or_init(|| Mutex::new(None)) }

#[tauri::command]
pub(super) fn break_preview_state(window: WebviewWindow) -> Option<Value> {
    if !is_surface(window.label()) { return None; }
    preview_state().lock().unwrap().clone()
}

fn is_surface(label: &str) -> bool {
    label == "overlay" || label.strip_prefix("overlay-monitor-").is_some_and(|s| s.parse::<usize>().is_ok())
}

pub(super) fn hide_surfaces(app: &AppHandle) {
    let generation = PRESENTATION.fetch_add(1, Ordering::SeqCst) + 1;
    *preview_state().lock().unwrap() = None;
    for (label, window) in app.webview_windows() {
        if is_surface(&label) {
            let animate_close = stop_split(&label);
            let _ = app.emit_to(label.as_str(), "break-surface-hidden", ());
            if animate_close {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(520));
                    if generation == PRESENTATION.load(Ordering::SeqCst) { let _ = window.hide(); }
                });
            } else { let _ = window.hide(); }
        }
    }
}

pub(super) fn show_surfaces(app: &AppHandle, selected: &str, preview: Option<Value>) {
    let generation = PRESENTATION.fetch_add(1, Ordering::SeqCst) + 1;
    *preview_state().lock().unwrap() = preview;
    let app = app.clone();
    let selected = selected.to_owned();
    std::thread::spawn(move || {
        let initial = super::wellness::target_displays(&app, &selected);
        let preferred = initial.first().and_then(|m| m.name()).cloned();
        // Fix "active display" at the start of the break. Moving the pointer to the
        // Skip button must not move the whole surface to another display.
        let selector = if selected == "active" {
            preferred.as_deref().map(|s| format!("display:{s}")).unwrap_or(selected.clone())
        } else { selected.clone() };
        let mut placed = HashMap::new();
        while generation == PRESENTATION.load(Ordering::SeqCst) {
            let mut monitors = super::wellness::target_displays(&app, &selector);
            if selected == "all" {
                monitors.sort_by_key(|m| (m.name() != preferred.as_ref(), m.position().x, m.position().y));
            }
            if monitors.is_empty() { std::thread::sleep(std::time::Duration::from_millis(500)); continue; }
            let count = monitors.len();
            for (i, monitor) in monitors.into_iter().enumerate() {
                let geometry = (*monitor.position(), *monitor.size(), monitor.scale_factor().to_bits());
                if placed.get(&i) == Some(&geometry) { continue; }
                let label = if i == 0 { "overlay".to_owned() } else { format!("overlay-monitor-{i}") };
                let window = app.get_webview_window(&label).or_else(|| {
                    if i == 0 { return None; }
                    let w = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("overlay.html".into()))
                        .transparent(true).decorations(false).always_on_top(true).skip_taskbar(true)
                        .resizable(false).shadow(false).focused(false).visible(false).build().ok()?;
                    super::square_window(&w);
                    let mirror = w.clone();
                    w.on_window_event(move |event| {
                        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                            api.prevent_close();
                            // Closing the surface is subject to the same break discipline on every display.
                            let _ = mirror.emit_to(mirror.label(), "break-close-request", ());
                        }
                    });
                    Some(w)
                });
                if generation != PRESENTATION.load(Ordering::SeqCst) { return; }
                if let Some(w) = window {
                    let first_show = !placed.contains_key(&i);
                    let _ = w.set_position(geometry.0);
                    let _ = w.set_size(geometry.1);
                    let _ = w.show();
                    if i == 0 && first_show { let _ = w.set_focus(); }
                    let _ = app.emit_to(label.as_str(), "break-surface-shown", ());
                    placed.insert(i, geometry);
                }
            }
            placed.retain(|i, _| {
                if *i < count { return true; }
                let label = format!("overlay-monitor-{i}");
                stop_split(&label);
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = app.emit_to(label.as_str(), "break-surface-hidden", ());
                    let _ = w.hide();
                }
                false
            });
            std::thread::sleep(std::time::Duration::from_millis(650));
        }
    });
}

#[tauri::command]
pub(super) fn lock_workstation(window: WebviewWindow) -> Result<(), String> {
    if !is_surface(window.label()) { return Err("Only the break screen can lock the session.".into()); }
    #[cfg(windows)]
    if unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() } != 0 { return Ok(()); }
    Err("Windows could not lock this session.".into())
}

type SplitState = (Arc<AtomicU64>, bool, Option<std::time::Instant>);
static SPLITS: OnceLock<Mutex<HashMap<String, SplitState>>> = OnceLock::new();
fn stop_split(label: &str) -> bool {
    let mut states = SPLITS.get_or_init(Mutex::default).lock().unwrap();
    let Some((token, animate, closing)) = states.get_mut(label) else { return false; };
    let old = token.load(Ordering::SeqCst);
    if old % 2 == 0 { return *animate && closing.is_some_and(|t| t.elapsed().as_millis() < 520); }
    token.store(old + 1, Ordering::SeqCst);
    *closing = Some(std::time::Instant::now());
    *animate
}

#[cfg(test)]
mod tests {
    use super::{Appearance, MessageSets};

    #[test]
    fn early_completion_is_opt_in_and_uses_actual_rest_time() {
        let mut a = Appearance::default();
        assert!(!a.lock_on_start && !a.can_end(20, 25));
        a.end_early = true;
        assert!(!a.can_end(19, 25));
        assert!(a.can_end(20, 25));
        assert!(!a.can_end(7, 8));
        assert!(!a.can_end(25, 25));
    }

    #[test]
    fn short_and_long_messages_remain_independent() {
        let mut pool = MessageSets { short: vec![" ".into(), "  Look outside ".into()], long: vec![] };
        pool.normalize();
        assert_eq!(pool.choose(false).as_deref(), Some("Look outside"));
        assert!(pool.choose(true).is_none());
    }
}

#[tauri::command]
pub(super) fn sync_split_desktop(window: WebviewWindow, enabled: bool, reduced_motion: bool) {
    if !is_surface(window.label()) { return; }
    if !enabled { stop_split(window.label()); return; }
    let (token, generation) = {
        let mut states = SPLITS.get_or_init(Mutex::default).lock().unwrap();
        let (token, animated, closing) = states.entry(window.label().into()).or_default();
        *animated = !reduced_motion;
        *closing = None;
        let generation = (token.load(Ordering::SeqCst) + 1) | 1;
        token.store(generation, Ordering::SeqCst);
        (token.clone(), generation)
    };
    #[cfg(windows)]
    if enabled {
        if let Ok(hwnd) = window.hwnd() {
            let host = hwnd.0 as usize;
            std::thread::spawn(move || live::present(host, reduced_motion, generation, token));
        }
    }
}

// Two normal-size magnifier controls recompose live desktop strips. No screen pixels
// go through IPC or into an image file. A driver that cannot create the controls
// leaves the transparent edges of the WebView showing the desktop in place.
#[cfg(windows)]
mod live {
    use super::{Arc, AtomicU64, Ordering};
    use std::{ptr::null_mut, thread, time::{Duration, Instant}};
    use windows_sys::{
        core::w,
        Win32::{
            Foundation::{HWND, RECT},
            Graphics::Gdi::InvalidateRect,
            UI::{Magnification::*, WindowsAndMessaging::*},
        },
    };

    struct Strip { host: HWND, glass: HWND, placed: Option<(i32, i32, i32, i32)> }
    impl Drop for Strip {
        fn drop(&mut self) { unsafe { DestroyWindow(self.host); } }
    }
    impl Strip {
        unsafe fn new(owner: HWND) -> Option<Self> {
            let host = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("STATIC"), null_mut(), WS_POPUP | WS_CLIPCHILDREN, 0, 0, 1, 1,
                owner, null_mut(), null_mut(), null_mut(),
            );
            if host.is_null() { return None; }
            let glass = CreateWindowExW(0, WC_MAGNIFIER, null_mut(), WS_CHILD | WS_VISIBLE,
                0, 0, 1, 1, host, null_mut(), null_mut(), null_mut());
            let strip = Self { host, glass, placed: None };
            if glass.is_null() || SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA) == 0 { return None; }
            Some(strip)
        }

        unsafe fn place(&mut self, src: RECT, dst_y: i32) -> bool {
            let w = src.right - src.left;
            let h = src.bottom - src.top;
            let geometry = (src.left, dst_y, w, h);
            if self.placed != Some(geometry) {
                SetWindowPos(self.host, HWND_TOPMOST, src.left, dst_y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                SetWindowPos(self.glass, null_mut(), 0, 0, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
                self.placed = Some(geometry);
            }
            if MagSetWindowSource(self.glass, src) == 0 { return false; }
            InvalidateRect(self.glass, std::ptr::null(), 0);
            true
        }
    }

    struct Magnification;
    impl Drop for Magnification { fn drop(&mut self) { unsafe { MagUninitialize(); } } }

    pub fn present(owner: usize, reduced: bool, generation: u64, token: Arc<AtomicU64>) {
        unsafe {
            let owner = owner as HWND;
            if MagInitialize() == 0 { return; }
            let _runtime = Magnification;
            let Some(mut top) = Strip::new(owner) else { return; };
            let Some(mut bottom) = Strip::new(owner) else { return; };
            let mut exclude = [owner, top.host, bottom.host];
            for control in [top.glass, bottom.glass] {
                if MagSetWindowFilterList(control, MW_FILTERMODE_EXCLUDE, 3, exclude.as_mut_ptr()) == 0 { return; }
            }
            let start = Instant::now();
            let mut closing: Option<(Instant, f64)> = None;
            let mut progress = if reduced { 1.0 } else { 0.0 };
            let mut msg = MSG::default();
            loop {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if IsWindowVisible(owner) == 0 {
                    if start.elapsed() < Duration::from_millis(160) {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    break;
                }
                let current = token.load(Ordering::SeqCst);
                if current != generation {
                    if current != generation + 1 || reduced { break; }
                    let (exit, from) = *closing.get_or_insert_with(|| (Instant::now(), progress));
                    let t = (exit.elapsed().as_secs_f64() / 0.48).min(1.0);
                    progress = from * (1.0 - t*t*(3.0-2.0*t));
                    if t >= 1.0 { break; }
                } else if !reduced {
                    let t = (start.elapsed().as_secs_f64() / 0.70).min(1.0);
                    // Normalized center-gap width in the public 30 fps split demonstration.
                    const OPEN: [f64; 11] = [0.0,0.133,0.351,0.561,0.735,0.855,0.928,0.971,0.991,0.998,1.0];
                    let sample = t * 10.0;
                    let i = (sample.floor() as usize).min(9);
                    progress = OPEN[i] + (OPEN[i+1]-OPEN[i])*(sample-i as f64);
                }
                let mut rect = RECT::default();
                if GetWindowRect(owner, &mut rect) == 0 { break; }
                let height = rect.bottom - rect.top;
                if height < 4 || rect.right <= rect.left { break; }
                let mid = rect.top + height / 2;
                let shift = (f64::from(height) * 0.41 * progress).round() as i32;
                let upper = RECT { top: rect.top + shift, bottom: mid, ..rect };
                let lower = RECT { top: mid, bottom: rect.bottom - shift, ..rect };
                if !top.place(upper, rect.top) || !bottom.place(lower, mid + shift) { break; }
                thread::sleep(Duration::from_millis(if progress < 1.0 { 16 } else { 50 }));
            }
        }
    }
}
