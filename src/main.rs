// gazeOff - a quiet recovery companion for the Windows tray.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]

mod activity;
mod break_screen;
mod break_audio;
mod appearance;
mod focus_stats;

mod wellness;
mod browser_usage;
use image::imageops::FilterType;
mod advance;
mod automation;
mod timing;
mod natural;
mod microphones;
mod shortcuts;
mod media_sessions;
mod outlook_calendar;
mod control;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

// ---------- settings ----------

const SETTINGS_VERSION: u64 = 4;
const WELCOME_VERSION: u64 = 2;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    activity: activity::Preferences,
    automation: automation::Automation,
    interval_secs: u32, // work seconds between short breaks
    short_secs: u32,    // short break duration
    long_every: u32,    // every Nth break is long
    long_secs: u32,     // long break duration (seconds)
    mode: String,       // lenient | smart | focused
    playful: bool,      // voice
    blink: bool,
    blink_secs: u32,
    posture: bool,
    posture_secs: u32,
    prebreak: bool,          // heads-up before breaks
    advance_alert: bool,
    advance_secs: u32,
    app_statistics: bool,
    combined_usage: bool,
    focus_behavior: String,
    daily_snooze_limit: u32,
    break_snooze_limit: u32,
    lead_secs: u32,          // how far in advance
    sound: bool,             // soft chime when a break completes
    autostart: bool,         // launch with Windows
    smart_meeting: bool,     // hold breaks while mic/camera in use (calls)
    smart_video: bool,       // hold breaks during fullscreen video playback
    smart_gaming: bool,      // hold breaks during fullscreen games
    display_off_break: bool, // use a plain black break background
    idle_pause: u32,         // stop counting after N seconds away
    idle_reset: u32,         // treat N seconds away as a real break
    hours_start: u32,
    hours_end: u32,
    days: u8,        // bitmask, bit 0 = Sunday
    bg_mode: String,
    break_appearance: break_screen::Appearance,
    break_messages: break_screen::MessageSets,

    // NEW FIELDS
    start_timer_on_launch: bool,
    pause_typing_dragging: bool,
    dim_reminders: bool,
    reminders_during_pauses: bool,
    reset_timers_after_break: bool,
    show_reminder_text: bool,
    wellness: wellness::Preferences,
    website_browsers: Vec<String>,
    bg_blur: bool,
    bg_blur_amount: u32,
    app_theme: String,
    hide_messages: bool,
    alert_position: String,
    sound_pair: String,
    break_audio: break_audio::Preferences,
    sound_break_start: bool,
    sound_posture: bool,
    sound_blink: bool,
    sound_smart_pause: bool,
    sound_active_after_idle: bool,
    sound_overtime_nudge: bool,
    volume_break: u32,
    volume_reminders: u32,
    volume_nudges: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            automation: automation::Automation::default(),
            activity: activity::Preferences::default(),
            interval_secs: 20 * 60,
            short_secs: 30,
            long_every: 5,
            long_secs: 3 * 60,
            mode: "smart".into(),
            playful: false,
            blink: true,
            blink_secs: 10 * 60,
            posture: false,
            posture_secs: 15 * 60,
            prebreak: true,
            advance_alert: true,
            advance_secs: 60,
            app_statistics: false,
            combined_usage: false,
            focus_behavior: "ignore".into(),
            daily_snooze_limit: 0,
            break_snooze_limit: 0,
            lead_secs: 5,
            sound: true,
            autostart: false,
            smart_meeting: true,
            smart_video: true,
            smart_gaming: true,
            display_off_break: false,
            idle_pause: 120,
            idle_reset: 300,
            hours_start: 0,
            hours_end: 24,
            days: 0b0111_1111,
            bg_mode: "wallpaper".into(),
            break_appearance: break_screen::Appearance::default(),
            break_messages: break_screen::MessageSets::default(),

            start_timer_on_launch: true,
            pause_typing_dragging: false,
            dim_reminders: false,
            reminders_during_pauses: true,
            reset_timers_after_break: false,
            show_reminder_text: false,
            wellness: wellness::Preferences::default(),
            website_browsers: Vec::new(),
            bg_blur: true,
            bg_blur_amount: 24,
            app_theme: "system".into(),
            hide_messages: false,
            alert_position: "bottom_center".into(),
            sound_pair: "harp".into(),
            break_audio: Default::default(),
            sound_break_start: false,
            sound_posture: false,
            sound_blink: false,
            sound_smart_pause: false,
            sound_active_after_idle: false,
            sound_overtime_nudge: false,
            volume_break: 50,
            volume_reminders: 50,
            volume_nudges: 50,
        }
    }
}

impl Settings {
    fn normalized(mut self) -> Self {
        self.activity.normalize();
        self.automation.normalize();
        // Generous safety rails only - the user is free to dial these in by slider
        // or by typing an exact value. We just keep them sane and non-zero.
        self.interval_secs = self.interval_secs.clamp(60, 14400);
        self.short_secs = self.short_secs.clamp(5, 600);
        self.long_every = self.long_every.clamp(2, 20);
        self.long_secs = self.long_secs.clamp(60, 7200);
        self.blink_secs = self.blink_secs.clamp(60, 10800);
        self.posture_secs = self.posture_secs.clamp(60, 14400);
        self.wellness.normalize();
        self.website_browsers.retain(|browser| browser_usage::supported(browser));
        self.website_browsers.sort();
        self.website_browsers.dedup();
        self.lead_secs = self.lead_secs.clamp(3, 600);
        if !matches!(self.focus_behavior.as_str(), "ignore" | "pause" | "only") { self.focus_behavior = "ignore".into(); }
        self.advance_secs = self.advance_secs.clamp(10, 300);
        self.daily_snooze_limit = self.daily_snooze_limit.min(100);
        self.break_snooze_limit = self.break_snooze_limit.min(100);
        self.idle_pause = self.idle_pause.clamp(15, 600);
        self.idle_reset = self.idle_reset.clamp(60, 3600);
        self.hours_start = self.hours_start.min(23);
        self.hours_end = self.hours_end.clamp(1, 24);
        self.days &= 0b0111_1111;
        if self.days == 0 {
            self.days = Settings::default().days;
        }
        if !matches!(self.mode.as_str(), "lenient" | "smart" | "focused") {
            self.mode = "smart".into();
        }
        self.break_appearance.normalize();
        self.break_audio.normalize();
        if !matches!(self.app_theme.as_str(),"dark"|"light"|"system") { self.app_theme = "system".into(); }
        self.break_messages.normalize();
        if !break_screen::valid_background(&self.bg_mode) {
            self.bg_mode = "gradient".into();
        }
        if !matches!(
            self.alert_position.as_str(),
            "cursor"
                | "top_left"
                | "top_center"
                | "top_right"
                | "left_center"
                | "center"
                | "right_center"
                | "bottom_left"
                | "bottom_center"
                | "bottom_right"
        ) {
            self.alert_position = "top_right".into();
        }
        if !matches!(
            self.sound_pair.as_str(),
            "original" | "bell" | "bubbles" | "flute" | "harp" | "piano" | "twinkle" | "whoosh"
        ) {
            self.sound_pair = "harp".into();
        }
        self.volume_break = self.volume_break.min(100);
        self.volume_reminders = self.volume_reminders.min(100);
        self.volume_nudges = self.volume_nudges.min(100);
        self.bg_blur_amount = self.bg_blur_amount.clamp(0, 48);
        self
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Day {
    focus_session_secs: Option<Vec<u32>>,
    app_seconds: std::collections::BTreeMap<String, u32>,
    website_seconds: std::collections::BTreeMap<String, std::collections::BTreeMap<String, u32>>,
    planned_taken: u32,
    natural_taken: u32,
    advance_skipped: u32,
    natural_secs: u32,
    date: String,
    taken: u32,
    skipped: u32,
    snoozed: u32,
    snoozed_secs: u32,
    longest: u32,               // longest unbroken session, seconds
    screen_secs: u32,           // total active (non-idle, non-paused) seconds today
    break_secs: u32,            // total break time actually taken today
    sessions: Vec<(u32, bool)>, // (minutes, ended-with-break) per session today
}

// ---------- engine ----------

#[derive(Clone)]
struct Brk {
    long: bool,
    dur: u32,
    t: u32,
}

const WELLNESS_REMINDER_SECS: u64 = 4;

#[derive(Clone, Copy)]
struct TimedNudge {
    expires_at_ms: u64,
    dismiss_on_motion: bool,
}

impl TimedNudge {
    fn for_kind(kind: &str, now_ms: u64) -> Option<Self> {
        let (seconds, dismiss_on_motion) = match kind {
            "blink" | "posture" => (WELLNESS_REMINDER_SECS, false),
            "test_break" | "test_prebreak" => (5, true),
            "debt" => (4, true),
            _ => return None, // The pre-break countdown is managed by the break scheduler.
        };
        Some(Self {
            expires_at_ms: now_ms + seconds * 1000,
            dismiss_on_motion,
        })
    }
}

#[derive(Default)]
struct Engine {
    activity: activity::State,
    schedule: automation::ScheduleState,
    cooldown_until: u64,
    paused_overtime: u32,
    natural: natural::State,
    s: Settings,
    day: Day,
    history: Vec<Day>, // archived past days for the stats page (rolling, capped)
    streak: u32,       // consecutive good days
    welcome_version: u64,
    work: u32,          // scheduler seconds; skips and delays can rewind this clock
    unbroken_work: u32, // active seconds since the last completed or confirmed break
    blink_t: u32,
    post_t: u32,
    wellness: wellness::State,
    pending: bool,
    warned: bool,
    snooze_credit: u32, // active seconds beyond a full interval when snoozing early
    cycle_snoozes: u32,
    brk: Option<Brk>,
    break_message: Option<String>,
    returning: u32, // post-break return-moment countdown
    paused_until: u64,
    timed_nudge: Option<TimedNudge>,
    debt: u32,           // consecutive skipped breaks
    shorts: u32,         // short breaks since last long one
    heads_up: bool,      // pre-break countdown cue is showing
    heads_up_until: u64, // countdown deadline; the break cannot open before this
    pending_since: u64,  // when work first crossed the interval (typing-aware grace)
    debt_nudged_at: u32,
    smart_paused: bool,
    schedule_paused: bool,
    pause_reason: String,
    last_delay_secs: u32,
    afk_ready: bool,
    afk_prompt_showing: bool,
    afk_idle_secs: u32,
}

impl Engine {
    fn state(&self) -> &'static str {
        let iv = self.interval().max(60);
        if self.debt >= 3 || self.work >= iv {
            "due"
        } else if self.debt >= 1 || self.work >= (iv * 3 / 4) {
            "accumulating"
        } else {
            "clear"
        }
    }

    fn interval(&self) -> u32 {
        self.s.interval_secs
    }

    fn next_in(&self) -> u32 {
        self.interval().saturating_sub(self.work).saturating_add(self.snooze_credit)
    }

    fn can_snooze(&self) -> bool {
        self.skippable() && self.schedule.active.is_none()
            && (self.s.daily_snooze_limit == 0 || self.day.snoozed < self.s.daily_snooze_limit)
            && (self.s.break_snooze_limit == 0 || self.cycle_snoozes < self.s.break_snooze_limit)
    }

    fn set_next_in(&mut self, remaining: u32) {
        self.work = self.interval().saturating_sub(remaining);
        self.snooze_credit = remaining.saturating_sub(self.interval());
    }

    fn skip_delay(&self) -> u32 {
        if self.schedule.active.is_none() && self.s.mode == "smart" { 3 } else { 0 }
    }

    fn skippable(&self) -> bool {
        self.schedule.active.is_some() || (self.s.mode != "focused"
            && self.brk.as_ref().is_none_or(|b| b.t >= self.skip_delay() && b.t < b.dur))
    }

    fn can_advance_skip(&self) -> bool {
        let rules = &self.s.automation.timing;
        self.brk.is_none() && rules.advance_skip && self.s.mode != "focused"
            && (rules.advance_skip_limit == 0 || self.day.advance_skipped < rules.advance_skip_limit)
    }

    fn retry_after_skip(&self) -> u32 {
        if self.s.mode == "focused" { 0 } else { self.interval() }
    }
    fn next_is_long(&self) -> bool {
        self.s.automation.timing.long_enabled && self.shorts + 1 >= self.s.long_every.max(2)
    }

    fn snap(&self, now: u64) -> Value {
        let (next, plan) = automation::next_display(self, now);
        json!({
            "state": self.state(),
            "paused": now < self.paused_until || self.smart_paused || self.schedule_paused,
            "pause_reason": self.pause_reason,
            "next_in": next,
            "next_planned_name": plan,
            "manually_paused": now < self.paused_until,
            "can_snooze": self.can_snooze(),
            "can_skip_next": if self.brk.is_some() { self.skippable() } else { self.can_advance_skip() },
            "can_advance_skip": self.can_advance_skip(),
            "advance_skip_enabled": self.s.automation.timing.advance_skip,
            "natural_return": self.natural.snapshot(now),
            "interval": self.interval(),
            "focus_seconds": self.unbroken_work,
            "next_long": self.next_is_long(),
            "next_break_seconds": if self.next_is_long() { self.s.long_secs } else { self.s.short_secs },
            "debt": self.debt,
            "playful": self.s.playful,
            "mode": self.s.mode,
            "sound": self.s.sound,
            "display_off_break": self.s.display_off_break,
            "bg_mode": self.s.bg_mode,
            "break_appearance": self.s.break_appearance,
            "bg_blur": self.s.bg_blur,
            "bg_blur_amount": self.s.bg_blur_amount,
            "app_theme": appearance::resolved(&self.s.app_theme),
            "hide_messages": self.s.hide_messages,
            "alert_position": self.s.alert_position.clone(),
            "returning": self.returning,
            "streak": self.streak,
            "day": {
                "taken": self.day.taken, "skipped": self.day.skipped, "snoozed": self.day.snoozed,
                "longest": self.day.longest.max(self.unbroken_work),
                "sessions": self.day.sessions,
            },
            "brk": self.brk.as_ref().map(|b| json!({
                "long": b.long, "dur": b.dur, "t": b.t,
                "skippable": self.skippable(),
                "custom": self.schedule.active.is_some(),
                "name": self.schedule.active.as_ref().map(|b| &b.title),
                "icon": self.schedule.active.as_ref().map(|b| &b.icon),
                "can_delay": self.can_snooze(),
                "force_locked": self.s.mode == "focused" && self.schedule.active.is_none(),
                "awaiting_end": b.t >= b.dur,
                "message": self.break_message,
                "can_end_early": self.schedule.active.is_none() && self.skippable()
                    && self.s.break_appearance.can_end(b.t, b.dur),
                "skip_at": self.skip_delay(),
                "delay_options": [60, 300, 900],
            })),
        })
    }
}

struct Eng(Arc<Mutex<Engine>>);

// ---------- win32 helpers ----------

fn idle_secs() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: 8,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        (GetTickCount().wrapping_sub(lii.dwTime) / 1000) as u64
    }
}

fn local_clock() -> (String, u32, u8) {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let mut st = std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>();
        GetLocalTime(&mut st);
        (
            format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay),
            u32::from(st.wHour) * 3600 + u32::from(st.wMinute) * 60 + u32::from(st.wSecond),
            st.wDayOfWeek as u8,
        )
    }
}

// True when the foreground window covers its whole monitor (game, video, slides).
fn fullscreen_foreground() -> bool {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect,
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), 64) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if class == "Progman" || class == "WorkerW" || class == "Shell_TrayWnd" {
            return false;
        }
        let mut r = std::mem::zeroed::<windows_sys::Win32::Foundation::RECT>();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = std::mem::zeroed::<MONITORINFO>();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

#[cfg(windows)]
fn foreground_process_name() -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() { return None; }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        process_image_name(pid)
    }
}

#[cfg(windows)]
fn process_image_name(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        if pid == 0 { return None; }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        // A 1 KB path buffer is plenty for any real executable path; this runs
        // off the 1 Hz heartbeat, so we keep the stack footprint small. Longer
        // paths simply read as "unknown" (no smart-pause), which is harmless.
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 || len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.to_ascii_lowercase())
    }
}

#[cfg(not(windows))]
fn foreground_process_name() -> Option<String> {
    None
}

// Classify the foreground app for smart-pause in one pass: a single
// fullscreen check and a single process-name lookup feed both verdicts.
// Returns (video, game).
//
// - Dedicated video players count as "video" whether windowed or fullscreen
//   (if VLC/mpv/PotPlayer is in front, you are watching something).
// - Browsers only count as "video" when fullscreen, since a normal windowed
//   browser is indistinguishable from ordinary browsing without an extension.
//   (Windowed browser video, e.g. a small YouTube window, is not yet detected;
//   that needs audio-render sensing.)
// - Any other app that owns the whole monitor is treated as a game.
fn foreground_av(name: Option<&str>, fullscreen: bool) -> (bool, bool) {

    let dedicated_player = matches!(
        name,
        Some(
            "vlc.exe"
                | "mpv.exe"
                | "potplayermini64.exe"
                | "potplayermini.exe"
                | "wmplayer.exe"
                | "video.ui.exe"
                | "netflix.exe"
                | "primevideo.exe"
        )
    );
    let browser = matches!(
        name,
        Some(
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe"
        )
    );

    let video = dedicated_player || (fullscreen && browser);
    let game = fullscreen && !video;
    (video, game)
}

// Is the microphone or camera live right now? Windows records this in the
// CapabilityAccessManager consent store: each app key carries a
// `LastUsedTimeStop` QWORD that is 0 while the device is actively in use.
// We enumerate those keys rather than poking at audio APIs - cheap and reliable,
// and it catches Zoom, Teams, Meet, Discord, OBS, etc. uniformly.
#[cfg(windows)]
fn device_in_use(folder: &str, excluded: &[String]) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        RRF_RT_REG_QWORD,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // LastUsedTimeStop == 0 means "still in use".
    unsafe fn live(key: HKEY) -> bool {
        let name = wide("LastUsedTimeStop");
        let mut data: u64 = 1;
        let mut size = 8u32;
        let r = RegGetValueW(
            key,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_REG_QWORD,
            std::ptr::null_mut(),
            &mut data as *mut u64 as *mut _,
            &mut size,
        );
        r == ERROR_SUCCESS && data == 0
    }

    unsafe fn enum_children_live(parent: HKEY, excluded: &[String]) -> bool {
        let mut i = 0u32;
        loop {
            let mut name = [0u16; 260];
            let mut len = name.len() as u32;
            let e = RegEnumKeyExW(
                parent,
                i,
                name.as_mut_ptr(),
                &mut len,
                std::ptr::null_mut::<u32>() as _,
                std::ptr::null_mut::<u16>() as _,
                std::ptr::null_mut::<u32>() as _,
                std::ptr::null_mut::<windows_sys::Win32::Foundation::FILETIME>() as _,
            );
            if e == ERROR_NO_MORE_ITEMS {
                break;
            }
            i += 1;
            if e != ERROR_SUCCESS {
                continue;
            }
            if automation::is_excluded(&String::from_utf16_lossy(&name[..len as usize]), excluded) {
                continue;
            }
            let mut child: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(parent, name.as_ptr(), 0, KEY_READ, &mut child) == ERROR_SUCCESS {
                let hit = live(child);
                RegCloseKey(child);
                if hit {
                    return true;
                }
            }
        }
        false
    }

    unsafe {
        let base = wide(&format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{folder}"
        ));
        let mut root: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, base.as_ptr(), 0, KEY_READ, &mut root) != ERROR_SUCCESS
        {
            return false;
        }
        let mut found = false;
        let mut i = 0u32;
        loop {
            let mut name = [0u16; 260];
            let mut len = name.len() as u32;
            let e = RegEnumKeyExW(
                root,
                i,
                name.as_mut_ptr(),
                &mut len,
                std::ptr::null_mut::<u32>() as _,
                std::ptr::null_mut::<u16>() as _,
                std::ptr::null_mut::<u32>() as _,
                std::ptr::null_mut::<windows_sys::Win32::Foundation::FILETIME>() as _,
            );
            if e == ERROR_NO_MORE_ITEMS {
                break;
            }
            i += 1;
            if e != ERROR_SUCCESS {
                continue;
            }
            let sub = String::from_utf16_lossy(&name[..len as usize]);
            if automation::is_excluded(&sub, excluded) { continue; }
            let mut hk: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(root, name.as_ptr(), 0, KEY_READ, &mut hk) != ERROR_SUCCESS {
                continue;
            }
            // Packaged apps store the timestamp directly; desktop apps nest one
            // level deeper under "NonPackaged".
            found = if sub.eq_ignore_ascii_case("NonPackaged") {
                enum_children_live(hk, excluded)
            } else {
                live(hk)
            };
            RegCloseKey(hk);
            if found {
                break;
            }
        }
        RegCloseKey(root);
        found
    }
}

#[cfg(windows)]
fn meeting_active(a: &automation::Automation) -> bool {
    (a.timing.camera && device_in_use("webcam", &a.meeting_exclusions)) ||
        (a.timing.microphone && if a.timing.ignored_mics.is_empty() {
            device_in_use("microphone", &a.meeting_exclusions)
        } else { microphones::any_active(&a.timing.ignored_mics, &a.meeting_exclusions) })
}

#[cfg(not(windows))]
fn meeting_active(_a: &automation::Automation) -> bool {
    false
}

#[cfg(windows)]
fn cursor_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut p = std::mem::zeroed::<POINT>();
        if GetCursorPos(&mut p) == 0 {
            None
        } else {
            Some((p.x, p.y))
        }
    }
}

#[cfg(not(windows))]
fn cursor_pos() -> Option<(i32, i32)> {
    None
}

#[cfg(windows)]
fn square_window(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE,
    };

    // Windows 11 corner preference for frameless utility windows.
    // 1 == DWMWCP_DONOTROUND. Using the integer keeps this compiling across
    // windows-sys versions that do not expose the named constant.
    if let Ok(hwnd) = window.hwnd() {
        let pref: i32 = 1;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd.0 as _,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &pref as *const _ as _,
                std::mem::size_of_val(&pref) as u32,
            );
        }
    }
}

#[cfg(not(windows))]
fn square_window(_window: &tauri::WebviewWindow) {}

#[cfg(windows)]
fn current_wallpaper_data_url() -> Option<String> {
    use base64::Engine as _;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETDESKWALLPAPER,
    };

    let mut buf = [0u16; 32768];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            buf.as_mut_ptr() as _,
            0,
        )
    };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    if len == 0 {
        return None;
    }
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!(
        "data:{};base64,{}",
        mime,
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[cfg(not(windows))]
fn current_wallpaper_data_url() -> Option<String> {
    None
}

fn set_autostart(on: bool) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe().unwrap_or_default();
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let _ = if on {
        std::process::Command::new("reg")
            .args([
                "add",
                key,
                "/v",
                "gazeOff",
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\"", exe.display()),
                "/f",
            ])
            .creation_flags(NO_WINDOW)
            .output()
    } else {
        std::process::Command::new("reg")
            .args(["delete", key, "/v", "gazeOff", "/f"])
            .creation_flags(NO_WINDOW)
            .output()
    };
}

// ---------- display power state (lid closed / monitor off) ----------

// True when the display is powered off - lid shut on a laptop's internal
// screen, or the monitor asleep. We pause everything then: counting a "screen
// session" while the screen is off makes no sense. When docked to an external
// monitor with the lid shut, the display stays on, so the app keeps running -
// which is correct, because the user is still working.
static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);
static DISPLAY_OFF_SINCE: AtomicU64 = AtomicU64::new(0);
static DISPLAY_AWAY_SECS: AtomicU64 = AtomicU64::new(0);

fn mark_display_off() {
    if !DISPLAY_OFF.swap(true, Ordering::Relaxed) {
        DISPLAY_OFF_SINCE.store(now_epoch(), Ordering::Relaxed);
    }
}

fn mark_display_on() {
    let was_off = DISPLAY_OFF.swap(false, Ordering::Relaxed);
    let since = DISPLAY_OFF_SINCE.swap(0, Ordering::Relaxed);
    if was_off && since > 0 {
        DISPLAY_AWAY_SECS.fetch_max(now_epoch().saturating_sub(since), Ordering::Relaxed);
    }
}

#[cfg(windows)]
unsafe extern "system" fn power_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::System::Power::POWERBROADCAST_SETTING;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_POWERBROADCAST};
    const PBT_APMSUSPEND: u32 = 0x0004;
    const PBT_APMRESUMESUSPEND: u32 = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: u32 = 0x0012;
    const PBT_POWERSETTINGCHANGE: u32 = 0x8013;
    if msg == WM_POWERBROADCAST {
        match wparam as u32 {
            PBT_APMSUSPEND => mark_display_off(),
            PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC => mark_display_on(),
            PBT_POWERSETTINGCHANGE if lparam != 0 => {
                // We only register for GUID_CONSOLE_DISPLAY_STATE. Data[0]:
                // 0 = off, 1 = on, 2 = dim.
                let setting = &*(lparam as *const POWERBROADCAST_SETTING);
                if setting.Data[0] == 0 {
                    mark_display_off();
                } else {
                    mark_display_on();
                }
            }
            _ => {}
        }
        return 1;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(windows)]
fn spawn_display_monitor() {
    std::thread::spawn(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::System::Power::RegisterPowerSettingNotification;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassW,
            DEVICE_NOTIFY_WINDOW_HANDLE, HWND_MESSAGE, MSG, WNDCLASSW,
        };

        let class_name: Vec<u16> = "gazeoff_power_monitor"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hinstance = GetModuleHandleW(std::ptr::null());

        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(power_wnd_proc);
        wc.hInstance = hinstance as _;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            hinstance as _,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        // GUID_CONSOLE_DISPLAY_STATE {6FE69556-704A-47A0-8F24-C28D936FDA47}
        // (windows-sys 0.60 does not export the named constant, so build it.)
        let display_state_guid = windows_sys::core::GUID {
            data1: 0x6FE6_9556,
            data2: 0x704A,
            data3: 0x47A0,
            data4: [0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47],
        };
        let _ = RegisterPowerSettingNotification(
            hwnd as _,
            &display_state_guid,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(not(windows))]
fn spawn_display_monitor() {}

// ---------- tray icon, drawn in code ----------

static TRAY_BLOB: OnceLock<(Vec<u8>, u32, u32)> = OnceLock::new();

fn get_tray_blob() -> &'static (Vec<u8>, u32, u32) {
    TRAY_BLOB.get_or_init(|| {
        let bytes = include_bytes!("../icons/tray_blob.png");
        let img = image::load_from_memory(bytes).unwrap();
        let img = img.resize(32, 32, FilterType::Lanczos3);
        let rgba = img.to_rgba8();
        (rgba.into_raw(), img.width(), img.height())
    })
}

fn tray_icon() -> Image<'static> {
    let blob = get_tray_blob();
    Image::new_owned(blob.0.clone(), blob.1, blob.2)
}

// ---------- persistence ----------

fn store_path(app: &AppHandle) -> std::path::PathBuf {
    let dir = app.path().app_config_dir().unwrap();
    let _ = std::fs::create_dir_all(&dir);
    dir.join("gazeoff.json")
}

fn save(app: &AppHandle, e: &Engine) {
    let v = json!({
        "settings_version": SETTINGS_VERSION,
        "schedule_state": e.schedule,
        "settings": e.s,
        "day": e.day,
        "history": e.history,
        "streak": e.streak,
        "welcome_version": e.welcome_version
    });
    // Write to a temp file then rename, so a crash mid-write can't corrupt the
    // only settings/stats file. std::fs::rename replaces atomically on Windows.
    let path = store_path(app);
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn settings_from_store(value: &Value) -> Settings {
    let version = value["settings_version"].as_u64().unwrap_or(0);
    if version < 2 {
        return Settings::default();
    }

    let mut settings = serde_json::from_value::<Settings>(value["settings"].clone())
        .unwrap_or_default()
        .normalized();
    if version == 2 && settings.wellness.duration_secs == 8 {
        settings.wellness.duration_secs = WELLNESS_REMINDER_SECS;
    }
    if version < 4 {
        settings.wellness.add_water_reminder_if_missing();
    }
    settings
}

fn load(app: &AppHandle, e: &mut Engine) {
    if let Ok(txt) = std::fs::read_to_string(store_path(app)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            e.schedule = serde_json::from_value(v["schedule_state"].clone()).unwrap_or_default();
            let migrated = v["settings_version"].as_u64().unwrap_or(0) < SETTINGS_VERSION;
            e.s = settings_from_store(&v);
            if let Ok(d) = serde_json::from_value::<Day>(v["day"].clone()) {
                e.day = d;
            }
            if let Ok(h) = serde_json::from_value::<Vec<Day>>(v["history"].clone()) {
                e.history = h;
            }
            e.streak = v["streak"].as_u64().unwrap_or(0) as u32;
            e.welcome_version = v["welcome_version"].as_u64().unwrap_or(0);
            if migrated {
                save(app, e);
            }
        }
    }
}

// ---------- helpers ----------

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn now_epoch() -> u64 {
    now_epoch_ms() / 1000
}

const HISTORY_DAYS: usize = 365;

// Archive the finished day into the rolling history (only if it had activity),
// cap the window, then start a fresh day.
fn archive_day(e: &mut Engine, new_date: String) {
    if !e.day.date.is_empty() && (e.day.taken + e.day.skipped + e.day.planned_taken > 0 || e.day.screen_secs > 0) {
        e.history.push(e.day.clone());
        let len = e.history.len();
        if len > HISTORY_DAYS {
            e.history.drain(0..len - HISTORY_DAYS);
        }
    }
    e.day = Day {
        date: new_date,
        ..Default::default()
    };
}

fn overtime_nudge_milestone(unbroken_secs: u32, last_milestone: u32) -> Option<u32> {
    let minutes = unbroken_secs / 60;
    if minutes < 30 {
        return None;
    }
    let milestone = 30 + ((minutes - 30) / 15) * 15;
    (milestone > last_milestone).then_some(milestone)
}

fn afk_should_arm(idle: u64, reset_after: u32) -> bool {
    idle >= reset_after.max(120) as u64
}

fn complete_away_break(e: &mut Engine, away_secs: u32) {
    let counted_secs = e.s.idle_reset.max(60).min(away_secs);
    if e.unbroken_work >= 60 {
        let session_mins = e.unbroken_work / 60;
        e.day.sessions.push((session_mins, true));
        if e.day.sessions.len() > 48 {
            e.day.sessions.remove(0);
        }
        e.day.taken += 1;
        e.day.break_secs += counted_secs;
        e.day.natural_taken += 1;
        e.day.natural_secs += counted_secs;
    }
    e.work = 0;
    e.snooze_credit = 0;
    e.cycle_snoozes = 0;
    e.unbroken_work = 0;
    e.debt = 0;
    e.debt_nudged_at = 0;
    e.paused_overtime = 0;
    e.pending = false;
    e.pending_since = 0;
    e.warned = false;
    e.heads_up = false;
    e.heads_up_until = 0;
    wellness::reset_after_break(e);
    e.afk_ready = true;
    e.afk_prompt_showing = false;
    e.afk_idle_secs = away_secs;
}

fn office_time(days: u8, start: u32, end: u32, weekday: u8, hour: u32) -> bool {
    let overnight = start > end;
    let day = if overnight && hour < end { (weekday + 6) % 7 } else { weekday };
    let within = if overnight { hour >= start || hour < end } else { start == end || (start..end).contains(&hour) };
    within && days & (1 << day.min(6)) != 0
}

fn countdown_remaining(now: u64, until: u64) -> u32 {
    until.saturating_sub(now).min(u32::MAX as u64) as u32
}

#[derive(Debug, PartialEq, Eq)]
enum DueAction {
    Wait,
    StartCountdown,
    StartBreak,
}

fn due_action(
    prebreak_enabled: bool,
    heads_up: bool,
    countdown_until: u64,
    now: u64,
    ready_after_activity: bool,
) -> DueAction {
    if heads_up {
        return if countdown_remaining(now, countdown_until) == 0 {
            DueAction::StartBreak
        } else {
            DueAction::Wait
        };
    }
    if !ready_after_activity {
        DueAction::Wait
    } else if prebreak_enabled {
        DueAction::StartCountdown
    } else {
        DueAction::StartBreak
    }
}

fn pending_break_ready(work: u32, interval: u32, defer: bool, recently_typed: bool, dragging: bool) -> bool {
    work >= interval && !(defer && (recently_typed || dragging))
}

fn mouse_button_held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) < 0 || GetAsyncKeyState(i32::from(VK_RBUTTON)) < 0 }
}
static TRACK_CURSOR: AtomicBool = AtomicBool::new(false);

fn hide(app: &AppHandle, label: &str) {
    if label == "overlay" {
        break_screen::hide_surfaces(app);
        return;
    }
    if label == "nudge" {
        TRACK_CURSOR.store(false, Ordering::Relaxed);
        wellness::clear_mirrors(app);
    }
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.hide();
    }
}

fn play_sound(app: &AppHandle, file: &str, volume: u32) {
    let payload = serde_json::json!({
        "file": file,
        "volume": volume,
    });
    let _ = app.emit("play-sound", payload);
}

#[cfg(windows)]
fn monitor_rect_from_point(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return None;
        }
        let mut mi = std::mem::zeroed::<MONITORINFO>();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return None;
        }
        let r = mi.rcMonitor;
        Some((r.left, r.top, r.right, r.bottom))
    }
}

#[cfg(not(windows))]
fn monitor_rect_from_point(_x: i32, _y: i32) -> Option<(i32, i32, i32, i32)> {
    None
}

fn place_window_at(app: &AppHandle, label: &str, x: i32, y: i32, offset_x: i32, offset_y: i32) {
    if let Some(w) = app.get_webview_window(label) {
        let sf = w.scale_factor().unwrap_or(1.0);
        let Ok(size) = w.inner_size() else {
            return;
        };
        let ww = size.width as i32;
        let wh = size.height as i32;
        let margin = (14.0 * sf) as i32;
        let (mut nx, mut ny) = (
            x + (offset_x as f64 * sf) as i32,
            y + (offset_y as f64 * sf) as i32,
        );
        if let Some((left, top, right, bottom)) = monitor_rect_from_point(x, y) {
            let min_x = left + margin;
            let min_y = top + margin;
            let max_x = right - ww - margin;
            let max_y = bottom - wh - margin;
            nx = nx.clamp(min_x, max_x.max(min_x));
            ny = ny.clamp(min_y, max_y.max(min_y));
        } else if let Ok(Some(mon)) = w.current_monitor().or_else(|_| app.primary_monitor()) {
            let mp = mon.position();
            let ms = mon.size();
            let min_x = mp.x + margin;
            let min_y = mp.y + margin;
            let max_x = mp.x + ms.width as i32 - ww - margin;
            let max_y = mp.y + ms.height as i32 - wh - margin;
            nx = nx.clamp(min_x, max_x.max(min_x));
            ny = ny.clamp(min_y, max_y.max(min_y));
        }
        let _ = w.set_position(PhysicalPosition::new(nx, ny));
    }
}

fn place_nudge_at(app: &AppHandle, x: i32, y: i32) {
    // sit right beside the pointer, just below-right
    place_window_at(app, "nudge", x, y, 14, 16);
}

fn corner_position(position: &str) -> &str {
    match position {
        "top_left" | "top_right" | "bottom_left" | "bottom_right" => position,
        _ => "bottom_right",
    }
}

fn place_afk_prompt(app: &AppHandle, position: &str) {
    if let Some(w) = app.get_webview_window("afk_prompt") {
        let sf = w.scale_factor().unwrap_or(1.0);
        let Ok(size) = w.inner_size() else {
            return;
        };
        let ww = size.width as i32;
        let wh = size.height as i32;
        let margin = (24.0 * sf) as i32;
        let bottom_margin = (64.0 * sf) as i32;
        if let Ok(Some(mon)) = w.current_monitor().or_else(|_| app.primary_monitor()) {
            let mp = mon.position();
            let ms = mon.size();
            let (nx, ny) = match corner_position(position) {
                "top_left" => (mp.x + margin, mp.y + margin),
                "top_right" => (mp.x + ms.width as i32 - ww - margin, mp.y + margin),
                "bottom_left" => (mp.x + margin, mp.y + ms.height as i32 - wh - bottom_margin),
                _ => (
                    mp.x + ms.width as i32 - ww - margin,
                    mp.y + ms.height as i32 - wh - bottom_margin,
                ),
            };
            let _ = w.set_position(PhysicalPosition::new(nx, ny));
        }
    }
}

/// Place the nudge as a corner notification, just above the system tray.
fn place_nudge_anchor(app: &AppHandle, position: &str) {
    if let Some(w) = app.get_webview_window("nudge") {
        let sf = w.scale_factor().unwrap_or(1.0);
        let Ok(size) = w.inner_size() else {
            return;
        };
        let ww = size.width as i32;
        let wh = size.height as i32;
        let margin = (24.0 * sf) as i32;
        let bottom_margin = (64.0 * sf) as i32; // clear the taskbar
        if let Ok(Some(mon)) = w.current_monitor().or_else(|_| app.primary_monitor()) {
            let mp = mon.position();
            let ms = mon.size();
            let (nx, ny) = match position {
                "top_left" => (mp.x + margin, mp.y + margin),
                "top_center" => (mp.x + (ms.width as i32 - ww) / 2, mp.y + margin),
                "top_right" => (mp.x + ms.width as i32 - ww - margin, mp.y + margin),
                "left_center" => (mp.x + margin, mp.y + (ms.height as i32 - wh) / 2),
                "center" => (
                    mp.x + (ms.width as i32 - ww) / 2,
                    mp.y + (ms.height as i32 - wh) / 2,
                ),
                "right_center" => (
                    mp.x + ms.width as i32 - ww - margin,
                    mp.y + (ms.height as i32 - wh) / 2,
                ),
                "bottom_left" => (mp.x + margin, mp.y + ms.height as i32 - wh - bottom_margin),
                "bottom_center" => (
                    mp.x + (ms.width as i32 - ww) / 2,
                    mp.y + ms.height as i32 - wh - bottom_margin,
                ),
                _ => (
                    mp.x + ms.width as i32 - ww - margin,
                    mp.y + ms.height as i32 - wh - bottom_margin,
                ),
            };
            let _ = w.set_position(PhysicalPosition::new(nx, ny));
        }
    }
}

// One reminder surface, purely informational (it never takes focus, never
// intercepts clicks). Every cue stays small and appears either near the cursor
// or in the bottom-right corner. `remain` feeds the live pre-break countdown.
fn present_nudge(app: &AppHandle, e: &mut Engine, kind: &str, remain: u32) {
    if let Some(card) = wellness::card(&e.s, kind) {
        wellness::show(app, e, &[card], true);
        return;
    }
    if kind.starts_with("custom:") { return; }
    wellness::park(app, e);
    if kind == "debt" && e.s.sound_overtime_nudge {
        play_sound(app, "notification-break-reminder.wav", e.s.volume_nudges);
    }
    present_nudge_surface(app, e, kind, remain, &[], false);
}

fn present_nudge_surface(app: &AppHandle, e: &mut Engine, kind: &str, remain: u32, items: &[wellness::Card], settled: bool) {
    let (w, h) = if items.is_empty() { (240.0, 56.0) } else { wellness::dimensions(items) };
    let manual = items.iter().any(|c| c.manual);
    let monitors = if items.is_empty() { Vec::new() } else { wellness::target_displays(app, &e.s.wellness.display) };
    wellness::clear_mirrors(app);
    if e.s.dim_reminders && !manual {
        if let Some(win) = app.get_webview_window("dim") {
            if let Some(mon) = monitors.first().cloned().or_else(|| win.current_monitor().ok().flatten()) {
                let _ = win.set_position(*mon.position());
                let _ = win.set_size(*mon.size());
            }
            let _ = win.show();
        }
    } else {
        hide(app, "dim");
    }
    if let Some(win) = app.get_webview_window("nudge") {
        let _ = win.set_size(LogicalSize::new(w, h));
        let click_through = !manual && kind != "test_break";
        let _ = win.set_ignore_cursor_events(click_through);

        let mut track = false;
        if let Some(mon) = monitors.first() {
            wellness::place(&win, mon, w, h, &e.s.alert_position);
            track = e.s.alert_position == "cursor" && e.s.wellness.display == "active" && !manual;
        } else if kind == "prebreak" || kind == "test_prebreak" || kind == "debt" {
            track = true;
            if let Some((cx, cy)) = cursor_pos() {
                place_nudge_at(app, cx, cy);
            }
        } else if e.s.alert_position == "cursor" && !manual {
            track = true;
            if let Some((cx, cy)) = cursor_pos() {
                place_nudge_at(app, cx, cy);
            } else {
                place_nudge_anchor(app, "bottom_right");
            }
        } else {
            place_nudge_anchor(app, e.s.alert_position.as_str());
        }

        TRACK_CURSOR.store(track, Ordering::Relaxed);
        e.timed_nudge = if items.is_empty() { TimedNudge::for_kind(kind, now_epoch_ms()) }
            else { wellness::lifetime(items, e.s.wellness.duration_secs) };
        let backdrop = wellness::backdrop(&win, !items.is_empty() && !settled && !track && e.s.wellness.ripple && e.s.wellness.style == "glass");

        let mut payload = json!({
                "kind": kind,
                "expires_at_ms": e.timed_nudge.map(|nudge| nudge.expires_at_ms),
                "playful": e.s.playful,
                "state": e.state(),
                "style": e.s.alert_position.clone(),
                "app_theme": appearance::resolved(&e.s.app_theme),
                "show_reminder_text": e.s.show_reminder_text,
                "items": items,
                "material": e.s.wellness.style,
                "ripple": e.s.wellness.ripple,
                "settled": settled,
                "remain": remain,
                "work_mins": if kind == "debt" { e.unbroken_work.saturating_add(e.paused_overtime) / 60 } else { e.work / 60 },
            });
        wellness::mirror(app, &monitors, e, w, h, manual, &payload);
        payload["backdrop"] = json!(backdrop);
        let _ = win.show();
        let _ = app.emit_to("nudge", "nudge", &payload);
    }
}

fn start_break(app: &AppHandle, e: &mut Engine) { start_break_kind(app, e, None); }

fn start_break_kind(app: &AppHandle, e: &mut Engine, kind: Option<bool>) { start_break_with_message(app, e, kind, None); }

fn start_break_with_message(app: &AppHandle, e: &mut Engine, kind: Option<bool>, message: Option<String>) {
    control::fire_task(&e.s.automation.task_start);
    hide(app, "advance");
    if e.schedule.active.is_none() { e.snooze_credit = 0; }
    e.natural.decision = None;
    let long = kind.unwrap_or(e.s.automation.timing.long_enabled && e.shorts + 1 >= e.s.long_every.max(2));
    let dur = e.schedule.active.as_ref().map(|b| b.duration)
        .unwrap_or(if long { e.s.long_secs } else { e.s.short_secs });
    e.day.longest = e.day.longest.max(e.unbroken_work);
    e.brk = Some(Brk { long, dur, t: 0 });
    e.break_message = message.or_else(|| e.s.break_messages.choose(long));
    wellness::park(app, e);
    e.pending = false;
    e.pending_since = 0;
    e.warned = false;
    e.heads_up = false;
    e.heads_up_until = 0;
    e.timed_nudge = None;

    if e.s.sound_break_start {
        play_sound(app, &e.s.break_audio.cue(true, &e.s.sound_pair), e.s.volume_break);
    }

    let _ = app.emit("snap", e.snap(now_epoch()));
    hide(app, "nudge");
    break_screen::show_surfaces(app, &e.s.break_appearance.display, None);
    e.s.break_appearance.lock_if_enabled();
}

fn finish_break(app: Option<&AppHandle>, e: &mut Engine, taken: bool) {
    if e.brk.is_some() && app.is_some() { control::fire_task(&e.s.automation.task_end); }
    if automation::finish_named(e, taken) {
        if let (true, Some(app)) = (taken && e.s.sound, app) {
            play_sound(app, &e.s.break_audio.cue(false, &e.s.sound_pair), e.s.volume_break);
        }
        return;
    }
    if let Some(b) = e.brk.take() {
        e.cycle_snoozes = 0;
        if e.unbroken_work >= 60 {
            e.day.sessions.push((e.unbroken_work / 60, taken));
            if e.day.sessions.len() > 48 {
                e.day.sessions.remove(0);
            }
        }
        if taken {
            e.paused_overtime = 0;
            e.day.taken += 1;
            e.day.break_secs += b.t.min(b.dur);
            // A real break clears the debt completely. Otherwise a user who
            // skipped three times would need three perfect breaks to recover,
            // which feels punitive rather than firm.
            e.debt = 0;
            if b.long {
                e.shorts = 0;
            } else {
                e.shorts += 1;
            }
            wellness::reset_after_break(e);
            if let (true, Some(app)) = (e.s.sound, app) {
                play_sound(app, &e.s.break_audio.cue(false, &e.s.sound_pair), e.s.volume_break);
            }
        } else {
            e.day.skipped += 1;
            e.debt += 1;

            // If they skip a long break, reset the counter but keep a penalty
            // (start at 1 instead of 0) so the next long break arrives sooner.
            // If they skip a short break, still increment the counter so the
            // long break isn't delayed forever.
            if b.long {
                e.shorts = 1;
            } else {
                e.shorts += 1;
            }
        }
        e.returning = 1;
        if let Some(app) = app {
            let app_clone = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                crate::hide(&app_clone, "overlay");
                crate::hide(&app_clone, "dim");
            });
        }
    }
    e.work = if taken {
        0
    } else {
        // Soft mode means "skip this cycle". Smart mode means "fine, but this
        // comes back soon". Focused mode never gets here because it is locked.
        let next_in = e.retry_after_skip();
        e.interval().saturating_sub(next_in)
    };
    if taken {
        e.unbroken_work = 0;
    }
    e.heads_up = false;
    e.heads_up_until = 0;
    e.pending_since = 0;
}

// ---------- commands ----------

#[tauri::command]
fn snapshot(eng: State<Eng>) -> Value {
    eng.0.lock().unwrap().snap(now_epoch())
}

#[tauri::command]
fn get_settings(eng: State<Eng>) -> Settings {
    eng.0.lock().unwrap().s.clone()
}

#[tauri::command]
fn set_settings(app: AppHandle, eng: State<Eng>, s: Settings) {
    let mut e = eng.0.lock().unwrap();
    let mut s = s.normalized();
    if s.activity.enabled != e.s.activity.enabled { e.activity.preview_until = 0; }
    if s.wellness.hide_recordings != e.s.wellness.hide_recordings
        && wellness::capture::apply(&app, s.wellness.hide_recordings).is_err() {
        s.wellness.hide_recordings = e.s.wellness.hide_recordings;
    }
    // The shortcut service commits each binding only after Windows accepts it.
    s.automation.shortcuts = e.s.automation.shortcuts.clone();
    s.automation.task_start = e.s.automation.task_start.clone();
    s.automation.task_end = e.s.automation.task_end.clone();
    if s.autostart != e.s.autostart {
        set_autostart(s.autostart);
    }
    if s.app_theme != e.s.app_theme {
        let theme = appearance::native(&s.app_theme);
        for label in ["settings", "panel"] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.set_theme(theme);
                #[cfg(windows)]
                {
                    let _ = window_vibrancy::clear_blur(&w);
                    let _ = window_vibrancy::apply_acrylic(&w, Some((0, 0, 0, 0)));
                }
            }
        }
    }
    e.s = s;
    browser_usage::consent(&e.s.website_browsers);
    activity::sync(&app, &mut e, now_epoch_ms());
    wellness::reconcile(&app, &mut e);
    save(&app, &e);
    let _ = app.emit("snap", e.snap(now_epoch()));
}

#[tauri::command]
fn reset_settings(app: AppHandle, eng: State<Eng>) -> Settings {
    let defaults = Settings::default();
    let mut e = eng.0.lock().unwrap();
    shortcuts::reset(&app);
    if e.s.autostart != defaults.autostart {
        set_autostart(defaults.autostart);
    }
    e.s = defaults.clone();
    browser_usage::consent(&e.s.website_browsers);
    e.activity.preview_until = 0;
    activity::sync(&app, &mut e, now_epoch_ms());
    let _ = wellness::capture::apply(&app, false);
    wellness::reconcile(&app, &mut e);
    save(&app, &e);

    let theme = appearance::native(&defaults.app_theme);
    for label in ["settings", "panel"] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.set_theme(theme);
        }
    }
    let _ = app.emit("snap", e.snap(now_epoch()));
    defaults
}

#[tauri::command]
fn end_break_early(app: AppHandle, eng: State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    if e.brk.as_ref().is_some_and(|b| b.t >= b.dur || (e.schedule.active.is_none() && e.skippable()
        && e.s.break_appearance.can_end(b.t, b.dur)))
    {
        finish_break(Some(&app), &mut e, true);
        save(&app, &e);
        let _ = app.emit("snap", e.snap(now_epoch()));
    }
}

#[tauri::command]
fn skip_break(app: AppHandle, eng: State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    if e.brk.as_ref().is_some_and(|b| b.t >= b.dur) {
        finish_break(Some(&app), &mut e, true);
        save(&app, &e);
        let _ = app.emit("snap", e.snap(now_epoch()));
    } else if e.brk.is_some() && e.skippable() {
        finish_break(Some(&app), &mut e, false);
        save(&app, &e);
        let _ = app.emit("snap", e.snap(now_epoch()));
    } else if e.brk.is_none() {
        if !e.can_advance_skip() { return; }
        e.day.advance_skipped += 1;
        e.natural.decision = None;
        e.pending = false;
        e.heads_up = false;
        e.warned = false;
        hide(&app, "advance");
        hide(&app, "nudge");
        e.work = 0;
        e.snooze_credit = 0;
        e.cycle_snoozes = 0;
        e.debt += 1;
        e.day.skipped += 1;
        let interval_mins = e.interval() / 60;
        e.day.sessions.push((interval_mins, false));
        save(&app, &e);
        let _ = app.emit("snap", e.snap(now_epoch()));
    }
}

#[tauri::command]
fn delay_break(app: AppHandle, eng: State<Eng>, secs: u32) {
    postpone_for(app, eng, secs.clamp(60, 900));
}

fn postpone_for(app: AppHandle, eng: State<Eng>, additional_secs: u32) {
    let mut e = eng.0.lock().unwrap();
    if !e.can_snooze() {
        if e.s.mode != "focused" && e.schedule.active.is_none() { advance::snoozed(&app, &e, false); }
        return;
    }
    e.natural.decision = None;

    let during_break = e.brk.is_some();
    let remaining = if during_break { 0 } else { e.next_in() };
    if during_break {
        control::fire_task(&e.s.automation.task_end);
        e.brk = None;
        e.returning = 1;
        e.debt += 1;
        hide(&app, "overlay");
        hide(&app, "dim");
    }
    e.pending = false;
    e.pending_since = 0;
    e.warned = false;
    if e.heads_up {
        e.heads_up = false;
        e.heads_up_until = 0;
        hide(&app, "nudge");
        hide(&app, "dim");
    }
    hide(&app, "advance");
    e.last_delay_secs = additional_secs;
    e.day.snoozed += 1;
    e.cycle_snoozes += 1;
    e.day.snoozed_secs = e.day.snoozed_secs.saturating_add(additional_secs);
    e.set_next_in(remaining.saturating_add(additional_secs));
    advance::snoozed(&app, &e, true);
    save(&app, &e);
    let _ = app.emit("snap", e.snap(now_epoch()));
}

#[tauri::command]
fn break_now(app: AppHandle, eng: State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    if e.brk.is_none() {
        e.paused_until = 0;
        automation::start_next(&app, &mut e);
    }
    hide(&app, "panel");
}


#[tauri::command]
fn pause_for(app: AppHandle, eng: State<Eng>, minutes: u32) {
    let until = match minutes {
        0 => 0,
        u32::MAX => u64::MAX,
        minutes => now_epoch() + u64::from(minutes.min(1440)) * 60,
    };
    set_manual_pause(&app, &mut eng.0.lock().unwrap(), until);
}

#[tauri::command]
fn toggle_pause(app: AppHandle, eng: State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    let now = now_epoch();
    let until = if now < e.paused_until { 0 } else { now + 3600 };
    set_manual_pause(&app, &mut e, until);
}

fn set_manual_pause(app: &AppHandle, e: &mut Engine, until: u64) {
    e.paused_until = until;
    e.pending = false;
    e.pending_since = 0;
    e.warned = false;
    e.heads_up = false;
    e.heads_up_until = 0;
    if e.brk.is_some() {
        control::fire_task(&e.s.automation.task_end);
        e.schedule.active = None;
        e.brk = None;
        hide(app, "overlay");
    }
    hide(app, "advance");
    hide(app, "nudge");
    hide(app, "dim");
    let _ = app.emit("snap", e.snap(now_epoch()));
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    hide(&app, "panel");
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn settings_window_action(app: AppHandle, action: String) {
    let Some(window) = app.get_webview_window("settings") else {
        return;
    };

    match action.as_str() {
        "minimize" => {
            let _ = window.minimize();
        }
        "maximize" => {
            if window.is_maximized().unwrap_or(false) {
                let _ = window.unmaximize();
            } else {
                let _ = window.maximize();
            }
        }
        "close" => {
            let _ = window.hide();
        }
        _ => {}
    }
}

#[tauri::command]
fn open_contact(kind: String) -> Result<(), String> {
    let target = match kind.as_str() {
        "issues" => "https://github.com/MDSD0/GazeOff/issues/new/choose",
        "email" => "mailto:mr.imcommon@gmail.com?subject=GazeOff%20feedback",
        _ => return Err("unknown contact destination".into()),
    };

    #[cfg(windows)]
    let result = std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", target])
        .spawn();

    #[cfg(not(windows))]
    let result = std::process::Command::new("xdg-open").arg(target).spawn();

    result
        .map(|_| ())
        .map_err(|error| format!("could not open contact destination: {error}"))
}

#[tauri::command]
fn welcome_action(app: AppHandle, eng: State<Eng>, action: String) {
    match action.as_str() {
        "start" => {
            eng.0.lock().unwrap().paused_until = 0;
            hide(&app, "welcome");
        }
        "settings" => {
            hide(&app, "welcome");
            if let Some(window) = app.get_webview_window("settings") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        "close" => hide(&app, "welcome"),
        _ => {}
    }
}

#[tauri::command]
fn wallpaper_data_url() -> Option<String> {
    current_wallpaper_data_url()
}

#[tauri::command]
fn wellness_capture_status(app: AppHandle) -> Value {
    let protected = app.get_webview_window("nudge").is_some_and(|w| wellness::capture::enabled(&w));
    json!({"supported": wellness::capture::supported(), "protected": protected})
}

#[tauri::command]
fn set_wellness_capture(app: AppHandle, eng: State<Eng>, enabled: bool) -> Result<(), String> {
    let mut e = eng.0.lock().unwrap();
    wellness::capture::apply(&app, enabled)?;
    e.s.wellness.hide_recordings = enabled;
    save(&app, &e);
    Ok(())
}

#[tauri::command]
fn wellness_mirror_ready(app: AppHandle, eng: State<Eng>, window: tauri::WebviewWindow) {
    wellness::mirror_ready(&app, &eng.0.lock().unwrap(), window.label());
}

#[tauri::command]
async fn wellness_displays(app: AppHandle) -> Vec<Value> {
    wellness::ensure_mirrors(&app);
    wellness::displays(&app)
}

#[tauri::command]
fn complete_wellness_reminder(app: AppHandle, eng: State<Eng>, id: String) {
    wellness::acknowledge(&app, &mut eng.0.lock().unwrap(), &id);
}

#[tauri::command]
fn test_nudge(app: AppHandle, eng: State<Eng>, kind: String) {
    let mut e = eng.0.lock().unwrap();
    if kind == "break" {
        present_nudge(&app, &mut e, "test_break", 5);
    } else if kind == "test_prebreak" {
        present_nudge(&app, &mut e, "test_prebreak", 5);
    } else {
        present_nudge(&app, &mut e, &kind, 0);
    }
}

#[tauri::command]
fn test_prebreak_sequence(_app: AppHandle, eng: State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    e.paused_until = 0;
    e.work = e.interval();
    e.pending = true;
    e.pending_since = 0;
}

#[tauri::command]
fn test_afk_prompt(app: AppHandle, eng: State<Eng>) {
    natural::notify(&app, &eng.0.lock().unwrap(), true);
}

fn recovery_score(e: &Engine) -> f64 {
    let m = focus_stats::metrics(&e.day, e.unbroken_work);
    (m.discipline + m.adherence).round()
}

#[tauri::command]
fn get_recovery_score(eng: State<Eng>) -> f64 {
    recovery_score(&eng.0.lock().unwrap())
}

/// Stats for the Studio page: today's totals, the live eye score, the streak,
/// and the last 7 days (history + today) for the bar chart.
#[tauri::command]
fn get_stats(eng: State<Eng>, history_days: Option<usize>) -> Value {
    let e = eng.0.lock().unwrap();
    let count = history_days.unwrap_or(7).clamp(1, HISTORY_DAYS);
    let start = e.history.len().saturating_sub(count - 1);
    let mut days: Vec<Value> = Vec::with_capacity(count);
    for d in e.history[start..].iter().chain(std::iter::once(&e.day)) {
        let live = if std::ptr::eq(d, &e.day) { e.unbroken_work } else { 0 };
        let m = focus_stats::metrics(d, live);
        let mut row = json!(d);
        if let Some(fields) = row.as_object_mut() { fields.remove("focus_session_secs"); }
        row["longest"] = json!(m.longest);
        row["weighted_p90"] = json!(m.weighted_p90);
        row["score_available"] = json!(d.screen_secs > 0);
        row["score"] = json!((d.screen_secs > 0).then(|| (m.discipline + m.adherence).round()));
        row["typical"] = json!(m.median);
        row["discipline"] = json!(m.discipline);
        row["adherence"] = json!(m.adherence);
        days.push(row);
    }
    json!({
        "score": days.last().map(|d| &d["score"]),
        "streak": e.streak,
        "today": {
            "screen_secs": e.day.screen_secs,
            "break_secs": e.day.break_secs,
            "taken": e.day.taken,
            "planned_taken": e.day.planned_taken,
            "skipped": e.day.skipped,
            "longest": e.day.longest.max(e.unbroken_work),
        },
        "days": days,
    })
}

// ---------- main ----------

fn main() {
    let Some(control_pipe) = control::bootstrap() else { return; };
    let engine = Arc::new(Mutex::new(Engine::default()));

    tauri::Builder::default()
        .manage(Eng(engine.clone()))
        .invoke_handler(tauri::generate_handler![
            automation::planned_action,
            automation::planned_prompt_state,
            automation::custom_break,
            shortcuts::assign_shortcut,
            shortcuts::shortcut_issues,
            outlook_calendar::outlook_status,
            outlook_calendar::outlook_folders,
            control::assign_break_task,
            snapshot,
            advance::preview_advance_alert,
            get_settings,
            set_settings,
            reset_settings,
            skip_break,
            end_break_early,
            natural::flip_natural_break,
            microphones::input_devices,
            delay_break,
            break_now,
            toggle_pause,
            pause_for,
            open_settings,
            settings_window_action,
            open_contact,
            welcome_action,
            wallpaper_data_url,
            break_screen::preview_break_screen,
            break_screen::close_break_preview,
            break_screen::sync_split_desktop,
            break_screen::break_preview_state,
            break_screen::break_displays,
            activity::preview_desktop_activity,
            activity::dismiss_desktop_activity,
            break_screen::lock_workstation,
            break_screen::import_break_photo,
            break_screen::break_photo_data,
            break_screen::remove_break_photo,
            break_audio::import_break_audio,
            break_audio::read_break_audio,
            get_recovery_score,
            get_stats,

            test_afk_prompt,
            test_nudge,
            complete_wellness_reminder,
            wellness_displays,
            wellness_mirror_ready,
            wellness_capture_status,
            set_wellness_capture,
            test_prebreak_sequence
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            advance::setup(&handle)?;
            // Keep the whole reminder on the cursor's monitor, including the posture trail.
            let tracker_handle = handle.clone();
            std::thread::spawn(move || {
                let mut last = None;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    if TRACK_CURSOR.load(Ordering::Relaxed) {
                        if let Some(point) = cursor_pos() {
                            if last != Some(point) {
                                place_nudge_at(&tracker_handle, point.0, point.1);
                                last = Some(point);
                            }
                        }
                    } else {
                        last = None;
                    }
                }
            });

            let engine = handle.state::<Eng>().0.clone();
            let show_welcome = {
                let mut e = engine.lock().unwrap();
                load(&handle, &mut e);
                let show_welcome = e.welcome_version < WELCOME_VERSION;
                if show_welcome {
                    e.welcome_version = WELCOME_VERSION;
                    save(&handle, &e);
                }
                if !e.s.start_timer_on_launch {
                    e.paused_until = u64::MAX;
                }
                let (date, _, _) = local_clock();
                if e.day.date != date {
                    archive_day(&mut e, date);
                }
                show_welcome
            };

            activity::install(&handle)?;
            let initial_theme = {
                let s = engine.lock().unwrap().s.app_theme.clone();
                appearance::native(&s)
            };

            // windows (all hidden until needed)
            let _welcome =
                WebviewWindowBuilder::new(app, "welcome", WebviewUrl::App("welcome.html".into()))
                    .transparent(false)
                    .decorations(false)
                    .resizable(false)
                    .title("Welcome to GazeOff")
                    .inner_size(720.0, 540.0)
                    .center()
                    .visible(show_welcome)
                    .build()?;
            let overlay =
                WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
                    .transparent(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .shadow(false)
                    .visible(false)
                    .build()?;
            let dim =
                WebviewWindowBuilder::new(app, "dim", WebviewUrl::App("dim.html".into()))
                    .transparent(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .focused(false)
                    .focusable(false)
                    .shadow(false)
                    .visible(false)
                    .build()?;
            let _nudge =
                WebviewWindowBuilder::new(app, "nudge", WebviewUrl::App("nudge.html".into()))
                    .transparent(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .shadow(false)
                    .focused(false)
                    .focusable(false)
                    .inner_size(164.0, 42.0)
                    .visible(false)
                    .build()?;
            let _dock = WebviewWindowBuilder::new(app, "wellness-dock", WebviewUrl::App("wellness-dock.html".into()))
                .transparent(true).decorations(false).always_on_top(true).skip_taskbar(true)
                .resizable(false).shadow(false).focused(false).focusable(false).visible(false).build()?;
            wellness::ensure_mirrors(&handle);
            {
                let mut e = engine.lock().unwrap();
                if e.s.wellness.hide_recordings && wellness::capture::apply(&handle, true).is_err() {
                    e.s.wellness.hide_recordings = false;
                    save(&handle, &e);
                }
            }
            let afk_prompt = WebviewWindowBuilder::new(
                app,
                "afk_prompt",
                WebviewUrl::App("afk_prompt.html".into()),
            )
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            .inner_size(360.0, 138.0)
            .visible(false)
            .build()?;
            let panel =
                WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("panel.html".into()))
                    .transparent(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .theme(initial_theme)
                    .inner_size(304.0, 388.0)
                    .visible(false)
                    .build()?;
            let settings =
                WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
                    .transparent(true)
                    .decorations(false)
                    .resizable(true)
                    .theme(initial_theme)
                    .title("GazeOff")
                    .inner_size(960.0, 680.0)
                    .min_inner_size(720.0, 485.0)
                    .center()
                    .visible(false)
                    .build()?;
            square_window(&overlay);
            square_window(&dim);
            square_window(&afk_prompt);
            square_window(&panel);
            square_window(&settings);

            // Apply native Windows 11 Acrylic effect for rich blur
            #[cfg(windows)]
            {
                let _ = window_vibrancy::apply_acrylic(&panel, Some((0, 0, 0, 0)));
                let _ = window_vibrancy::apply_acrylic(&settings, Some((0, 0, 0, 0)));
            }

            // overlay and settings never truly close - they hide
            for label in ["welcome", "overlay", "settings", "panel", "nudge", "dim", "afk_prompt"] {
                if let Some(w) = app.get_webview_window(label) {
                    let wc = w.clone();
                    let is_panel = label == "panel";
                    let is_break = label == "overlay";
                    w.on_window_event(move |ev| match ev {
                        WindowEvent::CloseRequested { api, .. } => {
                            api.prevent_close();
                            if is_break {
                                let _ = wc.emit_to(wc.label(), "break-close-request", ());
                            } else {
                                let _ = wc.hide();
                            }
                        }
                        WindowEvent::Focused(false) if is_panel => {
                            let _ = wc.hide();
                        }
                        _ => {}
                    });
                }
            }

            // tray
            let m_break = MenuItem::with_id(app, "break", "Take a break now", true, None::<&str>)?;
            let m_test_blink = MenuItem::with_id(app, "test_blink", "Test Blink Nudge", true, None::<&str>)?;
            let m_test_post = MenuItem::with_id(app, "test_posture", "Test Posture Nudge", true, None::<&str>)?;
            let m_pause = MenuItem::with_id(app, "pause", "Pause for an hour", true, None::<&str>)?;
            let m_resume = MenuItem::with_id(app, "resume", "Resume", true, None::<&str>)?;
            let m_settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            let m_quit = MenuItem::with_id(app, "quit", "Quit gazeOff", true, None::<&str>)?;
            let menu =
                Menu::with_items(app, &[&m_break, &m_test_blink, &m_test_post, &m_pause, &m_resume, &m_settings, &m_quit])?;

            let eng_menu = engine.clone();
            let eng_tray = engine.clone();
            let _tray = TrayIconBuilder::with_id("main")
                .icon(tray_icon())
                .tooltip("gazeOff")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, ev| match ev.id().as_ref() {
                    "break" => {
                        let mut e = eng_menu.lock().unwrap();
                        if e.brk.is_none() {
                            e.paused_until = 0;
                            start_break(app, &mut e);
                        }
                    }
                    "test_blink" => {
                        let mut e = eng_menu.lock().unwrap();
                        present_nudge(app, &mut e, "blink", 0);
                    }
                    "test_posture" => {
                        let mut e = eng_menu.lock().unwrap();
                        present_nudge(app, &mut e, "posture", 0);
                    }
                    "pause" => {
                        let mut e = eng_menu.lock().unwrap();
                        set_manual_pause(app, &mut e, now_epoch() + 3600);
                    }
                    "resume" => {
                        eng_menu.lock().unwrap().paused_until = 0;
                    }
                    "settings" => {
                        if let Some(w) = app.get_webview_window("settings") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(move |tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        position,
                        ..
                    } = ev
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("panel") {
                            if w.is_visible().unwrap_or(false) {
                                let _ = w.hide();
                            } else {
                                let sf = w.scale_factor().unwrap_or(1.0);
                                let (pw, ph) = ((304.0 * sf) as i32, (388.0 * sf) as i32);
                                place_window_at(app, "panel", position.x as i32, position.y as i32, -(pw as f64 / sf) as i32, -(ph as f64 / sf) as i32 - 8);

                                let mode = eng_tray.lock().unwrap().s.app_theme.clone();
                                let theme = appearance::native(&mode);
                                let _ = w.set_theme(theme);

                                let _ = w.show();

                                #[cfg(windows)]
                                {
                                    let _ = window_vibrancy::clear_blur(&w);
                                    let _ = window_vibrancy::apply_acrylic(&w, Some((0, 0, 0, 0)));
                                }

                                let _ = w.set_focus();
                                let theme_str = appearance::resolved(&mode);
                                let _ = w.eval(format!("document.documentElement.setAttribute('data-theme', '{}'); document.body.setAttribute('data-theme', '{}');", theme_str, theme_str));
                                let _ = w.eval("if(typeof render === 'function' && window.__TAURI__ && window.__TAURI__.core) { window.__TAURI__.core.invoke('snapshot').then(render).catch(()=>{}); }");
                            }
                        }
                    }
                })
                .build(app)?;

            // watch for the display turning off (lid shut / monitor asleep)
            WebviewWindowBuilder::new(app, "planned_prompt", WebviewUrl::App("planned-prompt.html".into()))
                .title("Planned break").inner_size(352.0, 150.0).visible(false).focused(false)
                .resizable(false).decorations(false).skip_taskbar(true).always_on_top(true).build()?;
            shortcuts::start(&handle, engine.lock().unwrap().s.automation.shortcuts.clone());
            control::serve(&handle, control_pipe);
            spawn_display_monitor();

            // the 1 Hz heartbeat
            let eng_tick = engine.clone();
            let media_sessions = media_sessions::Sessions::start(engine.clone());
            let calendar = outlook_calendar::Calendar::start(&handle, engine.clone());
            std::thread::spawn(move || {
                let mut last_tip = String::new();
                let focus_state = Arc::new(std::sync::atomic::AtomicU8::new(0));
                let mut last_smart_paused = false;
                let mut last_activity = "";
                let mut last_idle_state = false;
                let mut last_cursor = cursor_pos();
                // Smart-pause sensors (fullscreen/process scan + the registry walk
                // for mic/camera) are the only heavy win32 calls here, so we run
                // them at most every 2 s and reuse the verdict on the off ticks.
                let mut sense_age: u32 = 0;
                let mut website_tracker = browser_usage::Tracker::default();
                let mut cached_video = false;
                let mut cached_game = false;
                let mut cached_meeting = false;
                let mut cached_focus = None;
                let mut foreground_name = None;
                let mut cached_recording = false;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    let now = now_epoch();
                    let idle = idle_secs();
                    let cur = cursor_pos();
                    let mut e = eng_tick.lock().unwrap();
                    website_tracker.collect(&mut e);

                    // day rollover: score yesterday, start fresh
                    let (date, day_second, wday) = local_clock();

                    if e.day.date != date {
                        if !e.day.date.is_empty() {
                            if e.day.taken > 0 && e.day.taken >= e.day.skipped {
                                e.streak += 1;
                            } else if e.day.taken + e.day.skipped > 0 {
                                e.streak = 0;
                            }
                        }
                        archive_day(&mut e, date);
                        e.natural = natural::State::default();
                        e.paused_overtime = 0;
                        // A new day never inherits yesterday's timer or an
                        // overnight away classification. The first real input
                        // after resume starts a clean work session.
                        e.work = 0;
                        e.snooze_credit = 0;
                        e.cycle_snoozes = 0;
                        e.unbroken_work = 0;
                        e.blink_t = 0;
                        e.post_t = 0;
                        e.pending = false;
                        e.pending_since = 0;
                        e.warned = false;
                        e.heads_up = false;
                        e.heads_up_until = 0;
                        e.afk_ready = true;
                        e.afk_prompt_showing = false;
                        e.afk_idle_secs = 0;
                        e.debt = 0;
                        e.debt_nudged_at = 0;
                        save(&handle, &e);
                    }

                    let display_off = DISPLAY_OFF.load(Ordering::Relaxed);
                    let display_away_secs = if display_off {
                        now.saturating_sub(DISPLAY_OFF_SINCE.load(Ordering::Relaxed))
                    } else {
                        DISPLAY_AWAY_SECS.swap(0, Ordering::Relaxed)
                    };
                    let planned_away = automation::handles_away(&e, wday, day_second, idle.max(display_away_secs));
                    let exclude_return = planned_away || now < e.paused_until || e.smart_paused
                        || !e.s.automation.timing.office_active(e.s.days, e.s.hours_start, e.s.hours_end, wday, day_second);
                    if natural::observe(&mut e, now, idle, display_away_secs, display_off, exclude_return) {
                        hide(&handle, "nudge");
                        if e.s.automation.timing.idle_return_alert { natural::notify(&handle, &e, false); }
                        save(&handle, &e);
                    }
                    let off_hours = !e.s.automation.timing.office_active(e.s.days, e.s.hours_start, e.s.hours_end, wday, day_second);
                    // Treat a dark display like a schedule pause so the tray shows
                    // it as resting and counting/reminders stop.
                    e.schedule_paused = off_hours || display_off;
                    e.smart_paused = false;
                    if now < e.paused_until {
                        e.pause_reason = "manual pause".into();
                    } else if display_off {
                        e.pause_reason = "display off".into();
                    } else if off_hours {
                        e.pause_reason = "outside active hours".into();
                    } else {
                        e.pause_reason.clear();
                    }
                    let paused = now < e.paused_until || off_hours || display_off;
                    // Planned breaks follow wall-clock time, even outside office hours.
                    if sense_age == 0 && (!paused || !e.s.automation.plans.is_empty()) {
                        let fullscreen = fullscreen_foreground();
                        let name = foreground_process_name();
                        let (likely_video, game) = foreground_av(name.as_deref(), fullscreen);
                        cached_video = media_sessions.video_active(name.as_deref(), e.s.automation.background_video, likely_video, &e.s.automation.video_exclusions);
                        cached_game = game;
                        foreground_name = name.clone();
                        cached_focus = name.filter(|exe| e.s.automation.focus_matches(Some(exe), fullscreen))
                            .or_else(|| automation::open_focus_app(&e.s.automation.focus_apps));
                        cached_meeting = e.s.smart_meeting && meeting_active(&e.s.automation);
                        cached_recording = e.s.automation.pause_recording
                            && ["graphicsCaptureProgrammatic", "graphicsCaptureWithoutBorder"].iter()
                                .any(|cap| device_in_use(cap, &e.s.automation.recording_exclusions));
                    }
                    sense_age = (sense_age + 1) % 2;
                    let video_now = e.s.smart_video && cached_video;
                    let gaming_now = e.s.smart_gaming && cached_game;
                    let meeting_now = e.s.smart_meeting && cached_meeting;
                    if sense_age == 0 && e.s.focus_behavior != "ignore" {
                        let state = Arc::clone(&focus_state);
                        let _ = handle.run_on_main_thread(move || {
                            use windows::UI::Shell::FocusSessionManager;
                            let active = FocusSessionManager::IsSupported().ok().filter(|ok| *ok)
                                .and_then(|_| FocusSessionManager::GetDefault().ok())
                                .and_then(|manager| manager.IsFocusActive().ok());
                            state.store(match active { Some(true) => 2, Some(false) => 1, None => 0 }, Ordering::Relaxed);
                        });
                    }
                    let focus_session_blocked = matches!(
                        (e.s.focus_behavior.as_str(), focus_state.load(Ordering::Relaxed)),
                        ("pause", 2) | ("only", 1)
                    );
                    let calendar_busy = e.s.automation.outlook_calendar && calendar.busy(now, e.s.automation.outlook_all_day);
                    let blocked = focus_session_blocked || video_now || gaming_now || meeting_now || cached_focus.is_some() || cached_recording || calendar_busy;

                    let (activity, notice) = if cached_focus.is_some() { ("focus", "Deep focus app active") }
                        else if calendar_busy { ("calendar", "Calendar event detected") }
                        else if cached_recording { ("capture", "Screen sharing active") }
                        else if meeting_now { ("meeting", "Call detected") }
                        else if video_now { ("video", "Video playback detected") }
                        else if gaming_now { ("game", "Game detected") } else { ("","") };
                    if !paused && !activity.is_empty() && activity != last_activity && e.brk.is_none()
                        && e.s.automation.timing.smart_alerts.iter().any(|x| x == activity) {
                        advance::feedback(&handle, &e.s.app_theme, notice, "Ⅱ");
                    }
                    last_activity = activity;
                    // nudge auto-dissolve (transient cues only - the heads-up persists)
                    if let Some(nudge) = e.timed_nudge {
                        let dismiss = nudge.dismiss_on_motion && !e.heads_up
                            && last_cursor.zip(cur).is_some_and(|((lx, ly), (x, y))| {
                                let dx = i64::from(x - lx);
                                let dy = i64::from(y - ly);
                                dx * dx + dy * dy > 240 * 240
                            });
                        if dismiss || now_epoch_ms() >= nudge.expires_at_ms {
                            e.timed_nudge = None;
                            wellness::expire(&handle, &mut e);
                        }
                    }

                    if e.brk.is_some() && !e.s.reset_timers_after_break && !paused {
                        wellness::tick(&mut e);
                    }
                    let hold_at_end = e.s.break_appearance.hold_at_end;
                    if let Some(b) = &mut e.brk {
                        b.t = b.t.saturating_add(1).min(b.dur);
                        if b.t >= b.dur && !hold_at_end {
                            finish_break(Some(&handle), &mut e, true);
                            save(&handle, &e);
                            hide(&handle, "dim");
                        }
                    } else if e.returning > 0 {
                        e.returning -= 1;
                        if e.returning == 0 {
                            hide(&handle, "overlay");
                            hide(&handle, "dim");
                        }
                    } else if !paused {
                        // Smart pause is checked before accounting time. A full-screen
                        // game/video or an active call should not accrue break debt.
                        // The sensors are refreshed at most every 2 s (see above);
                        // the gating toggles are applied fresh every tick so flipping
                        // a setting takes effect immediately.
                        e.smart_paused = blocked;
                        if blocked && !last_smart_paused && e.s.sound_smart_pause {
                            play_sound(&handle, "notification-idle-time.wav", e.s.volume_reminders);
                        }
                        if !blocked && last_smart_paused {
                            e.cooldown_until = now + u64::from(e.s.automation.timing.cooldown);
                        }
                        last_smart_paused = blocked;
                        if let Some(name) = &cached_focus {
                            e.pause_reason = format!("deep focus · {name}");
                        } else if focus_session_blocked {
                            e.pause_reason = "Windows Focus schedule".into();
                        } else if calendar_busy {
                            e.pause_reason = "calendar event".into();
                        } else if cached_recording {
                            e.pause_reason = "screen capture".into();
                        } else if video_now {
                            e.pause_reason = "video playback".into();
                        } else if gaming_now {
                            e.pause_reason = "game".into();
                        } else if meeting_now {
                            e.pause_reason = "meeting or call".into();
                        } else {
                            e.pause_reason.clear();
                        }

                        if blocked {
                            if e.heads_up {
                                e.heads_up = false;
                                e.heads_up_until = 0;
                                e.timed_nudge = None;
                                hide(&handle, "nudge");
                            }
                        } else {
                            // time accounting
                            let is_idle = idle >= e.s.idle_pause.max(15) as u64;
                            if !is_idle && last_idle_state && e.s.sound_active_after_idle {
                                play_sound(&handle, "notification-high-engagement-activity.wav", e.s.volume_reminders);
                            }
                            last_idle_state = is_idle;

                            if afk_should_arm(idle, e.s.idle_reset) {

                                if e.heads_up {
                                    e.heads_up = false;
                                    e.heads_up_until = 0;
                                    hide(&handle, "nudge");
                                }
                            } else if e.afk_prompt_showing {
                                // The prompt is only used by the explicit preview in
                                // Advanced settings. Normal away periods are automatic.
                            } else if idle < e.s.idle_pause.max(15) as u64 {
                                e.afk_ready = false;
                                if e.snooze_credit > 0 { e.snooze_credit -= 1; }
                                else { e.work += 1; }
                                e.unbroken_work += 1;
                                let active_session = e.unbroken_work;
                                e.day.record_focus_second(active_session);
                                wellness::tick(&mut e);
                                e.day.screen_secs += 1;
                                if let Some(name) = &foreground_name {
                                    website_tracker.request(name, &e.s, &e.day.date);
                                }
                                if e.s.app_statistics {
                                    if let Some(name) = &foreground_name {
                                        *e.day.app_seconds.entry(name.clone()).or_default() += 1;
                                    }
                                }
                            }

                            let iv = e.interval();
                            let lead = e.s.lead_secs;

                            // Once due, first wait for Smart's natural pause, then run a
                            // complete countdown. The overlay cannot open until 5..1 has
                            // had its full screen time.
                            if e.work >= iv && now >= e.cooldown_until && !is_idle && !automation::near_plan(&e, wday, day_second, now) {
                                if !e.pending {
                                    e.pending = true;
                                    e.pending_since = now;
                                }
                                let ready_after_activity = pending_break_ready(
                                    e.work, iv, e.s.pause_typing_dragging, idle < 2 && cur == last_cursor,
                                    e.s.pause_typing_dragging && mouse_button_held(),
                                );
                                if !ready_after_activity && e.heads_up {
                                    e.heads_up = false;
                                    e.heads_up_until = 0;
                                    hide(&handle, "nudge");
                                }
                                match due_action(
                                    e.s.prebreak,
                                    e.heads_up,
                                    e.heads_up_until,
                                    now,
                                    ready_after_activity,
                                ) {
                                    DueAction::Wait => {
                                        if e.heads_up {
                                            let remain = countdown_remaining(now, e.heads_up_until);
                                            present_nudge(&handle, &mut e, "prebreak", remain);
                                        }
                                    }
                                    DueAction::StartCountdown => {
                                        e.heads_up = true;
                                        e.heads_up_until = now + lead as u64;
                                        present_nudge(&handle, &mut e, "prebreak", lead);
                                    }
                                    DueAction::StartBreak => {
                                        e.heads_up = false;
                                        e.heads_up_until = 0;
                                        e.timed_nudge = None;
                                        hide(&handle, "nudge");
                                        start_break(&handle, &mut e);
                                    }
                                }
                            } else {
                                if e.heads_up {
                                    e.heads_up = false;
                                    e.heads_up_until = 0;
                                    e.timed_nudge = None;
                                    hide(&handle, "nudge");
                                }
                                // One tiny surface handles all non-break nudges.
                                if let Some(milestone) = e.s.automation.timing.overtime
                                    .then(|| {
                                        overtime_nudge_milestone(
                                            e.unbroken_work.saturating_add(e.paused_overtime),
                                            e.debt_nudged_at,
                                        )
                                    })
                                    .flatten()
                                {
                                    e.debt_nudged_at = milestone;
                                    present_nudge(&handle, &mut e, "debt", 0);
                                } else {
                                    wellness::dispatch_due(&handle, &mut e);
                                }
                            }
                        }
                    } else if e.heads_up {
                        // paused / off-hours: clear any lingering heads-up
                        e.heads_up = false;
                        e.heads_up_until = 0;
                        e.timed_nudge = None;
                        hide(&handle, "nudge");
                        hide(&handle, "dim");
                    }

                    // Reminders during a "smart" pause (video/game/meeting) only.
                    // A manual pause or off-hours means the user has deliberately
                    // switched the app off, so we stay quiet then.
                    if e.s.reminders_during_pauses && e.brk.is_none() && e.smart_paused {
                        let is_idle = idle >= e.s.idle_pause.max(15) as u64;
                        if !is_idle {
                            wellness::tick(&mut e);
                            wellness::dispatch_due(&handle, &mut e);
                        }
                    }

                    if e.s.automation.timing.overtime && e.s.automation.timing.overtime_while_paused
                        && (blocked || now < e.paused_until) && !off_hours && !display_off && e.brk.is_none()
                        && idle < u64::from(e.s.idle_pause) {
                        e.paused_overtime = e.paused_overtime.saturating_add(1);
                        let elapsed = e.unbroken_work.saturating_add(e.paused_overtime);
                        if let Some(milestone) = overtime_nudge_milestone(elapsed, e.debt_nudged_at) {
                            e.debt_nudged_at = milestone;
                            present_nudge(&handle, &mut e, "debt", 0);
                        }
                    }
                    let alert_active = !paused && !blocked && idle < u64::from(e.s.idle_pause)
                        && !automation::near_plan(&e, wday, day_second, now);
                    advance::tick(&handle, &mut e, alert_active);
                    wellness::sync_dock(&handle, &mut e);
                    // tray tooltip reflects state (the icon itself is static)
                    let plan_blocked = blocked || now < e.cooldown_until || now < e.paused_until || display_off;
                    automation::tick(&handle, &mut e, now, wday, day_second, idle.max(display_away_secs), plan_blocked);
                    let icon_paused = now < e.paused_until || e.schedule_paused || e.smart_paused;
                    let tip = if icon_paused {
                        if e.pause_reason.is_empty() {
                            "gazeOff - resting".to_string()
                        } else {
                            format!("gazeOff - paused: {}", e.pause_reason)
                        }
                    } else if e.brk.is_some() {
                        "gazeOff - break in progress".to_string()
                    } else {
                        let s = e.next_in();
                        if s < 60 {
                            format!("gazeOff - break in {}s", s)
                        } else {
                            format!("gazeOff - break in {}m", (s as f32 / 60.0).ceil() as u32)
                        }
                    };
                    activity::sync(&handle, &mut e, now_epoch_ms());
                    let snap = e.snap(now);
                    drop(e);
                    last_cursor = cur;

                    if let Some(tray) = handle.tray_by_id("main") {
                        if tip != last_tip {
                            let _ = tray.set_tooltip(Some(&tip));
                            last_tip = tip;
                        }
                        let _ = handle.emit("snap", snap);
                    }
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building gazeOff")
        .run(|_app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snooze_and_overnight_hours_cover_boundaries() {
        let mut e = Engine::default();
        e.s.interval_secs = 60;
        e.set_next_in(960);
        assert_eq!(e.next_in(), 960);
        e.set_next_in(45);
        assert_eq!(e.next_in(), 45);
        assert_eq!(e.snooze_credit, 0);
        assert!(office_time(1 << 5, 22, 6, 5, 23));
        assert!(office_time(1 << 5, 22, 6, 6, 5));
        assert!(!office_time(1 << 5, 22, 6, 6, 6));
    }

    #[test]
    fn wellness_reminders_get_four_full_seconds_even_while_the_pointer_moves() {
        for kind in ["blink", "posture"] {
            let nudge = TimedNudge::for_kind(kind, 1234).unwrap();
            assert_eq!(nudge.expires_at_ms, 5234);
            assert!(!nudge.dismiss_on_motion);
        }
    }

    #[test]
    fn recommended_defaults_match_the_settings_page() {
        let settings = Settings::default();
        assert_eq!(settings.short_secs, 30);
        assert_eq!(settings.long_secs, 3 * 60);
        assert_eq!(settings.long_every, 5);
        assert!(settings.start_timer_on_launch);
        assert_eq!(settings.mode, "smart");
        assert_eq!(settings.idle_pause, 2 * 60);
        assert_eq!(settings.posture_secs, 15 * 60);
        assert_eq!(settings.blink_secs, 10 * 60);
        assert_eq!(settings.alert_position, "bottom_center");
        assert!(settings.reminders_during_pauses);
        assert!(!settings.show_reminder_text);
        assert!(!settings.display_off_break);
    }

    #[test]
    fn new_users_start_with_empty_local_stats() {
        let engine = Engine::default();
        assert_eq!(engine.day.taken, 0);
        assert_eq!(engine.day.skipped, 0);
        assert_eq!(engine.day.screen_secs, 0);
        assert_eq!(engine.day.break_secs, 0);
        assert!(engine.day.sessions.is_empty());
        assert!(engine.history.is_empty());
        assert_eq!(engine.streak, 0);
    }

    #[test]
    fn water_is_added_once_and_can_be_removed() {
        let mut store = json!({"settings_version": 3, "settings": {"wellness": {"custom": []}}});
        let settings = settings_from_store(&store);
        assert_eq!(settings.wellness.custom.len(), 1);
        store["settings"] = serde_json::to_value(settings).unwrap();
        assert_eq!(settings_from_store(&store).wellness.custom.len(), 1);
        store["settings_version"] = json!(4);
        store["settings"]["wellness"]["custom"] = json!([]);
        assert!(settings_from_store(&store).wellness.custom.is_empty());
    }

    #[test]
    fn shorter_reminders_migrate_only_the_previous_default() {
        for (version, saved, expected) in [(2, 8, 4), (2, 6, 6), (3, 8, 8)] {
            let store = json!({
                "settings_version": version,
                "settings": {"blink_secs": 720, "wellness": {"duration_secs": saved}}
            });
            let settings = settings_from_store(&store);
            assert_eq!(settings.wellness.duration_secs, expected);
            assert_eq!(settings.blink_secs, 720);
        }
    }

    #[test]
    fn legacy_saved_settings_migrate_once_to_new_defaults() {
        let legacy = json!({
            "settings": {
                "short_secs": 20,
                "blink_secs": 60,
                "alert_position": "center"
            }
        });

        let settings = settings_from_store(&legacy);
        assert_eq!(settings.short_secs, 30);
        assert_eq!(settings.long_secs, 3 * 60);
        assert_eq!(settings.long_every, 5);
        assert!(settings.start_timer_on_launch);
        assert_eq!(settings.blink_secs, 10 * 60);
        assert_eq!(settings.alert_position, "bottom_center");
    }

    #[test]
    fn balanced_allows_skipping_after_a_short_delay_and_respects_advance_limit() {
        let mut e = Engine::default();
        e.debt = 5;
        assert!(!e.can_advance_skip());
        e.s.automation.timing.advance_skip = true;
        e.s.automation.timing.advance_skip_limit = 1;
        assert!(e.can_advance_skip());
        e.day.advance_skipped = 1;
        assert!(!e.can_advance_skip());
        e.brk = Some(Brk { long: false, dur: 30, t: 0 });
        assert!(!e.skippable());
        e.brk.as_mut().unwrap().t = 3;
        assert!(e.skippable());
        assert_eq!(e.retry_after_skip(), e.interval());
        e.s.mode = "focused".into();
        assert!(!e.skippable());
    }
    #[test]
    fn overtime_nudges_only_fire_on_fifteen_minute_milestones() {
        assert_eq!(overtime_nudge_milestone(29 * 60 + 59, 0), None);
        assert_eq!(overtime_nudge_milestone(30 * 60, 0), Some(30));
        assert_eq!(overtime_nudge_milestone(44 * 60, 30), None);
        assert_eq!(overtime_nudge_milestone(45 * 60, 30), Some(45));
        assert_eq!(overtime_nudge_milestone(60 * 60, 45), Some(60));
        assert_eq!(overtime_nudge_milestone(74 * 60, 60), None);
        assert_eq!(overtime_nudge_milestone(75 * 60, 60), Some(75));
    }

    #[test]
    fn skips_rewind_scheduling_but_not_unbroken_work() {
        let mut engine = Engine {
            work: 20 * 60,
            unbroken_work: 45 * 60,
            brk: Some(Brk {
                long: false,
                dur: 25,
                t: 4,
            }),
            ..Engine::default()
        };

        finish_break(None, &mut engine, false);
        assert_eq!(engine.work, 0);
        assert_eq!(engine.unbroken_work, 45 * 60);
        assert_eq!(engine.returning, 1);

        engine.brk = Some(Brk {
            long: false,
            dur: 25,
            t: 25,
        });
        finish_break(None, &mut engine, true);
        assert_eq!(engine.work, 0);
        assert_eq!(engine.unbroken_work, 0);
        assert_eq!(engine.debt, 0);
        assert_eq!(engine.returning, 1);
    }

    #[test]
    fn afk_prebreak_and_typing_thresholds_are_exact() {
        assert!(!afk_should_arm(299, 300));
        assert!(afk_should_arm(300, 300));

        assert_eq!(countdown_remaining(100, 105), 5);
        assert_eq!(countdown_remaining(104, 105), 1);
        assert_eq!(countdown_remaining(105, 105), 0);
        assert_eq!(countdown_remaining(106, 105), 0);

        assert_eq!(due_action(true, false, 0, 100, false), DueAction::Wait);
        assert_eq!(
            due_action(true, false, 0, 100, true),
            DueAction::StartCountdown
        );
        assert_eq!(due_action(true, true, 105, 100, true), DueAction::Wait);
        assert_eq!(
            due_action(true, true, 105, 105, true),
            DueAction::StartBreak
        );
        assert_eq!(
            due_action(false, false, 0, 100, true),
            DueAction::StartBreak
        );

        assert!(!pending_break_ready(1199, 1200, false, false, false));
        assert!(pending_break_ready(1200, 1200, false, true, true));
        assert!(!pending_break_ready(1200, 1200, true, true, false));
        assert!(!pending_break_ready(1200, 1200, true, false, true));
        assert!(pending_break_ready(1200, 1200, true, false, false));
    }

    #[test]
    fn five_minutes_away_automatically_completes_one_break() {
        let mut engine = Engine {
            work: 18 * 60,
            unbroken_work: 18 * 60,
            debt: 2,
            pending: true,
            heads_up: true,
            ..Engine::default()
        };

        complete_away_break(&mut engine, 8 * 60);

        assert_eq!(engine.day.taken, 1);
        assert_eq!(engine.day.break_secs, 5 * 60);
        assert_eq!(engine.work, 0);
        assert_eq!(engine.unbroken_work, 0);
        assert_eq!(engine.debt, 0);
        assert!(!engine.pending);
        assert!(!engine.heads_up);
        assert!(engine.afk_ready);
        assert!(!engine.afk_prompt_showing);
    }

    #[test]
    fn chill_and_locked_in_keep_distinct_skip_rules() {
        let mut engine = Engine {
            debt: 8,
            ..Engine::default()
        };

        engine.s.mode = "lenient".into();
        assert!(engine.skippable());
        assert_eq!(engine.retry_after_skip(), engine.interval());

        engine.s.mode = "focused".into();
        assert!(!engine.skippable());
        assert_eq!(engine.retry_after_skip(), 0);
    }
}
