use super::*;

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "advance", WebviewUrl::App("advance.html".into()))
        .title("Upcoming break").inner_size(360.0, 112.0).decorations(false)
        .transparent(true).always_on_top(true).skip_taskbar(true).resizable(false)
        .visible(false).focused(false).focusable(false).shadow(false).build()?;
    WebviewWindowBuilder::new(app, "snooze_feedback", WebviewUrl::App("snooze-feedback.html".into()))
        .title("Snooze status").inner_size(236.0, 55.0).decorations(false).transparent(true)
        .always_on_top(true).skip_taskbar(true).resizable(false).visible(false).focused(false)
        .focusable(false).shadow(false).build()?;
    Ok(())
}

pub fn snoozed(app: &AppHandle, e: &Engine, applied: bool) {
    let mut available = None;
    for (limit, used) in [(e.s.daily_snooze_limit, e.day.snoozed), (e.s.break_snooze_limit, e.cycle_snoozes)] {
        if limit > 0 {
            let n = limit.saturating_sub(used);
            available = Some(available.map_or(n, |v: u32| v.min(n)));
        }
    }
    let label = match (applied, available) {
        (false, _) => "No snoozes left!".to_string(),
        (true, Some(0)) => "Last snooze used".to_string(),
        (true, Some(n)) => format!("Snoozed. {n} more available"),
        (true, None) => "Snoozed. No snooze limit".to_string(),
    };
    feedback(app, &e.s.app_theme, &label, "Zᶻ");
}

pub fn feedback(app: &AppHandle, theme: &str, label: &str, icon: &str) {
    let Some(w) = app.get_webview_window("snooze_feedback") else { return };
    if let Some((x, y)) = cursor_pos() {
        if let (Some((left, top, right, bottom)), Ok(size)) = (monitor_rect_from_point(x, y), w.outer_size()) {
            let margin = (8.0 * w.scale_factor().unwrap_or(1.0)) as i32;
            let x = (x + margin).min(right - size.width as i32).max(left);
            let y = (y + margin).min(bottom - size.height as i32).max(top);
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
    }
    let _ = w.emit("snooze-feedback", json!({"label":label,"theme":crate::appearance::resolved(theme),"icon":icon}));
    let _ = w.show();
}

fn show(app: &AppHandle, e: &Engine, preview: bool) {
    let Some(window) = app.get_webview_window("advance") else { return };
    let monitor = cursor_pos().and_then(|(x,y)| monitor_rect_from_point(x,y));
    if let (Some((left, top, right, _)), Ok(size)) = (monitor, window.outer_size()) {
        let margin = (18.0 * window.scale_factor().unwrap_or(1.0)) as i32;
        let x = match e.s.automation.timing.advance_position.as_str() {
            "top_left" => left + margin,
            "top_right" => right - size.width as i32 - margin,
            _ => left + (right - left - size.width as i32) / 2,
        };
        let _ = window.set_position(PhysicalPosition::new(x, top + margin));
    }
    let _ = window.emit("advance", json!({
        "preview": preview, "seconds": if preview { e.s.advance_secs } else { e.next_in() },
        "visible": e.s.automation.timing.advance_visible, "advance_skip": e.s.automation.timing.advance_skip,
        "can_skip": (preview && e.s.mode != "focused") || e.can_advance_skip(),
        "can_snooze": preview || e.can_snooze(), "theme": crate::appearance::resolved(&e.s.app_theme)
    }));
    let _ = window.show();
}

pub fn tick(app: &AppHandle, e: &mut Engine, active: bool) {
    let remaining = e.next_in();
    let due = active && e.s.advance_alert && e.brk.is_none() && !e.pending
        && remaining > 0 && remaining <= e.s.advance_secs;
    if due && !e.warned {
        e.warned = true;
        show(app, e, false);
    } else if !due && e.warned {
        e.warned = false;
        hide(app, "advance");
    }
}

#[tauri::command]
pub fn preview_advance_alert(app: AppHandle, eng: State<Eng>) {
    show(&app, &eng.0.lock().unwrap(), true);
}
