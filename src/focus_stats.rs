use super::Day;

impl Day {
    fn previous_focus_sessions(&self) -> Vec<u32> {
        // Older files stored a rounded timeline. A skipped break left the same
        // focus session running, so only its eventual completion belongs here.
        self.sessions.iter().filter(|(_, ended)| *ended)
            .map(|(minutes, _)| minutes.saturating_mul(60)).collect()
    }

    pub(super) fn record_focus_second(&mut self, current: u32) {
        if self.focus_session_secs.is_none() {
            self.focus_session_secs = Some(self.previous_focus_sessions());
        }
        let sessions = self.focus_session_secs.as_mut().unwrap();
        if current > 1 {
            if let Some(last) = sessions.last_mut() { *last = current; return; }
        }
        sessions.push(current);
    }
}

pub(super) struct Metrics {
    pub longest: u32,
    pub median: u32,
    pub weighted_p90: u32,
    pub discipline: f64,
    pub adherence: f64,
}

pub(super) fn pacing_points(weighted_p90: u32, longest: u32) -> f64 {
    let over_p90 = (f64::from(weighted_p90) - 2_700.0).clamp(0.0, 6_300.0);
    let over_longest = (f64::from(longest) - 7_200.0).clamp(0.0, 5_400.0);
    (60.0 * (1.0 - over_p90 / 6_300.0) - 8.0 * over_longest / 5_400.0).max(0.0)
}

pub(super) fn metrics(day: &Day, current: u32) -> Metrics {
    let mut sessions = day.focus_session_secs.clone().unwrap_or_else(|| {
        let mut durations = day.previous_focus_sessions();
        if current > 0 { durations.push(current); }
        durations
    });
    sessions.sort_unstable();
    let middle = sessions.len()/2;
    let median = match sessions.get(middle) {
        None => 0,
        Some(&m) if sessions.len() % 2 == 0 => sessions[middle-1].midpoint(m),
        Some(&m) => m,
    };
    let longest = day.longest.max(current).max(*sessions.last().unwrap_or(&0));
    let eligible = sessions.iter().copied().filter(|&s| s >= 600).map(|s| s.min(14_400));
    let total: u64 = eligible.clone().map(u64::from).sum();
    let mut running = 0_u64;
    let weighted_p90 = eligible.into_iter().find(|&s| {
        running += u64::from(s);
        running * 10 >= total * 9
    }).unwrap_or(0);
    Metrics {
        median, longest, weighted_p90, discipline: pacing_points(weighted_p90, longest),
        adherence: (40.0 - 4.0 * f64::from(day.skipped)).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacing_breakpoints_and_weighted_sessions() {
        for (p90, longest, points) in [(2700,7200,60.0),(5850,9900,26.0),(9000,12600,0.0),(600,12600,52.0)] {
            assert_eq!(pacing_points(p90,longest),points);
        }
        let mut day=Day { skipped: 4, focus_session_secs: Some(vec![30,600,600,600,20_000]), ..Default::default() };
        let m=metrics(&day,0);
        assert_eq!((m.weighted_p90,m.longest,m.median,m.adherence),(14_400,20_000,600,24.0));
        day.skipped=20;
        assert_eq!(metrics(&day,0).adherence,0.0);
    }

    #[test]
    fn old_minute_sessions_and_live_seconds_remain_distinct() {
        let mut day=Day { sessions: vec![(14,false),(16,true)], ..Default::default() };
        day.record_focus_second(1);
        day.record_focus_second(2);
        day.record_focus_second(1);
        assert_eq!(day.focus_session_secs.unwrap(),vec![960,2,1]);
    }
}
