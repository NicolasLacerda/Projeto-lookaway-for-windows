use super::*;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Sender};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};

const ACTIONS: &[&str] = &["break", "short", "long", "snooze1", "snooze", "snooze15", "skip", "pause", "quick", "settings"];

fn parse(combo: &str) -> Result<(u32, u32), String> {
    let mut parts: Vec<_> = combo.split('+').collect();
    let key = parts.pop().unwrap_or("");
    let vk = match key.as_bytes() {
        [c] if c.is_ascii_uppercase() || c.is_ascii_digit() => u32::from(*c),
        _ => key
            .strip_prefix('F')
            .and_then(|k| k.parse::<u32>().ok())
            .filter(|k| (1..=24).contains(k) && *k != 12)
            .map(|k| 111 + k)
            .ok_or("Choose a letter, number, or function key other than F12.")?,
    };
    let mut modifiers = 0;
    for part in parts {
        let bit = match part {
            "Ctrl" => MOD_CONTROL,
            "Alt" => MOD_ALT,
            "Shift" => MOD_SHIFT,
            "Win" => MOD_WIN,
            _ => return Err("Unknown modifier.".into()),
        };
        if modifiers & bit != 0 {
            return Err("Duplicate modifier.".into());
        }
        modifiers |= bit;
    }
    if modifiers == 0 {
        return Err("Add a modifier such as Ctrl or Alt.".into());
    }
    Ok((modifiers | MOD_NOREPEAT, vk))
}

enum Request {
    Set(String, String, Sender<Result<(), String>>),
    Reset,
}

pub struct Shortcuts {
    requests: Sender<Request>,
    issues: Arc<Mutex<BTreeMap<String, String>>>,
}

fn change(
    bindings: &mut BTreeMap<String, (i32, String)>,
    action: &str,
    combo: &str,
) -> Result<(), String> {
    if !ACTIONS.contains(&action) {
        return Err("Unknown shortcut action.".into());
    }
    if bindings.get(action).is_some_and(|(_, old)| old == combo) {
        return Ok(());
    }
    let new = if combo.is_empty() {
        None
    } else {
        let (mods, key) = parse(combo)?;
        let id = (1..0xbfff)
            .find(|i| !bindings.values().any(|(existing, _)| i == existing))
            .unwrap();
        if unsafe { RegisterHotKey(std::ptr::null_mut(), id, mods, key) } == 0 {
            return Err("That shortcut is already in use. Choose a different combination.".into());
        }
        Some((id, combo.to_owned()))
    };
    if let Some((id, _)) = bindings.remove(action) {
        unsafe {
            UnregisterHotKey(std::ptr::null_mut(), id);
        }
    }
    if let Some(binding) = new {
        bindings.insert(action.to_owned(), binding);
    }
    Ok(())
}

fn activate(app: &AppHandle, action: String) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = handle.state::<Eng>();
        match action.as_str() {
            "break" => break_now(handle.clone(), state),
            "short" | "long" => {
                let mut e = state.0.lock().unwrap();
                if e.brk.is_none() { e.paused_until = 0; start_break_kind(&handle, &mut e, Some(action == "long")); }
            }
            "snooze1" => delay_break(handle.clone(), state, 60),
            "snooze15" => delay_break(handle.clone(), state, 900),
            "snooze" => delay_break(handle.clone(), state, 300),
            "skip" => skip_break(handle.clone(), state),
            "pause" => toggle_pause(handle.clone(), state),
            "settings" => open_settings(handle.clone()),
            "quick" => {
                if let Some(panel) = handle.get_webview_window("panel") {
                    if panel.is_visible().unwrap_or(false) {
                        let _ = panel.hide();
                    } else {
                        let _ = panel.center();
                        let _ = panel.show();
                        let _ = panel.set_focus();
                    }
                }
            }
            _ => {}
        }
    });
}

pub fn start(app: &AppHandle, initial: BTreeMap<String, String>) {
    let (sender, receiver) = mpsc::channel();
    let issues = Arc::new(Mutex::new(BTreeMap::new()));
    app.manage(Shortcuts {
        requests: sender,
        issues: issues.clone(),
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut bindings = BTreeMap::new();
        for (action, combo) in initial {
            if let Err(why) = change(&mut bindings, &action, &combo) {
                issues.lock().unwrap().insert(action, why);
            }
        }
        loop {
            match receiver.recv_timeout(std::time::Duration::from_millis(80)) {
                Ok(Request::Set(action, combo, reply)) => {
                    let result = change(&mut bindings, &action, &combo);
                    if result.is_ok() {
                        issues.lock().unwrap().remove(&action);
                    }
                    let _ = reply.send(result);
                }
                Ok(Request::Reset) => {
                    for (_, (id, _)) in std::mem::take(&mut bindings) {
                        unsafe {
                            UnregisterHotKey(std::ptr::null_mut(), id);
                        }
                    }
                    issues.lock().unwrap().clear();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            while unsafe {
                PeekMessageW(
                    &mut msg,
                    std::ptr::null_mut(),
                    WM_HOTKEY,
                    WM_HOTKEY,
                    PM_REMOVE,
                )
            } != 0
            {
                if let Some((action, _)) = bindings
                    .iter()
                    .find(|(_, (id, _))| *id == msg.wParam as i32)
                {
                    activate(&handle, action.clone());
                }
            }
        }
    });
}

pub fn reset(app: &AppHandle) {
    if let Some(service) = app.try_state::<Shortcuts>() {
        let _ = service.requests.send(Request::Reset);
    }
}

#[tauri::command]
pub fn shortcut_issues(service: State<Shortcuts>) -> BTreeMap<String, String> {
    service.issues.lock().unwrap().clone()
}

#[tauri::command]
pub async fn assign_shortcut(app: AppHandle, action: String, combo: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Eng>();
        let mut engine = state.0.lock().unwrap();
        let (send, receive) = mpsc::channel();
        app.state::<Shortcuts>()
            .requests
            .send(Request::Set(action.clone(), combo.clone(), send))
            .map_err(|_| "The shortcut service is unavailable.")?;
        receive
            .recv()
            .map_err(|_| "The shortcut service stopped.")??;
        if combo.is_empty() {
            engine.s.automation.shortcuts.remove(&action);
        } else {
            engine.s.automation.shortcuts.insert(action, combo);
        }
        save(&app, &engine);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_require_a_modifier_and_supported_key() {
        assert_eq!(
            parse("Ctrl+Alt+B").unwrap(),
            (MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 66)
        );
        for invalid in ["B", "Ctrl+F12", "Ctrl+Ctrl+K", "Ctrl+Pause"] {
            assert!(parse(invalid).is_err());
        }
    }
}
