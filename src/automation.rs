use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Automation {
    pub timing: timing::Timing,
    pub plans: Vec<Plan>,
    pub focus_apps: Vec<FocusApp>,
    pub meeting_exclusions: Vec<String>,
    pub recording_exclusions: Vec<String>,
    pub video_exclusions: Vec<String>,
    pub pause_recording: bool,
    pub background_video: bool,
    pub outlook_calendar: bool,
    pub outlook_all_day: bool,
    pub outlook_accepted_only: bool,
    pub outlook_folders: Option<Vec<String>>,
    pub task_start: String,
    pub task_end: String,
    pub shortcuts: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub minute: u32,
    pub duration: u32,
    pub days: u8,
    pub enabled: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FocusApp {
    pub exe: String,
    pub fullscreen: bool,
    #[serde(default)]
    pub when_open: bool,
}

pub fn app_name(input: &str) -> String {
    input
        .trim()
        .rsplit(['#', '/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

pub fn is_excluded(exe: &str, excluded: &[String]) -> bool {
    let name = app_name(exe);
    excluded.iter().any(|entry| entry == &name)
}

impl Automation {
    pub fn normalize(&mut self) {
        self.timing.normalize();
        let mut ids = std::collections::HashSet::new();
        self.plans.retain_mut(|plan| {
            plan.id = plan.id.trim().chars().take(80).collect();
            plan.title = plan.title.trim().chars().take(80).collect();
            plan.icon = plan.icon.chars().take(12).collect();
            plan.days &= 127;
            plan.duration = plan.duration.clamp(60, 7200);
            !plan.id.is_empty()
                && !plan.title.is_empty()
                && plan.minute < 1440
                && plan.days != 0
                && ids.insert(plan.id.clone())
        });
        for index in 0..self.plans.len() {
            let (earlier, remaining) = self.plans.split_at_mut(index);
            let plan = &mut remaining[0];
            if plan.enabled && earlier.iter().any(|p| p.enabled && plan.overlaps(p)) {
                plan.enabled = false;
            }
        }
        for list in [&mut self.meeting_exclusions, &mut self.recording_exclusions, &mut self.video_exclusions] {
            *list = list
                .iter()
                .map(|s| app_name(s))
                .filter(|s| !s.is_empty())
                .collect();
            list.sort();
            list.dedup();
        }
        let mut names = std::collections::HashSet::new();
        self.focus_apps.retain_mut(|app| {
            app.exe = app_name(&app.exe);
            !app.exe.is_empty() && app.exe != "gazeoff.exe" && names.insert(app.exe.clone())
        });
    }

    pub fn focus_matches(&self, name: Option<&str>, fullscreen: bool) -> bool {
        self.focus_apps
            .iter()
            .any(|entry| Some(entry.exe.as_str()) == name && (!entry.fullscreen || fullscreen))
    }
}

// Check background applications only for rules explicitly configured for this mode.
pub fn open_focus_app(rules: &[FocusApp]) -> Option<String> {
    if !rules.iter().any(|r| r.when_open) { return None; }
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE { return None; }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry);
        let mut found = None;
        while ok != 0 {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
            if rules.iter().any(|r| r.when_open && r.exe == name) { found = Some(name); break; }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pending {
    id: String,
    started: u64,
    due: u64,
    deferred: bool,
    #[serde(default)]
    snoozed: u32,
    #[serde(default)]
    away: u32,
    #[serde(default)]
    credited_until: u64,
}

#[derive(Clone)]
pub struct NamedBreak {
    pub title: String,
    pub icon: String,
    pub duration: u32,
    pub planned: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleState {
    seen: BTreeMap<String, u64>,
    pending: Option<Pending>,
    #[serde(skip)]
    pub active: Option<NamedBreak>,
    #[serde(skip)]
    shown: bool,
    #[serde(skip)]
    blocked_last_tick: bool,
}

impl Plan {
    fn overlaps(&self, other: &Plan) -> bool {
        const WEEK: i32 = 7 * 86400;
        (0..7).filter(|day| self.days & (1 << day) != 0).any(|day| {
            let start = day * 86400 + self.minute as i32 * 60;
            (0..7).filter(|d| other.days & (1 << d) != 0).any(|d| {
                let other_start = d * 86400 + other.minute as i32 * 60;
                [other_start - WEEK, other_start, other_start + WEEK]
                    .iter()
                    .any(|&other_start| {
                        start < other_start + other.duration as i32
                            && other_start < start + self.duration as i32
                    })
            })
        })
    }

    fn age(&self, weekday: u8, local_second: u32, idle: u64) -> Option<u32> {
        let elapsed = (local_second + 86_400 - self.minute * 60) % 86_400;
        let day = if local_second < self.minute * 60 {
            (weekday + 6) % 7
        } else {
            weekday
        };
        (self.enabled
            && self.days & (1 << day) != 0
            && (elapsed < self.duration || idle >= elapsed.into()))
        .then_some(elapsed)
    }

    fn starts_soon(&self, weekday: u8, local_second: u32) -> bool {
        let wait = (self.minute * 60 + 86_400 - local_second) % 86_400;
        let day = if self.minute * 60 < local_second {
            (weekday + 1) % 7
        } else {
            weekday
        };
        self.enabled && wait < 120 && self.days & (1 << day) != 0
    }
}

pub fn near_plan(e: &Engine, weekday: u8, local_second: u32, now: u64) -> bool {
    e.schedule.pending.is_some()
        || e.s.automation.plans.iter().any(|plan| {
            plan.starts_soon(weekday, local_second)
                && e.schedule
                    .seen
                    .get(&plan.id)
                    .is_none_or(|seen| now.saturating_sub(*seen) > 18 * 3600)
        })
}

fn next_plan(e: &Engine, weekday: u8, second: u32, now: u64) -> Option<(&Plan, u32)> {
    if let Some((plan, p)) = pending_plan(e) { return Some((plan, p.due.saturating_sub(now) as u32)); }
    e.s.automation.plans.iter().filter(|p| p.enabled).filter_map(|p| {
        (0..=7u32).find_map(|offset| {
            let day = (u32::from(weekday) + offset) % 7;
            if p.days & (1 << day) == 0 { return None; }
            let wait = (offset * 86400 + p.minute * 60).checked_sub(second)?;
            let start = now + u64::from(wait);
            e.schedule.seen.get(&p.id).is_none_or(|last| last.abs_diff(start) > 18 * 3600)
                .then_some((p, wait))
        })
    }).min_by_key(|(_, wait)| *wait)
}

pub fn next_display(e: &Engine, now: u64) -> (u32, Option<&str>) {
    if e.s.automation.plans.is_empty() { return (e.next_in(), None); }
    let (_, second, day) = local_clock();
    match next_plan(e, day, second, now) {
        Some((p, wait)) if wait <= e.next_in() || e.schedule.pending.is_some() => (wait, Some(p.title.as_str())),
        _ => (e.next_in(), None),
    }
}

pub fn start_next(app: &AppHandle, e: &mut Engine) {
    let now = now_epoch();
    let (_, second, day) = local_clock();
    if e.schedule.pending.is_none() {
        if let Some((p, wait)) = next_plan(e, day, second, now).filter(|(_, wait)| *wait <= e.next_in()) {
            let id = p.id.clone();
            let start = now + u64::from(wait);
            e.schedule.seen.insert(id.clone(), start);
            e.schedule.pending = Some(Pending { id, started: start, due: now, away: 0, snoozed: 0, credited_until: start, deferred: false });
        }
    }
    if pending_plan(e).is_some() { begin_pending(app, e); } else { start_break(app, e); }
}

pub fn handles_away(e: &Engine, weekday: u8, local_second: u32, idle: u64) -> bool {
    e.schedule.pending.is_some()
        || e.schedule.active.as_ref().is_some_and(|p| p.planned)
        || e.s
            .automation
            .plans
            .iter()
            .any(|p| p.age(weekday, local_second, idle).is_some())
}

fn pending_plan(e: &Engine) -> Option<(&Plan, &Pending)> {
    let pending = e.schedule.pending.as_ref()?;
    let plan =
        e.s.automation
            .plans
            .iter()
            .find(|p| p.enabled && p.id == pending.id)?;
    Some((plan, pending))
}

fn prompt_data(e: &Engine) -> Value {
    pending_plan(e).map(|(plan, pending)| json!({
        "title": plan.title, "icon": plan.icon, "remaining": plan.duration.saturating_sub(pending.away),
        "id": plan.id, "occurrence": pending.started, "theme": crate::appearance::resolved(&e.s.app_theme),
        "can_snooze": planned_can_snooze(e, pending),
    })).unwrap_or(Value::Null)
}

fn planned_can_snooze(e: &Engine, p: &Pending) -> bool {
    (e.s.daily_snooze_limit == 0 || e.day.snoozed < e.s.daily_snooze_limit)
        && (e.s.break_snooze_limit == 0 || p.snoozed < e.s.break_snooze_limit)
}

fn hide_prompt(app: &AppHandle, e: &mut Engine) {
    if e.schedule.shown {
        hide(app, "planned_prompt");
        e.schedule.shown = false;
    }
}

fn offer(app: &AppHandle, e: &mut Engine) {
    if e.schedule.shown {
        return;
    }
    if let Some(window) = app.get_webview_window("planned_prompt") {
        if let Ok(Some(monitor)) = window.current_monitor().or_else(|_| app.primary_monitor()) {
            let scale = monitor.scale_factor();
            let origin = monitor.position();
            let size = monitor.size();
            let _ = window.set_position(PhysicalPosition::new(
                origin.x + size.width as i32 - (380.0 * scale) as i32,
                origin.y + size.height as i32 - (220.0 * scale) as i32,
            ));
        }
        let _ = window.emit("planned-prompt", prompt_data(e));
        let _ = window.show();
        e.schedule.shown = true;
    }
}

fn begin_pending(app: &AppHandle, e: &mut Engine) {
    if e.brk.is_some() {
        return;
    }
    let Some((plan, pending)) = pending_plan(e) else {
        return;
    };
    let named = NamedBreak {
        title: plan.title.clone(),
        icon: plan.icon.clone(),
        duration: plan.duration.saturating_sub(pending.away).max(1),
        planned: true,
    };
    hide_prompt(app, e);
    e.schedule.pending = None;
    e.schedule.active = Some(named);
    start_break(app, e);
    save(app, e);
}

pub fn tick(
    app: &AppHandle,
    e: &mut Engine,
    now: u64,
    day: u8,
    day_second: u32,
    idle: u64,
    blocked: bool,
) {
    if e.schedule.pending.is_none() {
        let candidate = e.s.automation.plans.iter().find_map(|plan| {
            let age = plan.age(day, day_second, idle)?;
            let start = now.saturating_sub(age.into());
            // The same local occurrence may acquire a different UTC offset on a DST transition.
            let fresh = e
                .schedule
                .seen
                .get(&plan.id)
                .is_none_or(|seen| start.abs_diff(*seen) > 18 * 3600);
            fresh.then(|| (plan.id.clone(), start, age))
        });
        if let Some((id, start, age)) = candidate {
            e.schedule
                .seen
                .retain(|_, seen| now.saturating_sub(*seen) < 3 * 86400);
            e.schedule.seen.insert(id.clone(), start);
            e.schedule.pending = Some(Pending {
                id,
                started: start,
                due: now,
                deferred: age > 5,
                snoozed: 0,
                away: 0,
                credited_until: start,
            });
            save(app, e);
        } else {
            return;
        }
    }
    let Some((plan, pending)) = pending_plan(e) else {
        hide_prompt(app, e);
        e.schedule.pending = None;
        save(app, e);
        return;
    };
    let duration = plan.duration;
    let window_end = pending.started + u64::from(duration);
    let pending = e.schedule.pending.as_mut().unwrap();
    if idle >= u64::from(e.s.idle_pause) {
        let from = pending
            .started
            .max(now.saturating_sub(idle))
            .max(pending.credited_until);
        let end = window_end.min(now);
        pending.away = pending
            .away
            .saturating_add(end.saturating_sub(from) as u32)
            .min(duration);
        pending.credited_until = end;
    }
    if pending.away >= duration {
        e.day.planned_taken += 1;
        e.paused_overtime = 0;
        e.debt_nudged_at = 0;
        e.afk_ready = true;
        e.work = 0;
        e.snooze_credit = 0;
        e.unbroken_work = 0;
        wellness::reset_after_break(e);
        hide_prompt(app, e);
        e.schedule.pending = None;
        save(app, e);
        return;
    }
    // A five-minute snooze retains a full break window after its new due time.
    let offer_until = if pending.snoozed > 0 { pending.due + u64::from(duration) } else { window_end };
    let minimum = (duration / 4).min(30);
    if offer_until.saturating_sub(now) < u64::from(minimum) || duration - pending.away < minimum {
        hide_prompt(app, e);
        e.schedule.pending = None;
        save(app, e);
        return;
    }
    if blocked || idle >= u64::from(e.s.idle_pause) || e.brk.is_some() || e.returning > 0 {
        pending.deferred = true;
        e.schedule.blocked_last_tick = true;
        hide_prompt(app, e);
        return;
    }
    if e.schedule.blocked_last_tick {
        pending.due = pending.due.max(now + 5);
        e.schedule.blocked_last_tick = false;
    }
    if now < pending.due {
        return;
    }
    if pending.deferred || idle < 2 {
        pending.deferred = true;
        offer(app, e);
    } else {
        begin_pending(app, e);
    }
}

#[tauri::command]
pub fn planned_prompt_state(eng: State<Eng>) -> Value {
    prompt_data(&eng.0.lock().unwrap())
}

#[tauri::command]
pub fn planned_action(
    app: AppHandle,
    eng: State<Eng>,
    id: String,
    occurrence: u64,
    action: String,
) {
    let mut e = eng.0.lock().unwrap();
    let Some(pending) = e.schedule.pending.as_ref() else {
        return;
    };
    if pending.id != id || pending.started != occurrence || !e.schedule.shown {
        return;
    }
    match action.as_str() {
        "start" => begin_pending(&app, &mut e),
        "snooze" | "skip" => {
            if action == "snooze" {
                if !planned_can_snooze(&e, pending) { return; }
                e.day.snoozed += 1;
                e.day.snoozed_secs += 300;
                let p = e.schedule.pending.as_mut().unwrap();
                p.snoozed += 1;
                p.due = now_epoch() + 300;
                p.deferred = true;
            } else {
                e.schedule.pending = None;
            }
            hide_prompt(&app, &mut e);
            save(&app, &e);
        }
        _ => {}
    }
}

#[tauri::command]
pub fn custom_break(app: AppHandle, eng: State<Eng>, minutes: u32, title: String) {
    custom_seconds(&app, &mut eng.0.lock().unwrap(), minutes.clamp(1, 120)*60, title, None);
}

pub fn custom_seconds(app: &AppHandle, e: &mut Engine, seconds: u32, title: String, message: Option<String>) {
    if e.brk.is_some() || e.returning > 0 {
        return;
    }
    let clean: String = title.trim().chars().take(80).collect();
    e.schedule.active = Some(NamedBreak {
        title: if clean.is_empty() {
            "Custom break".into()
        } else {
            clean
        },
        icon: "◷".into(),
        duration: seconds,
        planned: false,
    });
    hide(app, "panel");
    start_break_with_message(app, e, None, message);
}

pub fn finish_named(e: &mut Engine, taken: bool) -> bool {
    let Some(named) = e.schedule.active.take() else {
        return false;
    };
    if taken {
        e.paused_overtime = 0;
        e.debt_nudged_at = 0;
        e.work = 0;
        e.snooze_credit = 0;
        e.unbroken_work = 0;
        wellness::reset_after_break(e);
        if named.planned {
            e.day.planned_taken += 1;
        }
    }
    e.brk = None;
    e.returning = 1;
    e.pending = false;
    e.pending_since = 0;
    e.heads_up = false;
    e.heads_up_until = 0;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn nightly() -> Plan {
        Plan {
            id: "evening".into(),
            title: "Walk".into(),
            icon: "🌙".into(),
            minute: 23 * 60 + 50,
            duration: 1800,
            days: 1 << 6,
            enabled: true,
        }
    }
    #[test]
    fn saturday_plan_continues_across_sunday_midnight() {
        let p = nightly();
        assert_eq!(p.age(6, 23 * 3600 + 55 * 60, 0), Some(300));
        assert_eq!(p.age(0, 10 * 60, 0), Some(1200));
        assert_eq!(p.age(0, 20 * 60, 0), None);
        assert_eq!(p.age(0, 25 * 60, 3000), Some(2100));
        assert_eq!(p.age(1, 5 * 60, 0), None);
        assert!(p.starts_soon(6, 23 * 3600 + 49 * 60));
        let sunday = Plan {
            id: "sunday".into(),
            days: 1,
            minute: 5,
            ..nightly()
        };
        assert!(p.overlaps(&sunday));
        assert!(!p.overlaps(&Plan {
            minute: 20,
            ..sunday
        }));
    }
    #[test]
    fn upcoming_plans_skip_occurrences_taken_early_and_obey_snooze_budgets() {
        let mut e = Engine::default();
        e.s.automation.plans.push(nightly());
        let now = 2000000;
        let second = 23*3600+49*60;
        assert_eq!(next_plan(&e, 6, second, now).unwrap().1, 60);
        e.schedule.seen.insert("evening".into(), now+60);
        assert_eq!(next_plan(&e,6,second,now).unwrap().1, 7*86400+60);
        let p = Pending { id: "evening".into(), started: now, due: now, away: 0, snoozed: 1, credited_until: now, deferred: true };
        e.s.break_snooze_limit=1;
        assert!(!planned_can_snooze(&e,&p));
        e.s.break_snooze_limit=0;
        e.s.daily_snooze_limit=2;
        e.day.snoozed=2;
        assert!(!planned_can_snooze(&e,&p));
        e.day.snoozed=1;
        assert!(planned_can_snooze(&e,&p));
    }
    #[test]
    fn focus_and_exclusions_use_the_actual_executable() {
        let mut a = Automation::default();
        a.focus_apps.push(FocusApp {
            exe: "C:\\Apps\\Editor.EXE".into(),
            fullscreen: true,
            when_open: false,
        });
        a.meeting_exclusions.push("Recorder.EXE".into());
        a.normalize();
        assert!(a.focus_matches(Some("editor.exe"), true));
        assert!(!a.focus_matches(Some("editor.exe"), false));
        assert!(is_excluded("C:#Apps#RECORDER.exe", &a.meeting_exclusions));
        assert!(!is_excluded(
            "C:#Apps#AnotherRecorder.exe",
            &a.meeting_exclusions
        ));
    }
    #[test]
    fn ending_a_named_break_restores_the_interval_without_skip_debt() {
        let mut engine = Engine::default();
        engine.work = 125;
        engine.schedule.active = Some(NamedBreak {
            title: "Walk".into(),
            icon: String::new(),
            duration: 180,
            planned: true,
        });
        engine.brk = Some(Brk {
            long: false,
            dur: 180,
            t: 3,
        });
        assert!(engine.skippable());
        assert!(finish_named(&mut engine, false));
        assert_eq!(engine.work, 125);
        assert_eq!(engine.debt, 0);
        assert_eq!(engine.day.skipped, 0);
    }
}
