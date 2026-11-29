use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Timing {
    pub advance_visible: u32,
    pub advance_position: String,
    pub advance_skip: bool,
    pub advance_skip_limit: u32,
    pub long_enabled: bool,
    pub cooldown: u32,
    pub idle_return_alert: bool,
    pub overtime: bool,
    pub overtime_while_paused: bool,
    pub microphone: bool,
    pub camera: bool,
    pub smart_alerts: Vec<String>,
    pub ignored_mics: Vec<String>,
    pub office_enabled: bool,
    pub office_by_day: bool,
    pub office_periods: Option<[[u32; 2]; 7]>,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            advance_visible: 10,
            advance_position: "top_center".into(),
            advance_skip: false,
            advance_skip_limit: 0,
            long_enabled: true,
            cooldown: 60,
            idle_return_alert: true,
            overtime: true,
            overtime_while_paused: false,
            microphone: true,
            camera: true,
            ignored_mics: Vec::new(),
            smart_alerts: Vec::new(),
            office_enabled: true,
            office_by_day: false,
            office_periods: None,
        }
    }
}

impl Timing {
    pub fn normalize(&mut self) {
        self.advance_visible = self.advance_visible.clamp(1, 300);
        self.advance_skip_limit = self.advance_skip_limit.min(99);
        self.cooldown = self.cooldown.min(900);
        if !matches!(
            self.advance_position.as_str(),
            "top_left" | "top_center" | "top_right"
        ) {
            self.advance_position = "top_center".into();
        }
        if let Some(periods) = &mut self.office_periods {
            for [start, end] in periods {
                *start = (*start).min(1439);
                *end = (*end).min(1440);
            }
        }
    }

    pub fn office_active(&self, days: u8, start: u32, end: u32, day: u8, second: u32) -> bool {
        if !self.office_enabled {
            return true;
        }
        let Some(periods) = self.office_periods else {
            return super::office_time(days, start, end, day, second / 3600);
        };
        let current = usize::from(day % 7);
        let prev = (current + 6) % 7;
        let minute = second / 60;
        let [start, end] = periods[current];
        let [last_start, last_end] = periods[prev];
        let today = days & (1 << current) != 0
            && (start == end
                || if start < end {
                    (start..end).contains(&minute)
                } else {
                    minute >= start
                });
        today || (days & (1 << prev) != 0 && last_start > last_end && minute < last_end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_and_per_day_schedules_keep_minute_precision_across_midnight() {
        let mut t = Timing::default();
        let mut periods = [[9 * 60, 17 * 60]; 7];
        periods[6] = [23 * 60 + 5, 2 * 60 + 7];
        t.office_periods = Some(periods);
        assert!(!t.office_active(64, 0, 24, 6, 23 * 3600 + 299));
        assert!(t.office_active(64, 0, 24, 6, 23 * 3600 + 300));
        assert!(t.office_active(64, 0, 24, 0, 2 * 3600 + 419));
        assert!(!t.office_active(64, 0, 24, 0, 2 * 3600 + 420));
        t.office_enabled = false;
        assert!(t.office_active(64, 0, 24, 3, 0));
    }
}
