use super::*;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Media::MediaPlaybackType;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

struct Session {
    source: String,
    playing: bool,
    kind: MediaPlaybackType,
}

fn contains_executable(source: &str, executable: &str) -> bool {
    let exe = executable.trim_end_matches(".exe");
    let alias = match exe {
        "video.ui" | "mediaplayer" => "zunevideo",
        "msedge" => "microsoftedge",
        _ => exe,
    };
    source
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|s| s == exe || s == alias)
        || source == executable
}

fn read(manager: &SessionManager) -> windows::core::Result<Vec<Session>> {
    let sessions = manager.GetSessions()?;
    let mut result = Vec::new();
    for i in 0..sessions.Size()? {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        if let (Ok(id), Ok(info)) = (session.SourceAppUserModelId(), session.GetPlaybackInfo()) {
            let Ok(status) = info.PlaybackStatus() else {
                continue;
            };
            result.push(Session {
                source: id.to_string().to_lowercase(),
                playing: status == PlaybackStatus::Playing,
                kind: info
                    .PlaybackType()
                    .and_then(|v| v.Value())
                    .unwrap_or(MediaPlaybackType::Unknown),
            });
        }
    }
    Ok(result)
}

pub struct Sessions(Arc<Mutex<Vec<Session>>>);
impl Sessions {
    pub fn start(engine: Arc<Mutex<Engine>>) -> Self {
        let snapshot = Arc::new(Mutex::new(Vec::new()));
        let output = snapshot.clone();
        std::thread::spawn(move || {
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                return;
            }
            let mut manager = None;
            let mut last_attempt = None;
            loop {
                if engine.lock().unwrap().s.smart_video {
                    let now = std::time::Instant::now();
                    if manager.is_none()
                        && last_attempt.is_none_or(|t: std::time::Instant| {
                            now.duration_since(t).as_secs() >= 60
                        })
                    {
                        last_attempt = Some(now);
                        manager = SessionManager::RequestAsync().and_then(|op| op.get()).ok();
                    }
                    if let Some(service) = &manager {
                        match read(service) {
                            Ok(sessions) => *output.lock().unwrap() = sessions,
                            Err(_) => {
                                manager = None;
                                output.lock().unwrap().clear();
                            }
                        }
                    }
                } else {
                    output.lock().unwrap().clear();
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
        Self(snapshot)
    }

    pub fn video_active(&self, front: Option<&str>, background: bool, fallback: bool, ignored: &[String]) -> bool {
        let sessions = self.0.lock().unwrap();
        let mut matched = false;
        for session in sessions.iter() {
            if ignored.iter().any(|exe| contains_executable(&session.source, exe)) { continue; }
            let frontmost = front.is_some_and(|exe| contains_executable(&session.source, exe));
            matched |= frontmost;
            if !session.playing || (!frontmost && !background) {
                continue;
            }
            if session.kind == MediaPlaybackType::Video {
                return true;
            }
            if session.kind == MediaPlaybackType::Unknown && frontmost && fallback {
                return true;
            }
        }
        fallback && !matched && !front.is_some_and(|exe| automation::is_excluded(exe, ignored))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_sessions_respect_visibility_and_playback() {
        let s = Sessions(Arc::new(Mutex::new(vec![Session {
            source: "microsoft.microsoftedge_8abc!mse".into(),
            playing: true,
            kind: MediaPlaybackType::Video,
        }])));
        assert!(s.video_active(Some("msedge.exe"), false, false, &[]));
        assert!(!s.video_active(Some("notepad.exe"), false, false, &[]));
        assert!(s.video_active(Some("notepad.exe"), true, false, &[]));
        assert!(!s.video_active(Some("notepad.exe"), true, false, &["msedge.exe".into()]));
        s.0.lock().unwrap()[0].playing = false;
        assert!(!s.video_active(Some("msedge.exe"), true, true, &[]));
    }
}
