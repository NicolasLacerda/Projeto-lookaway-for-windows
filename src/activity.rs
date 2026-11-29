use super::{now_epoch_ms, save, wellness, Eng, Engine};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State as AppState, WebviewUrl, WebviewWindowBuilder};

const WIDTH: f64 = 264.0;
const HEIGHT: f64 = 65.0;
const PREVIEW_MS: u64 = 8_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub enabled: bool,
    visibility: String,
    corner: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { enabled: false, visibility: "always".into(), corner: "top_right".into() }
    }
}

impl Preferences {
    pub(super) fn normalize(&mut self) {
        if !matches!(self.visibility.as_str(), "always" | "breaks") { self.visibility = "always".into(); }
        if !valid_corner(&self.corner) { self.corner = "top_right".into(); }
    }
    fn visible(&self, in_break: bool) -> bool {
        self.enabled && (in_break || self.visibility == "always")
    }
}

fn valid_corner(s: &str) -> bool {
    matches!(s, "top_left" | "top_center" | "top_right" | "bottom_left" | "bottom_center" | "bottom_right")
}

#[derive(Default)]
pub(super) struct State {
    pub preview_until: u64,
    preview_corner: String,
    placement: Option<(String, i32, i32, u32, u32, u64)>,
    was_resting: bool,
}

pub(super) fn install(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "activity", WebviewUrl::App("activity.html".into()))
        .title("GazeOff · Desktop activity").transparent(true).decorations(false)
        .always_on_top(true).skip_taskbar(true).focusable(false).focused(false)
        .resizable(false).shadow(false).visible(false).inner_size(WIDTH, HEIGHT).build()?;
    Ok(())
}

pub(super) fn sync(app: &AppHandle, e: &mut Engine, ms: u64) {
    let preview = ms < e.activity.preview_until;
    let resting = e.brk.is_some();
    if !preview && !e.s.activity.visible(resting) {
        if e.activity.placement.take().is_some() {
            if let Some(w) = app.get_webview_window("activity") { let _ = w.hide(); }
        }
        return;
    }
    let (Some(w), Ok(Some(mon))) = (app.get_webview_window("activity"), app.primary_monitor()) else { return; };
    let corner = if preview { &e.activity.preview_corner } else { &e.s.activity.corner };
    let area = mon.work_area();
    let target = (corner.clone(), area.position.x, area.position.y, area.size.width, area.size.height, mon.scale_factor().to_bits());
    let first = e.activity.placement.is_none();
    if e.activity.placement.as_ref() != Some(&target) {
        wellness::place(&w, &mon, WIDTH, HEIGHT, corner);
        e.activity.placement = Some(target);
    }
    if first { let _ = w.show(); }
    if first || e.activity.was_resting != resting {
        let _ = w.set_always_on_top(true);
        e.activity.was_resting = resting;
    }
    let now = ms / 1000;
    let (kind, label, seconds, progress, action) = if preview {
        let remain = e.activity.preview_until.saturating_sub(ms).div_ceil(1000);
        ("preview", "Break preview", Some(remain), 1.0 - remain as f64 / 8.0, "")
    } else if let Some(b) = &e.brk {
        let custom = e.schedule.active.as_ref();
        let title = custom.map(|s| s.title.as_str()).unwrap_or(if b.long { "Long break" } else { "Short break" });
        let action = if b.t >= b.dur { "early" } else if custom.is_some() { "end" }
            else if e.skippable() && e.s.break_appearance.can_end(b.t, b.dur) { "early" }
            else if e.skippable() { "skip" } else { "" };
        ("break", title, Some(u64::from(b.dur.saturating_sub(b.t))), f64::from(b.t) / f64::from(b.dur.max(1)), action)
    } else if e.paused_until > now || e.smart_paused || e.schedule_paused {
        let manual = e.paused_until > now;
        let until = (manual && e.paused_until != u64::MAX).then(|| e.paused_until.saturating_sub(now));
        let label = if manual || e.pause_reason.is_empty() { "Timer paused" } else { e.pause_reason.as_str() };
        ("paused", label, until, 0.0, if manual { "resume" } else { "settings" })
    } else {
        let next = e.next_in();
        ("work", "Next break", Some(u64::from(next)), 1.0 - f64::from(next.min(e.interval())) / f64::from(e.interval().max(1)), "start")
    };
    let _ = app.emit_to("activity", "desktop-activity", json!({
        "kind": kind, "label": label, "seconds": seconds, "progress": progress.clamp(0.0, 1.0),
        "action": action, "theme": crate::appearance::resolved(&e.s.app_theme),
    }));
}

#[tauri::command]
pub(super) fn preview_desktop_activity(app: AppHandle, eng: AppState<Eng>, corner: String) {
    let mut e = eng.0.lock().unwrap();
    let now = now_epoch_ms();
    e.activity.preview_until = now + PREVIEW_MS;
    e.activity.preview_corner = if valid_corner(&corner) { corner } else { e.s.activity.corner.clone() };
    sync(&app, &mut e, now);
}

#[tauri::command]
pub(super) fn dismiss_desktop_activity(app: AppHandle, eng: AppState<Eng>) {
    let mut e = eng.0.lock().unwrap();
    let now = now_epoch_ms();
    if now >= e.activity.preview_until {
        e.s.activity.enabled = false;
        save(&app, &e);
        let _ = app.emit_to("settings", "desktop-activity-disabled", ());
    }
    e.activity.preview_until = 0;
    sync(&app, &mut e, now);
}

#[cfg(test)]
mod tests {
    use super::Preferences;
    #[test]
    fn desktop_activity_is_opt_in_and_break_only_mode_hides_work() {
        let mut prefs = Preferences::default();
        assert!(!prefs.visible(true));
        prefs.enabled = true;
        assert!(prefs.visible(false));
        prefs.visibility = "breaks".into();
        assert!(!prefs.visible(false));
        assert!(prefs.visible(true));
    }
}
