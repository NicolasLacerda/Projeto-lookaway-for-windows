<div align="center">
  <img src="ui/assets/tray_blob.png" width="112" alt="GazeOff">
  <h1>GazeOff</h1>
  <p>A quiet Windows companion for healthier eyes, posture, and screen habits.</p>
  <p>
    <a href="https://github.com/MDSD0/GazeOff/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/MDSD0/GazeOff?style=flat-square&color=6f86a8"></a>
    <a href="https://github.com/MDSD0/GazeOff/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/MDSD0/GazeOff/total?style=flat-square&color=6f86a8"></a>
    <a href="https://github.com/MDSD0/GazeOff/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/MDSD0/GazeOff?style=flat-square&color=6f86a8"></a>
    <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-6f86a8?style=flat-square">
    <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-bb6b3d?style=flat-square">
  </p>
  <p>
    <a href="https://gazeoff.com"><strong>Website</strong></a>
    ·
    <a href="https://apps.microsoft.com/detail/9NRL1Z4MQTD8"><strong>Microsoft Store</strong></a>
    ·
    <a href="docs/FEATURE_CATALOG.md"><strong>Feature catalog</strong></a>
  </p>
</div>

---

GazeOff lives in the Windows tray and quietly watches the shape of a work session—not its content. It schedules short eye breaks, reminds you to blink and reset your posture, adapts around calls and fullscreen activity, and turns the day into a useful recovery score.

## Why it exists

Reading at a screen reduces spontaneous blinking, and electronic reading can increase incomplete blinks. Long, uninterrupted sessions also invite close focus and poor posture. GazeOff makes recovery brief, predictable, and difficult to forget without becoming another productivity dashboard demanding attention.

The recommended rhythm starts with:

- 20 minutes of work
- A 30-second distance break
- A 3-minute break after four short breaks
- A cursor-following `5, 4, 3, 2, 1` warning before the screen changes

Every interval, sound, reminder, and visual can be adjusted.

## What it does

### Breaks that respect context

- Typing-aware break timing waits for a natural pause.
- Casual, Balanced and Hardcore change when a break can be skipped.
- An optional advance skip uses one of the daily allowance and replaces the fifteen-minute snooze.
- You can enable longer breaks after a chosen number of short breaks.
- Choose a sky, blurred wallpaper, a plain black screen, animated backgrounds, or a split that reveals a textured panel between two live strips of the desktop.
- Plan breaks by weekday and time, start a named break from the tray, or use the upcoming-break alert to add 1, 5, or 15 minutes.

### Knows when to stay quiet

- Holds breaks while the microphone or camera is active.
- Detects fullscreen video players, browser playback, and games.
- Pauses after configurable idle time.
- Asks whether time away from the computer counted as a real break.

### Small physical reminders

- Independent blink and posture timers.
- Animated glass reminders with scalable glyphs, a classic gradient style, and four seconds of display by default.
- Up to five custom reminders with independent sounds, schedules and sizes. Preview them from Settings.
- Cursor, center, edge, and corner placement.
- Optional dimming, labels, sounds, and separate volume controls.

### Recovery you can see

- Live eye-recovery score.
- Screen time, completed breaks, skipped breaks, and time rested.
- Longest uninterrupted session and day streak.
- Daily, weekly, monthly, and yearly views, a Screen Score, and CSV export.
- Local session timeline distinguishing completed and skipped cycles.

## Local-first by design

GazeOff does not need an account or cloud dashboard. Settings, statistics, and daily history stay in a versioned JSON file on the computer:

```text
%APPDATA%\com.gazeoff.app\gazeoff.json
```

You can enable app usage totals and, separately, website totals for Microsoft Edge or Google Chrome. The website breakdown stores time per hostname locally. You can also enable a small live desktop timer from Settings.

<details>
<summary><strong>What GazeOff detects—and what it never uploads</strong></summary>

- Keyboard and pointer idle time, to pause work-session counting.
- Foreground fullscreen state, to avoid interrupting films and games.
- Windows microphone and camera activity flags, to hold reminders during calls.
- Your current wallpaper only when wallpaper blur is selected.
- The desktop under a glass reminder, briefly held in memory to draw its refraction. The split break background uses the Windows Magnification API.
- The foreground executable for optional app totals and the active browser address for optional website totals. Only the hostname is retained for website statistics.

These signals are processed on-device. GazeOff has no account system, analytics pipeline, or cloud sync.

</details>

## Install

Install the official signed release from the [Microsoft Store](https://apps.microsoft.com/detail/9NRL1Z4MQTD8). GazeOff opens with a short welcome screen and then continues quietly from the Windows system tray.

> **Windows security note:** GazeOff is not yet code-signed. Windows SmartScreen may offer **More info → Run anyway**. Windows 11 **Smart App Control** is a different protection layer and may block unsigned apps without a per-app bypass. We do not recommend disabling system-wide protection just for GazeOff. See [Microsoft’s Smart App Control guidance](https://support.microsoft.com/en-us/windows/smart-app-control-frequently-asked-questions-285ea03d-fa88-4d56-882e-6698afdb7003).

On the first successful launch, GazeOff opens a welcome window confirming that it is running and showing where to find its tray icon and settings.

## Development

Requirements:

- Rust stable toolchain
- Windows 10 or Windows 11
- WebView2 runtime

Run the development build:

```powershell
.\dev.ps1
```

Build the optimized executable:

```powershell
cargo build --release
.\target\release\gazeoff.exe
```

The interface is vanilla HTML, CSS, and JavaScript hosted inside Tauri v2. Native Windows APIs provide idle detection, foreground-app checks, microphone and camera activity, wallpaper access, autostart, and acrylic effects.

<details>
<summary><strong>Build and release notes</strong></summary>

The release artifacts are built with Cargo's optimized release profile. Every GitHub Release includes SHA-256 checksums so a downloaded installer can be verified with:

```powershell
Get-FileHash .\GazeOff-windows-x64-setup.exe -Algorithm SHA256
```

Public code signing is not yet configured. SmartScreen may allow a manual confirmation; Smart App Control may block the unsigned executable entirely.

</details>

## Repository map

```text
src/main.rs          Native scheduler, Windows integration, state and commands
ui/                  Tray panel, break overlay, Settings, reminders and prompts
website/             Public product website deployed on Vercel
icons/               Only the production app and tray icons
docs/                Feature catalog and publishing notes
capabilities/        Tauri permission configuration
```

## Links

- [GazeOff website](https://gazeoff.com)
- [Source code](https://github.com/MDSD0/GazeOff)
- [Latest release](https://github.com/MDSD0/GazeOff/releases/latest)
- [Privacy policy](https://gazeoff.com/privacy)
- [Complete feature catalog](docs/FEATURE_CATALOG.md)
- [Publishing checklist](docs/PUBLISHING_CHECKLIST.md)
- [Microsoft Store listing kit](docs/MICROSOFT_STORE_LISTING.md)

## Feedback and support

- [Report a bug or request a feature](https://github.com/MDSD0/GazeOff/issues/new/choose)
- Email [mr.imcommon@gmail.com](mailto:mr.imcommon@gmail.com?subject=GazeOff%20feedback) for private feedback

<div align="center">
  <sub>Gaze off. See how beautiful the sky is.</sub>
</div>
