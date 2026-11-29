use super::{
    hide, now_epoch_ms, play_sound, AppHandle, Emitter, Engine, LogicalSize, Manager,
    PhysicalPosition, Settings, TimedNudge,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub style: String,
    pub ripple: bool,
    pub combine: bool,
    pub duration_secs: u64,
    pub size: u32,
    pub custom: Vec<Reminder>,
    pub display: String,
    pub hide_recordings: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            style: "glass".into(),
            ripple: true,
            combine: true,
            duration_secs: super::WELLNESS_REMINDER_SECS,
            size: 100,
            custom: vec![Reminder::water()],
            display: "active".into(),
            hide_recordings: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Reminder {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub size: u32,
    pub interval_secs: u32,
    pub keep_progress_after_break: bool,
    pub sound: String,
    pub manual: bool,
    pub enabled: bool,
}

impl Default for Reminder {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            icon: "drop".into(),
            size: 100,
            interval_secs: 1800,
            keep_progress_after_break: false,
            sound: String::new(),
            manual: false,
            enabled: true,
        }
    }
}

const WATER_ID: &str = "hourly-water";

impl Reminder {
    fn water() -> Self {
        Self {
            id: WATER_ID.into(),
            title: "Beber água".into(),
            interval_secs: 60 * 60,
            keep_progress_after_break: true,
            ..Self::default()
        }
    }
}

impl Preferences {
    pub fn add_water_reminder_if_missing(&mut self) {
        let water = Reminder::water();
        if self.custom.len() < 5 && !self.custom.iter().any(|r| {
            r.id == water.id || matches!(r.title.to_lowercase().as_str(),
                "beber água" | "beber agua" | "drink water" | "drink some water")
        }) {
            self.custom.push(water);
        }
    }

    pub fn normalize(&mut self) {
        if self.style != "classic" {
            self.style = "glass".into();
        }
        if !matches!(self.display.as_str(), "active" | "all" | "primary")
            && (!self.display.starts_with("display:") || self.display.len() > 160)
        {
            self.display = "active".into();
        }
        self.duration_secs = self.duration_secs.clamp(3, 60);
        self.size = self.size.clamp(75, 150);
        let mut ids = HashSet::new();
        self.custom.retain_mut(|r| {
            r.title = r.title.trim().chars().take(64).collect();
            if !matches!(
                r.icon.as_str(),
                "drop" | "breath" | "stretch" | "walk" | "sun" | "heart" | "leaf" | "cup"
            ) {
                r.icon = "drop".into();
            }
            if !matches!(
                r.sound.as_str(),
                "bell-start.mp3"
                    | "bubbles-start.mp3"
                    | "harp-start.mp3"
                    | "flute-start.mp3"
                    | "piano-start.mp3"
                    | "twinkle-start.mp3"
                    | "whoosh-start.mp3"
                    | "original-start.mp3"
                    | "reminder-blink-1.wav"
                    | "reminder-posture-1.wav"
            ) {
                r.sound.clear();
            }
            r.size = r.size.clamp(75, 150);
            r.interval_secs = r.interval_secs.clamp(60, 86400);
            !r.title.is_empty()
                && !r.id.is_empty()
                && r.id.len() <= 64
                && r.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                && ids.insert(r.id.clone())
        });
        self.custom.truncate(5);
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) elapsed: HashMap<String, u32>,
    pending: Vec<String>,
    on_surface: Vec<String>,
    docked: Vec<String>,
    mirror_frame: Option<(serde_json::Value, f64, f64, bool)>,
}

#[derive(Clone, Serialize)]
pub(super) struct Card {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub icon: String,
    pub size: u32,
    pub manual: bool,
    pub sound: String,
}

pub(super) fn card(s: &Settings, key: &str) -> Option<Card> {
    if matches!(key, "blink" | "posture") {
        let (title, sound) = if key == "blink" {
            (
                "Blink",
                if s.sound_blink {
                    "reminder-blink-1.wav"
                } else {
                    ""
                },
            )
        } else {
            (
                "Fix posture",
                if s.sound_posture {
                    "reminder-posture-1.wav"
                } else {
                    ""
                },
            )
        };
        return Some(Card {
            id: key.into(),
            kind: key.into(),
            title: title.into(),
            icon: key.into(),
            size: s.wellness.size,
            manual: false,
            sound: sound.into(),
        });
    }
    let id = key.strip_prefix("custom:")?;
    s.wellness.custom.iter().find(|r| r.id == id).map(|r| Card {
        id: key.into(),
        kind: if r.id == WATER_ID { "water" } else { "custom" }.into(),
        title: r.title.clone(),
        icon: r.icon.clone(),
        size: r.size,
        manual: r.manual,
        sound: r.sound.clone(),
    })
}

pub(super) fn tick(e: &mut Engine) {
    if e.s.blink {
        e.blink_t = e.blink_t.saturating_add(1);
    }
    if e.s.posture {
        e.post_t = e.post_t.saturating_add(1);
    }
    for r in &e.s.wellness.custom {
        if r.enabled
            && !e
                .wellness
                .pending
                .iter()
                .any(|k| k.strip_prefix("custom:") == Some(&r.id))
        {
            let elapsed = e.wellness.elapsed.entry(r.id.clone()).or_default();
            *elapsed = elapsed.saturating_add(1);
        }
    }
}

pub(super) fn reset_after_break(e: &mut Engine) {
    if e.s.reset_timers_after_break {
        e.blink_t = 0;
        e.post_t = 0;
        e.wellness.elapsed.retain(|id, _| {
            e.s.wellness.custom.iter().any(|r| r.id == *id && r.keep_progress_after_break)
        });
    }
}

fn take_due(e: &mut Engine) -> Vec<Card> {
    let mut keys = Vec::new();
    if e.s.blink && e.blink_t >= e.s.blink_secs {
        keys.push("blink".to_owned());
    }
    if e.s.posture && e.post_t >= e.s.posture_secs {
        keys.push("posture".to_owned());
    }
    for r in &e.s.wellness.custom {
        if r.enabled && e.wellness.elapsed.get(&r.id).copied().unwrap_or(0) >= r.interval_secs {
            keys.push(format!("custom:{}", r.id));
        }
    }
    if !e.s.wellness.combine {
        keys.truncate(1);
    }
    for key in &keys {
        match key.as_str() {
            "blink" => e.blink_t = 0,
            "posture" => e.post_t = 0,
            _ => {
                if let Some(id) = key.strip_prefix("custom:") {
                    e.wellness.elapsed.remove(id);
                }
            }
        }
    }
    keys.iter().filter_map(|k| card(&e.s, k)).collect()
}

pub(super) fn dispatch_due(app: &AppHandle, e: &mut Engine) {
    if e.timed_nudge.is_none() {
        let items = take_due(e);
        if !items.is_empty() {
            show(app, e, &items, true);
        }
    }
}

pub(super) fn show(app: &AppHandle, e: &mut Engine, items: &[Card], play: bool) {
    e.wellness.on_surface = items
        .iter()
        .filter(|c| c.manual)
        .map(|c| c.id.clone())
        .collect();
    for key in &e.wellness.on_surface {
        if !e.wellness.pending.contains(key) {
            e.wellness.pending.push(key.clone());
        }
    }
    sync_dock(app, e);
    if play {
        if let Some(c) = items.iter().find(|c| !c.sound.is_empty()) {
            play_sound(app, &c.sound, e.s.volume_reminders);
        }
    }
    let kind = if items.len() == 1 {
        &items[0].kind
    } else {
        "combined"
    };
    super::present_nudge_surface(app, e, kind, 0, items, !play);
}

pub(super) fn lifetime(items: &[Card], seconds: u64) -> Option<TimedNudge> {
    items.iter().any(|c| !c.manual).then(|| TimedNudge {
        expires_at_ms: now_epoch_ms() + seconds * 1000,
        dismiss_on_motion: false,
    })
}

pub(super) fn park(app: &AppHandle, e: &mut Engine) {
    e.wellness.on_surface.clear();
    sync_dock(app, e);
}

pub(super) fn expire(app: &AppHandle, e: &mut Engine) {
    let held: Vec<_> = e
        .wellness
        .on_surface
        .iter()
        .filter_map(|key| card(&e.s, key))
        .collect();
    if held.is_empty() {
        hide(app, "nudge");
        hide(app, "dim");
    } else {
        show(app, e, &held, false);
    }
}

pub(super) fn acknowledge(app: &AppHandle, e: &mut Engine, id: &str) {
    if !e.wellness.pending.iter().any(|key| key == id) {
        return;
    }
    e.wellness.pending.retain(|key| key != id);
    let on_surface = e.wellness.on_surface.iter().any(|key| key == id);
    e.wellness.on_surface.retain(|key| key != id);
    sync_dock(app, e);
    if on_surface {
        if e.timed_nudge.is_some() {
            let _ = app.emit_to("nudge", "wellness-done", id);
            for (label, _) in app.webview_windows() {
                if label.starts_with("wellness-mirror-") {
                    let _ = app.emit_to(label.as_str(), "wellness-done", id);
                }
            }
        } else {
            expire(app, e);
        }
    }
}

pub(super) fn reconcile(app: &AppHandle, e: &mut Engine) {
    e.wellness
        .elapsed
        .retain(|id, _| e.s.wellness.custom.iter().any(|r| r.enabled && r.id == *id));
    let removed: Vec<_> = e
        .wellness
        .pending
        .iter()
        .filter(|key| {
            !e.s.wellness
                .custom
                .iter()
                .any(|r| r.enabled && r.manual && key.strip_prefix("custom:") == Some(&r.id))
        })
        .cloned()
        .collect();
    for key in removed {
        acknowledge(app, e, &key);
    }
    if !e.wellness.docked.is_empty() {
        e.wellness.docked.clear();
        sync_dock(app, e);
    }
}

pub(super) fn sync_dock(app: &AppHandle, e: &mut Engine) {
    let keys: Vec<_> = e
        .wellness
        .pending
        .iter()
        .filter(|key| e.brk.is_none() && e.returning == 0 && !e.wellness.on_surface.contains(key))
        .cloned()
        .collect();
    if keys == e.wellness.docked {
        return;
    }
    let Some(w) = app.get_webview_window("wellness-dock") else {
        return;
    };
    if keys.is_empty() {
        let _ = w.hide();
    } else {
        let items: Vec<_> = keys.iter().filter_map(|k| card(&e.s, k)).collect();
        let _ = w.set_size(LogicalSize::new((items.len() * 48 + 12) as f64, 58.0));
        if let Ok(Some(mon)) = app
            .get_webview_window("nudge")
            .map(|n| n.current_monitor())
            .unwrap_or_else(|| app.primary_monitor())
        {
            if let Ok(size) = w.outer_size() {
                let pos = mon.position();
                let _ = w.set_position(PhysicalPosition::new(
                    pos.x + (mon.size().width as i32 - size.width as i32) / 2,
                    pos.y + (10.0 * mon.scale_factor()) as i32,
                ));
            }
        }
        let _ = app.emit_to("wellness-dock", "wellness-dock-items", &items);
        let _ = w.show();
    }
    e.wellness.docked = keys;
}

pub(super) fn dimensions(items: &[Card]) -> (f64, f64) {
    let mut icons_width: f64 = 0.0;
    let mut pills_width: f64 = 0.0;
    let mut icons_height: f64 = 0.0;
    let mut pills_height: f64 = 0.0;
    let mut largest_pill: f64 = 0.0;
    for c in items {
        let scale = f64::from(c.size) / 100.0;
        if c.kind == "custom" {
            let label = c.title.chars().count() as f64;
            let w = (94.0 + label * 14.0).clamp(170.0, 448.0) + if c.manual { 79.0 } else { 0.0 };
            pills_width = pills_width.max(w * scale);
            pills_height += 70.0 * scale + 13.0;
            largest_pill = largest_pill.max(scale);
        } else {
            // Edited water captions can be wider than the round icon.
            let caption_width = if c.kind == "water" { c.title.chars().count() as f64 * 14.0 } else { 0.0 };
            icons_width += caption_width.max(126.0) * scale;
            icons_height = icons_height.max(if c.kind == "posture" {
                378.0 * scale
            } else {
                116.0 * scale
            });
        }
    }
    (
        icons_width + pills_width + 26.0,
        icons_height.max(pills_height + 211.0 * largest_pill) + 26.0,
    )
}

pub(super) fn displays(app: &AppHandle) -> Vec<serde_json::Value> {
    app.available_monitors().unwrap_or_default().iter().enumerate().filter_map(|(i,m)| {
        m.name().map(|id| serde_json::json!({"id": format!("display:{id}"), "name":format!("Display {} · {} × {}",i+1,m.size().width,m.size().height)}))
    }).collect()
}

pub(super) fn target_displays(app: &AppHandle, selection: &str) -> Vec<tauri::Monitor> {
    let mut monitors = app.available_monitors().unwrap_or_default();
    let selected = if let Some(id) = selection.strip_prefix("display:") {
        monitors
            .iter()
            .find(|m| m.name().is_some_and(|n| n == id))
            .cloned()
    } else if selection == "primary" {
        app.primary_monitor().ok().flatten()
    } else {
        None
    };
    let chosen = selected
        .or_else(|| {
            super::cursor_pos().and_then(|(x, y)| {
                app.monitor_from_point(f64::from(x), f64::from(y))
                    .ok()
                    .flatten()
            })
        })
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(main) = chosen {
        if selection != "all" {
            return vec![main];
        }
        monitors.retain(|m| m.position() != main.position());
        monitors.insert(0, main);
    }
    monitors
}

pub(super) fn place(
    win: &tauri::WebviewWindow,
    mon: &tauri::Monitor,
    w: f64,
    h: f64,
    anchor: &str,
) {
    let sf = mon.scale_factor();
    let available = mon.work_area();
    let (left, top) = (available.position.x, available.position.y);
    let sw = available.size.width as i32;
    let sh = available.size.height as i32;
    let width = (w * sf).ceil().min(f64::from(sw)) as i32;
    let height = (h * sf).ceil().min(f64::from(sh)) as i32;
    let margin = (16.0 * sf) as i32;
    let x = if anchor.contains("left") {
        left + margin
    } else if anchor.contains("right") {
        left + sw - width - margin
    } else {
        left + (sw - width) / 2
    };
    let y = if anchor.starts_with("top") {
        top + margin
    } else if anchor.starts_with("bottom") || anchor == "cursor" {
        top + sh - height - margin
    } else {
        top + (sh - height) / 2
    };
    let (x, y) = if anchor == "cursor" {
        super::cursor_pos()
            .filter(|(px, py)| *px >= left && *px < left + sw && *py >= top && *py < top + sh)
            .map(|(px, py)| (px + margin, py + margin))
            .unwrap_or((x, y))
    } else {
        (x, y)
    };
    let _ = win.set_position(PhysicalPosition::new(
        x.clamp(left, left + sw - width),
        y.clamp(top, top + sh - height),
    ));
    let _ = win.set_size(tauri::PhysicalSize::new(width as u32, height as u32));
}

pub(super) fn ensure_mirrors(app: &AppHandle) {
    let count = app.available_monitors().map(|m| m.len()).unwrap_or(1);
    for i in 1..count {
        for (prefix, url) in [
            ("wellness-mirror-", "nudge.html"),
            ("wellness-shade-", "dim.html"),
        ] {
            let label = format!("{prefix}{i}");
            if app.get_webview_window(&label).is_none() {
                let built = tauri::WebviewWindowBuilder::new(
                    app,
                    label,
                    tauri::WebviewUrl::App(url.into()),
                )
                .transparent(true)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .shadow(false)
                .focused(false)
                .focusable(false)
                .visible(false)
                .build();
                if let Ok(w) = built {
                    let _ = w.set_ignore_cursor_events(true);
                    if app
                        .get_webview_window("nudge")
                        .is_some_and(|main| capture::enabled(&main))
                    {
                        let _ = capture::apply_one(&w, true);
                    }
                }
            }
        }
    }
}

pub(super) fn clear_mirrors(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("wellness-mirror-") || label.starts_with("wellness-shade-") {
            let _ = w.hide();
        }
    }
}

// Sample only the small area behind an entering, stationary reminder. The pixels
// go directly to that webview's ripple shader and are discarded after the wave.
#[cfg(windows)]
pub(super) fn backdrop(win: &tauri::WebviewWindow, enabled: bool) -> Option<String> {
    use base64::Engine as _;
    use image::ImageEncoder;
    use windows_sys::Win32::Graphics::Gdi::*;
    if !enabled || win.is_visible().ok()? {
        return None;
    }
    let p = win.outer_position().ok()?;
    let s = win.inner_size().ok()?;
    let (w, h) = (s.width, s.height);
    let pixels = w.checked_mul(h)? as usize;
    if pixels == 0 || pixels > 1_200_000 {
        return None;
    }
    for (label, other) in win.app_handle().webview_windows() {
        if !capture::reminder_window(&label) || !other.is_visible().unwrap_or(false) {
            continue;
        }
        let q = other.outer_position().ok()?;
        let t = other.outer_size().ok()?;
        let overlaps = i64::from(p.x) < i64::from(q.x) + i64::from(t.width)
            && i64::from(q.x) < i64::from(p.x) + i64::from(w)
            && i64::from(p.y) < i64::from(q.y) + i64::from(t.height)
            && i64::from(q.y) < i64::from(p.y) + i64::from(h);
        if overlaps {
            return None;
        }
    }
    let rgb = unsafe {
        if windows_sys::Win32::Graphics::Dwm::DwmFlush() < 0 {
            return None;
        }
        let desktop = GetDC(std::ptr::null_mut());
        if desktop.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(desktop);
        if dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), desktop);
            return None;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w as i32;
        info.bmiHeader.biHeight = -(h as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut data = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            desktop,
            &info,
            DIB_RGB_COLORS,
            &mut data,
            std::ptr::null_mut(),
            0,
        );
        let mut rgb = Vec::new();
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            if !old.is_null()
                && !data.is_null()
                && BitBlt(dc, 0, 0, w as i32, h as i32, desktop, p.x, p.y, SRCCOPY) != 0
            {
                GdiFlush();
                let bgra = std::slice::from_raw_parts(data.cast::<u8>(), pixels * 4);
                rgb.reserve(pixels * 3);
                for px in bgra.chunks_exact(4) {
                    rgb.extend_from_slice(&[px[2], px[1], px[0]]);
                }
            }
            if !old.is_null() {
                SelectObject(dc, old);
            }
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), desktop);
        rgb
    };
    if rgb.is_empty() {
        return None;
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Sub,
    )
    .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
    .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

#[cfg(not(windows))]
pub(super) fn backdrop(_: &tauri::WebviewWindow, _: bool) -> Option<String> {
    None
}

fn mirror_one(
    app: &AppHandle,
    i: usize,
    mon: &tauri::Monitor,
    e: &Engine,
    w: f64,
    h: f64,
    manual: bool,
    payload: &serde_json::Value,
) {
    let label = format!("wellness-mirror-{i}");
    let Some(win) = app.get_webview_window(&label) else {
        return;
    };
    if e.s.wellness.hide_recordings
        && !capture::enabled(&win)
        && capture::apply_one(&win, true).is_err()
    {
        return;
    }
    if e.s.dim_reminders && !manual {
        if let Some(shade) = app.get_webview_window(&format!("wellness-shade-{i}")) {
            if e.s.wellness.hide_recordings
                && !capture::enabled(&shade)
                && capture::apply_one(&shade, true).is_err()
            {
                return;
            }
            let _ = shade.set_position(*mon.position());
            let _ = shade.set_size(*mon.size());
            let _ = shade.show();
        }
    }
    place(&win, mon, w, h, &e.s.alert_position);
    let _ = win.set_ignore_cursor_events(!manual);
    let mut local = payload.clone();
    local["backdrop"] = serde_json::json!(backdrop(
        &win,
        e.s.wellness.ripple && e.s.wellness.style == "glass"
    ));
    let _ = win.show();
    let _ = app.emit_to(label.as_str(), "nudge", local);
}

pub(super) fn mirror(
    app: &AppHandle,
    monitors: &[tauri::Monitor],
    e: &mut Engine,
    w: f64,
    h: f64,
    manual: bool,
    payload: &serde_json::Value,
) {
    e.wellness.mirror_frame = (monitors.len() > 1).then(|| (payload.clone(), w, h, manual));
    let mut missing = false;
    for (i, mon) in monitors.iter().enumerate().skip(1) {
        if app
            .get_webview_window(&format!("wellness-mirror-{i}"))
            .is_some()
        {
            mirror_one(app, i, mon, e, w, h, manual, payload);
        } else {
            missing = true;
        }
    }
    if missing {
        let handle = app.clone();
        std::thread::spawn(move || ensure_mirrors(&handle));
    }
}

pub(super) fn mirror_ready(app: &AppHandle, e: &Engine, label: &str) {
    let Some(i) = label
        .strip_prefix("wellness-mirror-")
        .and_then(|s| s.parse::<usize>().ok())
    else {
        return;
    };
    if i == 0
        || e.s.wellness.display != "all"
        || !app
            .get_webview_window("nudge")
            .is_some_and(|w| w.is_visible().unwrap_or(false))
    {
        return;
    }
    let Some((frame, w, h, manual)) = &e.wellness.mirror_frame else {
        return;
    };
    if frame["expires_at_ms"]
        .as_u64()
        .is_some_and(|deadline| deadline <= now_epoch_ms())
    {
        return;
    }
    if let Some(mon) = target_displays(app, "all").get(i) {
        mirror_one(app, i, mon, e, *w, *h, *manual, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_reminders_combine_or_wait_their_turn() {
        let mut e = Engine::default();
        e.s.posture = true;
        e.s.wellness.custom.push(Reminder {
            id: "water".into(),
            title: "Water".into(),
            interval_secs: 60,
            manual: true,
            ..Reminder::default()
        });
        e.blink_t = e.s.blink_secs;
        e.post_t = e.s.posture_secs;
        e.wellness.elapsed.insert("water".into(), 60);
        e.s.wellness.combine = false;
        assert_eq!(take_due(&mut e)[0].id, "blink");
        e.s.wellness.combine = true;
        let next = take_due(&mut e);
        assert_eq!(next.len(), 2);
        assert_eq!(next[1].id, "custom:water");
        e.wellness.pending.push("custom:water".into());
        tick(&mut e);
        assert!(!e.wellness.elapsed.contains_key("water"));
        assert!(take_due(&mut e).is_empty());
    }

    #[test]
    fn water_reminder_repeats_after_an_hour_of_use_across_breaks() {
        let mut e = Engine::default();
        e.s.blink = false;
        e.s.posture = false;
        e.s.reset_timers_after_break = true;
        for _ in 0..2 {
            for _ in 0..1200 { tick(&mut e); }
            assert!(take_due(&mut e).is_empty());
            reset_after_break(&mut e);
        }
        for _ in 0..1199 { tick(&mut e); }
        assert!(take_due(&mut e).is_empty());
        tick(&mut e);
        let due = take_due(&mut e);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].title, "Beber água");
        assert_eq!(due[0].icon, "drop");
        assert!(!due[0].manual);
        assert!(take_due(&mut e).is_empty());
        for _ in 0..3600 { tick(&mut e); }
        assert_eq!(take_due(&mut e)[0].id, due[0].id);
    }

    #[test]
    fn break_reset_is_optional_for_each_wellness_timer() {
        let mut e = Engine::default();
        e.blink_t = 45;
        e.post_t = 70;
        e.wellness.elapsed.insert("stretch".into(), 90);
        reset_after_break(&mut e);
        assert_eq!((e.blink_t, e.post_t), (45, 70));
        assert_eq!(e.wellness.elapsed["stretch"], 90);
        e.s.reset_timers_after_break = true;
        reset_after_break(&mut e);
        assert_eq!((e.blink_t, e.post_t), (0, 0));
        assert!(e.wellness.elapsed.is_empty());
    }
}
pub(super) mod capture;
