use super::*;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use windows_sys::Win32::Foundation::{
    GetLastError, LocalFree, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    CallNamedPipeW, ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW,
    PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
};

const HELP: &str = "GazeOff.exe --status | --stats [YYYY-MM-DD] | --restart | --break | --short-break | --long-break | --break-seconds SECONDS [MESSAGE] | --custom-break MINUTES [TITLE] | --snooze 1|5|15 | --postpone-seconds SECONDS | --skip | --pause [MINUTES] | --pause-seconds SECONDS | --stop | --resume | --start | --settings";

#[derive(Debug, Serialize, Deserialize)]
enum Action {
    Status,
    Stats,
    DailyStats(String),
    Restart,
    CustomSeconds(u32, String),
    PostponeSeconds(u32),
    PauseSeconds(u32),
    Break,
    Regular(bool),
    Custom(u32, String),
    Snooze(u32),
    Skip,
    Pause(Option<u32>),
    Resume,
    Settings,
}

fn valid_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes
            .iter()
            .enumerate()
            .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
    {
        return false;
    }
    let n = |a, b| s[a..b].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    let max = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && (1..=max).contains(&day)
}

fn parse(args: &[String]) -> Result<Action, String> {
    let strings: Vec<_> = args.iter().map(String::as_str).collect();
    let number = |s: &str, max: u32| {
        s.parse::<u32>()
            .ok()
            .filter(|value| (1..=max).contains(value))
            .ok_or_else(|| format!("Choose a number of minutes from 1 to {max}."))
    };
    match strings.as_slice() {
        ["--status"] => Ok(Action::Status),
        ["--stats"] => Ok(Action::Stats),
        ["--stats", date] if valid_date(date) => Ok(Action::DailyStats((*date).into())),
        ["--restart"] => Ok(Action::Restart),
        ["--pause-seconds", n] => Ok(Action::PauseSeconds(number(n, i32::MAX as u32)?)),
        ["--postpone-seconds", n] => Ok(Action::PostponeSeconds(number(n, i32::MAX as u32)?)),
        ["--break-seconds", n, message @ ..] if message.join(" ").chars().count() <= 256 => Ok(
            Action::CustomSeconds(number(n, i32::MAX as u32)?, message.join(" ")),
        ),
        ["--break"] => Ok(Action::Break),
        ["--short-break"] => Ok(Action::Regular(false)),
        ["--long-break"] => Ok(Action::Regular(true)),
        ["--skip"] => Ok(Action::Skip),
        ["--settings"] => Ok(Action::Settings),
        ["--start"] | ["--resume"] => Ok(Action::Resume),
        ["--stop"] => Ok(Action::Pause(None)),
        ["--pause"] => Ok(Action::Pause(Some(60))),
        ["--pause", minutes] => Ok(Action::Pause(Some(number(minutes, 1440)?))),
        ["--snooze", minutes @ ("1" | "5" | "15")] => Ok(Action::Snooze(number(minutes, 15)?)),
        ["--custom-break", minutes, title @ ..] if title.join(" ").chars().count() <= 80 => {
            Ok(Action::Custom(number(minutes, 120)?, title.join(" ")))
        }
        _ => Err(HELP.into()),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn pipe_name() -> Vec<u16> {
    // One control endpoint per Windows profile and interactive login session.
    let profile = std::env::var_os("APPDATA")
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let id = profile.bytes().fold(0xcbf29ce484222325u64, |v, b| {
        (v ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    let mut session = 0;
    unsafe {
        windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(
            std::process::id(),
            &mut session,
        );
    }
    wide(&format!(r"\\.\pipe\GazeOff-{session}-{id:016x}"))
}

fn create(name: &[u16]) -> io::Result<File> {
    // Owner Rights restricts both directions to the owner. Reject remote SMB clients.
    let descriptor = wide("D:P(A;;GA;;;OW)");
    let mut descriptor_ptr = std::ptr::null_mut();
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            descriptor.as_ptr(),
            1,
            &mut descriptor_ptr,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor_ptr,
            bInheritHandle: 0,
        };
        let handle = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            4096,
            5000,
            &attributes,
        );
        let error = io::Error::last_os_error();
        LocalFree(descriptor_ptr);
        if handle == INVALID_HANDLE_VALUE {
            Err(error)
        } else {
            Ok(File::from_raw_handle(handle))
        }
    }
}

fn send(name: &[u16], action: &Action) -> Result<Value, String> {
    let request = serde_json::to_vec(action).map_err(|e| e.to_string())?;
    // Stats can include a day of per-app and per-website entries. The persisted store is limited to 16 MiB.
    let capacity = if matches!(action, Action::Stats | Action::DailyStats(_)) { 17 * 1024 * 1024 } else { 65536 };
    let mut response = vec![0u8; capacity];
    let mut received = 0;
    let success = unsafe {
        CallNamedPipeW(
            name.as_ptr(),
            request.as_ptr().cast(),
            request.len() as u32,
            response.as_mut_ptr().cast(),
            response.len() as u32,
            &mut received,
            5000,
        )
    };
    if success == 0 {
        return Err(format!(
            "Cannot reach the running GazeOff app ({})",
            io::Error::last_os_error()
        ));
    }
    let body: Value =
        serde_json::from_slice(&response[..received as usize]).map_err(|e| e.to_string())?;
    if let Some(error) = body["error"].as_str() {
        return Err(error.into());
    }
    Ok(body)
}

pub fn bootstrap() -> Option<File> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = pipe_name();
    if args.is_empty() {
        return match create(&name) {
            Ok(pipe) => Some(pipe),
            Err(_) => {
                if let Err(e) = send(&name, &Action::Settings) {
                    eprintln!("{e}");
                }
                None
            }
        };
    }
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
    if args.len() == 1 && args[0] == "--help" {
        println!("{HELP}");
        return None;
    }
    let result = parse(&args).and_then(|action| {
        if args[0] == "--start"
            && unsafe { WaitNamedPipeW(name.as_ptr(), 1) } == 0
            && io::Error::last_os_error().kind() == io::ErrorKind::NotFound
        {
            Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            for _ in 0..100 {
                if unsafe { WaitNamedPipeW(name.as_ptr(), 50) } != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        send(&name, &action)
    });
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
    None
}

fn handle(app: &AppHandle, action: Action) -> Result<Value, String> {
    let state = app.state::<Eng>();
    match action {
        Action::Status => {
            let e = state.0.lock().unwrap();
            let (next, plan) = automation::next_display(&e, now_epoch());
            return Ok(
                json!({"next_in":next,"next_planned_name":plan,"paused":e.paused_until>now_epoch()||e.smart_paused||e.schedule_paused,
                "reason":e.pause_reason,"break_remaining":e.brk.as_ref().map(|b|b.dur.saturating_sub(b.t))}),
            );
        }
        Action::Stats => return Ok(get_stats(state, None)),
        Action::DailyStats(date) if valid_date(&date) => {
            let report = get_stats(state, Some(HISTORY_DAYS));
            return Ok(report["days"]
                .as_array()
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| row["date"].as_str() == Some(date.as_str()))
                })
                .cloned()
                .unwrap_or(Value::Null));
        }
        Action::Restart => {
            let mut e = state.0.lock().unwrap();
            if e.brk.is_none() && e.paused_until != u64::MAX {
                e.work = 0;
                e.snooze_credit = 0;
                e.cycle_snoozes = 0;
                e.shorts = 0;
                e.debt = 0;
                e.pending = false;
                e.pending_since = 0;
                e.warned = false;
                e.heads_up = false;
                e.heads_up_until = 0;
                e.natural = natural::State::default();
                e.cooldown_until = 0;
                e.blink_t = 0;
                e.post_t = 0;
                e.wellness.elapsed.clear();
                e.timed_nudge = None;
                hide(app, "advance");
                hide(app, "nudge");
                save(app, &e);
                let _ = app.emit("snap", e.snap(now_epoch()));
            }
        }
        Action::PauseSeconds(secs) if (1..=i32::MAX as u32).contains(&secs) => {
            set_manual_pause(
                app,
                &mut state.0.lock().unwrap(),
                now_epoch() + u64::from(secs),
            );
        }
        Action::PostponeSeconds(secs) if (1..=i32::MAX as u32).contains(&secs) => {
            if !state.0.lock().unwrap().can_snooze() {
                return Err("Snooze unavailable for this break.".into());
            }
            postpone_for(app.clone(), state, secs);
        }
        Action::CustomSeconds(secs, message)
            if (1..=i32::MAX as u32).contains(&secs) && message.chars().count() <= 256 =>
        {
            let mut e = state.0.lock().unwrap();
            if e.brk.is_some() || e.returning > 0 {
                return Err("A break is already running or finishing.".into());
            }
            let message = message.trim();
            automation::custom_seconds(
                app,
                &mut e,
                secs,
                String::new(),
                (!message.is_empty()).then(|| message.to_owned()),
            );
        }
        Action::Break => break_now(app.clone(), state),
        Action::Regular(long) => {
            let mut e = state.0.lock().unwrap();
            if e.brk.is_some() {
                return Err("A break is already running.".into());
            }
            e.paused_until = 0;
            start_break_kind(app, &mut e, Some(long));
        }
        Action::Settings => open_settings(app.clone()),
        Action::Skip => {
            {
                let e = state.0.lock().unwrap();
                if (e.brk.is_none() && !e.can_advance_skip())
                    || e.brk
                        .as_ref()
                        .is_some_and(|b| b.t < b.dur && !e.skippable())
                {
                    return Err("This break cannot be skipped yet.".into());
                }
            }
            skip_break(app.clone(), state);
        }
        Action::Custom(min, title) if (1..=120).contains(&min) && title.chars().count() <= 80 => {
            if state.0.lock().unwrap().brk.is_some() {
                return Err("A break is already running.".into());
            }
            automation::custom_break(app.clone(), state, min, title)
        }
        Action::Snooze(min @ (1 | 5 | 15)) => {
            if !state.0.lock().unwrap().can_snooze() {
                return Err("Snooze unavailable for this break.".into());
            }
            delay_break(app.clone(), state, min * 60);
        }
        Action::Pause(duration) if duration.is_none_or(|v| (1..=1440).contains(&v)) => {
            let mut e = state.0.lock().unwrap();
            let until = duration.map_or(u64::MAX, |m| now_epoch() + u64::from(m) * 60);
            set_manual_pause(app, &mut e, until);
        }
        Action::Resume => {
            let mut e = state.0.lock().unwrap();
            if e.paused_until > now_epoch() {
                set_manual_pause(app, &mut e, 0);
            }
        }
        _ => return Err("Unsupported control arguments.".into()),
    }
    Ok(json!({"ok":true}))
}

pub fn serve(app: &AppHandle, mut pipe: File) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut message = [0u8; 4096];
        loop {
            let connected = unsafe {
                ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) != 0
                    || GetLastError() == ERROR_PIPE_CONNECTED
            };
            if connected {
                if let Ok(n) = pipe.read(&mut message) {
                    let result = serde_json::from_slice(&message[..n])
                        .map_err(|e| e.to_string())
                        .and_then(|action| handle_control(&handle, action));
                    let body = result.unwrap_or_else(|e| json!({"error":e}));
                    if pipe.write_all(body.to_string().as_bytes()).is_ok() {
                        unsafe {
                            FlushFileBuffers(pipe.as_raw_handle());
                        }
                    }
                }
            }
            unsafe {
                DisconnectNamedPipe(pipe.as_raw_handle());
            }
        }
    });
}

// Execute UI commands on the application's event loop.
fn handle_control(app: &AppHandle, action: Action) -> Result<Value, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let h = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(handle(&h, action));
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(8))
        .map_err(|_| "Control action timed out.".to_string())?
}

pub fn task_path(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() {
        return Ok(String::new());
    }
    if name.len() > 260
        || name.ends_with('\\')
        || name.chars().any(|c| c.is_control() || c == '"' || c == '/')
    {
        return Err("Enter an existing Task Scheduler task path.".into());
    }
    Ok(format!("\\{}", name.trim_start_matches('\\')))
}

fn task_command(operation: &str, name: &str) -> Command {
    let system = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into());
    let mut cmd = Command::new(system.join("System32/schtasks.exe"));
    cmd.creation_flags(0x08000000)
        .args([operation, "/TN", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

pub fn fire_task(task: &str) {
    if let Ok(name) = task_path(task) {
        if name.is_empty() {
            return;
        }
        static QUEUE: OnceLock<std::sync::mpsc::Sender<String>> = OnceLock::new();
        let sender = QUEUE.get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            std::thread::spawn(move || {
                for selected in rx {
                    let _ = task_command("/Run", &selected).status();
                }
            });
            tx
        });
        let _ = sender.send(name);
    }
}

#[tauri::command]
pub async fn assign_break_task(
    app: AppHandle,
    when: String,
    task: String,
) -> Result<String, String> {
    if !matches!(when.as_str(), "start" | "end") {
        return Err("Unknown break event.".into());
    }
    let name = task_path(&task)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !name.is_empty()
            && !task_command("/Query", &name)
                .status()
                .is_ok_and(|s| s.success())
        {
            return Err("Windows could not find an accessible task with this name.".into());
        }
        let state = app.state::<Eng>();
        let mut e = state.0.lock().unwrap();
        if when == "start" {
            e.s.automation.task_start = name.clone();
        } else {
            e.s.automation.task_end = name.clone();
        }
        save(&app, &e);
        Ok(name)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_client_can_reach_the_owner_restricted_local_pipe() {
        let name = wide(&format!(r"\\.\pipe\GazeOff-test-{}", std::process::id()));
        let mut pipe = create(&name).unwrap();
        assert!(create(&name).is_err());
        let worker = std::thread::spawn(move || {
            let ready = unsafe {
                ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) != 0
                    || GetLastError() == ERROR_PIPE_CONNECTED
            };
            assert!(ready);
            let mut buf = [0u8; 128];
            let n = pipe.read(&mut buf).unwrap();
            assert!(matches!(
                serde_json::from_slice(&buf[..n]),
                Ok(Action::Status)
            ));
            pipe.write_all(br#"{"ok":true}"#).unwrap();
            unsafe {
                FlushFileBuffers(pipe.as_raw_handle());
            }
        });
        assert_eq!(send(&name, &Action::Status).unwrap(), json!({"ok":true}));
        worker.join().unwrap();
    }
    #[test]
    fn controls_only_accept_known_actions_and_bounds() {
        let parse_str =
            |s: &str| parse(&s.split_whitespace().map(str::to_string).collect::<Vec<_>>());
        assert!(matches!(
            parse_str("--custom-break 6 Walk"),
            Ok(Action::Custom(6, _))
        ));
        assert!(parse_str("--stats 2024-02-29").is_ok());
        assert!(parse_str("--stats 2100-02-29").is_err());
        assert!(parse_str("--stats 2026-11-31").is_err());
        assert!(parse_str("--pause-seconds 1").is_ok());
        assert!(parse_str("--postpone-seconds 0").is_err());
        assert!(parse_str("--snooze 7").is_err());
        assert!(parse_str("--stop 1").is_err());
        assert!(parse_str("--custom-break 121").is_err());
        assert_eq!(task_path("Health\\Stretch").unwrap(), r"\Health\Stretch");
        assert!(task_path("/Create /TN x").is_err());
    }
}
