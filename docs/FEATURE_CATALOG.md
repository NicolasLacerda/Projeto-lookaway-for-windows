# gazeOff Feature Catalog

This catalog reflects the current application and is the source of truth for the product website.

## Break System

- Configurable work interval, short-break duration, long-break duration, and long-break frequency.
- Recommended defaults: 20 minutes of work, a 30-second short break, and a 3-minute long break after four short breaks.
- Optional longer breaks after a chosen number of short breaks, with separate settings presets.
- Guaranteed cursor-following `5, 4, 3, 2, 1` countdown immediately before an automatic break.
- Typing-aware start behavior that waits for a natural input pause, with a bounded fallback.
- Upcoming break alert and tray actions to start or postpone by one, five, or fifteen minutes, with optional limits.
- One-off named breaks and weekly schedules with custom durations.
- A completed break clears accumulated skip debt.

## Break Modes

- **Casual** allows immediate skipping. **Balanced** enables skipping after a short delay. **Hardcore** keeps the break active.
- Optional advance skips have a daily allowance. When enabled, Skip replaces the fifteen-minute action before a break.
- Overtime nudges appear at 30, 45, 60, 75 minutes, and later milestones when break debt exists.

## Smart Pause

- Pauses work accumulation during detected meetings and calls using Windows microphone/camera activity.
- Pauses during fullscreen browser or video-player playback.
- Pauses while fullscreen games are active.
- Optional extended delay while typing or dragging.
- Configurable idle pause threshold.
- AFK return prompt asks whether the away period counted as a break.
- A configurable idle threshold allows a sufficiently long absence to count as a natural break.
- Optional app exclusions, Windows Focus sessions, screen recording detection, media playback, and classic Outlook calendar availability.
- Optional sounds for smart-pause and return-from-idle events.

## Blink And Posture

- Independent blink and posture reminders with configurable intervals.
- Glass reminders with a refracted desktop, animated eyes and a posture glyph, plus a classic gradient style. Default duration is four seconds.
- Up to five custom reminders with separate intervals, icons, sizes and sounds. Choose a completion action, combine overlapping reminders, or dock them at the top.
- Optional “Blink” and “Fix posture” labels.
- Placement at corners, edges, center, bottom center, or near the cursor.
- Live previews from Settings without waiting for a timer.
- Optional screen dimming and reminder sounds.
- Separate reminder and nudge volume controls.
- Option to continue wellness reminders during smart pauses for meetings, videos and games.
- Display selection and optional exclusion of reminder windows from supported recording tools.

## Break Experience

- Time-based sky that changes with the hour.
- Windows wallpaper background with configurable live blur.
- Smooth wallpaper unblur and fade back to the desktop.
- Plain black break background that keeps the timer and controls visible.
- Split-screen break using live strips of the Windows desktop, textured materials, and three animated backgrounds.
- Per-display placement, separate short and long break messages, and an optional Windows lock action.
- Calm message library plus optional playful phrases.
- Optional message-free timer view.
- Background-aware skip language.
- Break start and end can use independently imported local audio, or one of eight matching pairs: Original, Bell, Bubbles, Flute, Harp, Piano, Twinkle, and Whoosh.

## Recovery And Statistics

- Live eye-recovery score based on uninterrupted work, completed breaks, delays, and skips.
- Clear, Accumulating, and Due recovery states.
- Today view with completed breaks, skipped breaks, total break time, longest uninterrupted session, and day streak.
- Day, week, month and year views, a Screen Score with session and skip deductions, historical date selection, combined usage rankings, CSV export, and optional local foreground-app and website breakdowns. Website totals can be enabled separately for Edge and Chrome.
- Session timeline distinguishing sessions that ended with a break from skipped sessions.
- Daily rollover and persisted streak tracking.

## Windows Experience

- Tray-first operation with a live state icon and tooltip.
- Tray countdown and statistics, configurable global shortcuts, and an optional floating desktop timer.
- Local commands to query status or start, pause, resume, skip and postpone breaks. Optional Task Scheduler hooks run a selected task at break start or end.
- Tray actions for taking a break, pausing, resuming, testing reminders, opening Settings, and quitting.
- Launch-at-login and start-timer-on-launch controls.
- Light and dark themes with a Follow Windows option.
- Custom title bar with minimize, maximize or restore, and close behavior.
- Local JSON persistence with versioned settings migration and Reset to Defaults.
- Test Surfaces for countdown, overtime, AFK, blink, posture, and the break overlay.

## Product Principles

- Local-first and quiet by default.
- Interruptions remain brief, predictable, and configurable.
- Smart behavior adapts timing without silently discarding recovery needs.
- Visuals feel calm and expressive without hiding core controls.
