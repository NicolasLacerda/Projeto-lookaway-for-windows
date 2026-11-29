use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};
use tauri::{AppHandle, Manager};

const MAX_BYTES: usize = 8 * 1024 * 1024;
static NEXT_WRITE: AtomicU64 = AtomicU64::new(0);
const PAIRS: &[&str] = &["original", "bell", "bubbles", "flute", "harp", "piano", "twinkle", "whoosh"];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    start: String,
    end: String,
}

impl Preferences {
    pub fn normalize(&mut self) {
        for sound in [&mut self.start, &mut self.end] {
            if sound != "custom" && !PAIRS.contains(&sound.as_str()) { sound.clear(); }
        }
    }

    pub fn cue(&self, start: bool, pair: &str) -> String {
        let (selection, slot) = if start { (&self.start, "start") } else { (&self.end, "end") };
        if selection == "custom" { return format!("custom:{slot}"); }
        let pair = if selection.is_empty() { pair } else { selection };
        format!("{pair}-{slot}.mp3")
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Sample {
    name: String,
    mime: String,
    data: String,
}

fn location(app: &AppHandle, slot: &str) -> Result<PathBuf, String> {
    if !matches!(slot, "start" | "end") { return Err("Unknown break sound.".into()); }
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("break-sounds").join(format!("{slot}.json")))
}

fn audio_type(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") { Some("audio/wav") }
    else if data.starts_with(b"ID3") || data.len() >= 3 && data[0] == 255 && data[1] & 0xe0 == 0xe0 && data[1] & 6 != 0 { Some("audio/mpeg") }
    else if data.get(4..8) == Some(b"ftyp") { Some("audio/mp4") }
    else if data.starts_with(b"OggS") { Some("audio/ogg") }
    else if data.starts_with(b"fLaC") { Some("audio/flac") }
    else { None }
}

#[tauri::command]
pub(super) fn import_break_audio(app: AppHandle, slot: String, name: String, data: String) -> Result<String, String> {
    let path = location(&app, &slot)?;
    if data.len() > MAX_BYTES.div_ceil(3) * 4 { return Err("Choose a file up to 8 MB.".into()); }
    let bytes = STANDARD.decode(&data).map_err(|_| "Invalid sound file.")?;
    if bytes.len() > MAX_BYTES { return Err("Choose a file up to 8 MB.".into()); }
    let mime = audio_type(&bytes).ok_or("Choose an MP3, WAV, M4A, Ogg, or FLAC audio file.")?;
    let name: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|c| !c.is_control()).take(160).collect();
    if name.trim().is_empty() { return Err("A filename is required.".into()); }
    let sample = Sample { name: name.clone(), mime: mime.into(), data };
    let serialized = serde_json::to_vec(&sample).map_err(|e| e.to_string())?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}-{}.tmp", std::process::id(), NEXT_WRITE.fetch_add(1, Ordering::Relaxed)));
    if let Err(error) = fs::write(&temp, serialized).and_then(|_| fs::rename(&temp, &path)) {
        let _ = fs::remove_file(&temp);
        return Err(error.to_string());
    }
    Ok(name)
}

#[tauri::command]
pub(super) fn read_break_audio(app: AppHandle, slot: String, with_data: bool) -> Result<Option<Sample>, String> {
    let path = location(&app, &slot)?;
    let content = match fs::read(path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut sample: Sample = serde_json::from_slice(&content).map_err(|e| e.to_string())?;
    if !with_data { sample.data.clear(); }
    Ok(Some(sample))
}
