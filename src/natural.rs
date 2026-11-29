use super::*;

#[derive(Default)]
pub struct State {
    away: u32,
    dark: bool,
    pub decision: Option<Decision>,
}

pub struct Decision {
    restarted: bool,
    away: u32,
    expires: u64,
    baseline: Baseline,
}

struct Baseline {
    screen: u32,
    focus_sessions: Option<Vec<u32>>,
    work: u32,
    snooze_credit: u32,
    unbroken: u32,
    debt: u32,
    cycle_snoozes: u32,
    milestone: u32,
    paused_overtime: u32,
    blink: u32,
    posture: u32,
    custom: std::collections::HashMap<String, u32>,
    sessions: Vec<(u32, bool)>,
    taken: u32,
    natural_taken: u32,
    break_secs: u32,
    natural_secs: u32,
}

impl State {
    pub fn snapshot(&self, now: u64) -> Option<Value> {
        self.decision.as_ref().filter(|d| now < d.expires).map(|d| {
            json!({
                "restarted": d.restarted, "away_secs": d.away, "expires_at": d.expires
            })
        })
    }
}

impl Baseline {
    fn capture(e: &Engine) -> Self {
        Self {
            screen: e.day.screen_secs,
            focus_sessions: e.day.focus_session_secs.clone(),
            work: e.work,
            snooze_credit: e.snooze_credit,
            unbroken: e.unbroken_work,
            debt: e.debt,
            cycle_snoozes: e.cycle_snoozes,
            milestone: e.debt_nudged_at,
            paused_overtime: e.paused_overtime,
            blink: e.blink_t,
            posture: e.post_t,
            custom: e.wellness.elapsed.clone(),
            sessions: e.day.sessions.clone(),
            taken: e.day.taken,
            natural_taken: e.day.natural_taken,
            break_secs: e.day.break_secs,
            natural_secs: e.day.natural_secs,
        }
    }

    fn apply(&self, e: &mut Engine, away: u32, restart: bool) {
        let elapsed = e.day.screen_secs.saturating_sub(self.screen);
        e.work = self.work;
        e.snooze_credit = self.snooze_credit;
        e.unbroken_work = self.unbroken;
        e.debt = self.debt;
        e.cycle_snoozes = self.cycle_snoozes;
        e.debt_nudged_at = self.milestone;
        e.paused_overtime = self.paused_overtime;
        e.day.sessions.clone_from(&self.sessions);
        e.day.taken = self.taken;
        e.day.natural_taken = self.natural_taken;
        e.day.break_secs = self.break_secs;
        e.day.natural_secs = self.natural_secs;
        e.pending = false;
        e.heads_up = false;
        e.heads_up_until = 0;
        e.warned = false;
        e.pending_since = 0;
        e.blink_t = self.blink;
        e.post_t = self.posture;
        e.wellness.elapsed.clone_from(&self.custom);
        if restart {
            complete_away_break(e, away);
        }
        e.work = e
            .work
            .saturating_add(elapsed.saturating_sub(e.snooze_credit));
        e.snooze_credit = e.snooze_credit.saturating_sub(elapsed);
        e.unbroken_work = e.unbroken_work.saturating_add(elapsed);
        e.day.focus_session_secs.clone_from(&self.focus_sessions);
        if elapsed > 0 {
            if let Some(entries) = &mut e.day.focus_session_secs {
                if restart || self.unbroken == 0 || entries.is_empty() {
                    entries.push(elapsed);
                } else if let Some(last) = entries.last_mut() {
                    *last = e.unbroken_work;
                }
            }
        }
        if e.s.blink {
            e.blink_t = e.blink_t.saturating_add(elapsed);
        }
        if e.s.posture {
            e.post_t = e.post_t.saturating_add(elapsed);
        }
        for r in &e.s.wellness.custom {
            if r.enabled {
                let value = e.wellness.elapsed.entry(r.id.clone()).or_default();
                *value = value.saturating_add(elapsed);
            }
        }
        e.afk_ready = false;
    }
}

pub fn observe(
    e: &mut Engine,
    now: u64,
    idle: u64,
    dark_secs: u64,
    dark: bool,
    excluded: bool,
) -> bool {
    if e.natural
        .decision
        .as_ref()
        .is_some_and(|d| now >= d.expires)
    {
        e.natural.decision = None;
    }
    if excluded || e.brk.is_some() || e.unbroken_work < 60 {
        e.natural.away = 0;
        e.natural.dark = false;
        return false;
    }
    let length = idle.max(dark_secs).min(u64::from(u32::MAX)) as u32;
    if length >= e.s.idle_pause.max(15) {
        e.natural.away = e.natural.away.max(length);
        e.natural.dark |= dark || dark_secs >= u64::from(e.s.idle_pause);
    }
    if dark || idle >= u64::from(e.s.idle_pause.max(15)) {
        return false;
    }
    let away = std::mem::take(&mut e.natural.away);
    let screen_was_off = std::mem::take(&mut e.natural.dark);
    if !afk_should_arm(u64::from(away), e.s.idle_reset) {
        return false;
    }
    let restarted = screen_was_off || away >= e.s.idle_reset.saturating_mul(2);
    let baseline = Baseline::capture(e);
    if restarted {
        baseline.apply(e, away, true);
    }
    e.natural.decision = Some(Decision {
        restarted,
        away,
        expires: now + 180,
        baseline,
    });
    true
}

fn flip(e: &mut Engine, now: u64) -> bool {
    let Some(mut d) = e.natural.decision.take() else {
        return false;
    };
    if d.expires <= now || e.brk.is_some() {
        return false;
    }
    d.restarted = !d.restarted;
    d.baseline.apply(e, d.away, d.restarted);
    e.natural.decision = Some(d);
    true
}

#[tauri::command]
pub fn flip_natural_break(app: AppHandle, eng: tauri::State<Eng>) {
    let mut e = eng.0.lock().unwrap();
    if flip(&mut e, now_epoch()) {
        hide(&app, "nudge");
        hide(&app, "afk_prompt");
        save(&app, &e);
        let _ = app.emit("snap", e.snap(now_epoch()));
    }
}

pub fn notify(app: &AppHandle, e: &Engine, preview: bool) {
    let Some(w) = app.get_webview_window("afk_prompt") else {
        return;
    };
    let data = if preview {
        json!({"away_secs": 300, "restarted": true})
    } else {
        let Some(view) = e.natural.snapshot(now_epoch()) else {
            return;
        };
        view
    };
    place_afk_prompt(app, e.s.alert_position.as_str());
    let _ = w.emit("natural-return", json!({"decision": data, "theme": crate::appearance::resolved(&e.s.app_theme), "preview": preview}));
    let _ = w.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classification_can_be_reversed_without_losing_work_or_duplicating_stats() {
        let mut e = Engine {
            work: 180,
            unbroken_work: 180,
            ..Default::default()
        };
        assert!(!observe(&mut e, 100, 320, 0, false, false));
        assert!(observe(&mut e, 101, 0, 0, false, false));
        assert!(!e.natural.decision.as_ref().unwrap().restarted);
        e.day.screen_secs += 9;
        assert!(flip(&mut e, 110));
        assert_eq!((e.unbroken_work, e.work, e.day.natural_taken), (9, 9, 1));
        assert!(flip(&mut e, 111));
        assert_eq!(
            (e.unbroken_work, e.work, e.day.natural_taken),
            (189, 189, 0)
        );
        assert_eq!(e.day.sessions.len(), 0);
        assert!(!flip(&mut e, 281));
        assert!(observe(&mut e, 400, 0, 320, false, false));
        assert!(e.natural.decision.as_ref().unwrap().restarted);
        assert_eq!(e.day.natural_taken, 1);
    }
}
