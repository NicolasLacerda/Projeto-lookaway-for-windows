use super::*;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Snapshot {
    status: &'static str,
    events: Vec<(u64, u64, bool)>,
    sampled: u64,
}

impl Snapshot {
    fn from_output(raw: &str, sampled: u64) -> Option<Self> {
        let mut lines = raw.lines();
        if lines.next()?.trim() != "ready" {
            return None;
        }
        let events = lines
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                let start = fields.next()?.parse().ok()?;
                let end = fields.next()?.parse().ok()?;
                let all_day = match fields.next()? {
                    "0" => false,
                    "1" => true,
                    _ => return None,
                };
                (end > start).then_some((start, end, all_day))
            })
            .collect();
        Some(Self {
            status: "connected",
            events,
            sampled,
        })
    }

    fn busy(&self, now: u64, all_day: bool) -> bool {
        now.saturating_sub(self.sampled) <= 90
            && self
                .events
                .iter()
                .any(|&(start, end, full_day)| (all_day || !full_day) && start <= now && now < end)
    }
}

fn read(mode: &str, folders: &Option<Vec<String>>, accepted: bool) -> Result<String, &'static str> {
    let system = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into());
    let exe = system.join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let child = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("outlook-busy.ps1"),
        ])
        .env("GAZEOFF_CALENDAR_MODE", mode)
        .env("GAZEOFF_CALENDAR_IDS", serde_json::to_string(folders).unwrap_or_default())
        .env("GAZEOFF_CALENDAR_ACCEPTED", if accepted { "1" } else { "0" })
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Err("unavailable");
    };
    let began = Instant::now();
    // Drain the pipe independently so even an unusually busy calendar can finish.
    let mut stdout = child.stdout.take().unwrap();
    let output = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).ok()?;
        Some(text)
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if began.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(100))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let data = output.join().ok().flatten().unwrap_or_default();
    match status.and_then(|s| s.code()) {
        Some(0) => Ok(data),
        Some(2) => Err("closed"),
        _ => Err("unavailable"),
    }
}

#[derive(Clone, Default)]
pub struct Calendar(Arc<Mutex<Snapshot>>);

impl Calendar {
    pub fn start(app: &AppHandle, engine: Arc<Mutex<Engine>>) -> Self {
        let calendar = Self::default();
        let sensor = calendar.clone();
        app.manage(calendar.clone());
        std::thread::spawn(move || {
            let mut last = None;
            let mut previous = None;
            loop {
                let (enabled, folders, accepted) = {
                    let e = engine.lock().unwrap();
                    let a = &e.s.automation;
                    (a.outlook_calendar, a.outlook_folders.clone(), a.outlook_accepted_only)
                };
                let changed = previous.as_ref() != Some(&(folders.clone(), accepted));
                if !enabled {
                    if last.take().is_some() {
                        *sensor.0.lock().unwrap() = Snapshot::default();
                    }
                } else if changed || last.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(45)) {
                    last = Some(Instant::now());
                    let sample = read("busy", &folders, accepted).and_then(|raw| Snapshot::from_output(&raw, now_epoch()).ok_or("unavailable"))
                        .unwrap_or_else(|status| Snapshot { status, ..Default::default() });
                    previous = Some((folders, accepted));
                    *sensor.0.lock().unwrap() = sample;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        calendar
    }

    pub fn busy(&self, now: u64, all_day: bool) -> bool {
        self.0.lock().unwrap().busy(now, all_day)
    }
}

#[tauri::command]
pub async fn outlook_folders() -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let result = read("folders", &None, false).map_err(|status| if status == "closed" { "Open classic Outlook to choose calendars." } else { "Outlook could not list your calendars." })?;
        serde_json::from_str(&result).map_err(|_| "Outlook returned an invalid calendar list.".into())
    }).await.map_err(|err| err.to_string())?
}

#[tauri::command]
pub fn outlook_status(calendar: State<Calendar>) -> String {
    calendar.0.lock().unwrap().status.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_windows_are_half_open_and_stale_data_expires() {
        let data = Snapshot::from_output("ready\r\n100 180 0\r\n100 7200 1\r\n", 100).unwrap();
        assert!(!data.busy(99, false));
        assert!(data.busy(100, false));
        assert!(!data.busy(180, false));
        assert!(data.busy(185, true));
        assert!(!data.busy(200, true));
        assert!(Snapshot::from_output("unexpected", 100).is_none());
    }
}
