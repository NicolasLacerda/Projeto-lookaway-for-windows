use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};

pub(super) fn supported(exe: &str) -> bool {
    matches!(exe, "msedge.exe" | "chrome.exe" | "firefox.exe")
}

// Rotating the consent generation also invalidates samples queued before an opt-out.
static CONSENT: AtomicU64 = AtomicU64::new(0);
pub(super) fn consent(browsers: &[String]) -> u64 {
    let mask = u64::from(browsers.iter().any(|b| b == "chrome.exe"))
        | (u64::from(browsers.iter().any(|b| b == "msedge.exe")) << 1)
        | (u64::from(browsers.iter().any(|b| b == "firefox.exe")) << 2);
    let _ = CONSENT.fetch_update(Ordering::AcqRel, Ordering::Acquire, |v| {
        (v & 7 != mask).then(|| (v & !7).wrapping_add(8) | mask)
    });
    CONSENT.load(Ordering::Acquire)
}

fn hostname(address: &str) -> Option<String> {
    let text = address.trim();
    if text.is_empty()
        || text.len() > 32_768
        || text.contains(char::is_whitespace)
        || text.contains('\\')
    {
        return None;
    }
    // Browser address bars may omit the HTTP(S) scheme in their displayed value.
    let url = if text.contains("://") {
        tauri::Url::parse(text).ok()?
    } else {
        let authority = text.split(['/', '?', '#']).next()?;
        if !authority.contains('.') || authority.contains('@') || authority.starts_with('.') {
            return None;
        }
        tauri::Url::parse(&format!("https://{text}")).ok()?
    };
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.domain()?.trim_end_matches('.');
    if host.len() > 253
        || !host.contains('.')
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(host.to_owned())
}

#[derive(Clone)]
struct Sample {
    hwnd: usize,
    pid: u32,
    browser: String,
    day: String,
    at: Instant,
    consent: u64,
}

struct Worker {
    requests: SyncSender<Sample>,
    reports: Receiver<(Sample, String)>,
}

#[derive(Default)]
pub(super) struct Tracker {
    worker: Option<Worker>,
}

impl Tracker {
    pub fn request(&mut self, exe: &str, settings: &super::Settings, day: &str) {
        if !supported(exe) || !settings.website_browsers.iter().any(|b| b == exe) {
            return;
        }
        let Some((hwnd, pid)) = native::foreground(exe) else {
            return;
        };
        let worker = self.worker.get_or_insert_with(Worker::start);
        let _ = worker.requests.try_send(Sample {
            hwnd,
            pid,
            browser: exe.to_owned(),
            day: day.to_owned(),
            at: Instant::now(),
            consent: consent(&settings.website_browsers),
        });
    }

    pub fn collect(&mut self, e: &mut super::Engine) {
        if e.s.website_browsers.is_empty() {
            self.worker = None;
            return;
        }
        let Some(worker) = &self.worker else {
            return;
        };
        for (sample, host) in worker.reports.try_iter() {
            if sample.day == e.day.date
                && e.s.website_browsers.contains(&sample.browser)
                && sample.consent == CONSENT.load(Ordering::Acquire)
            {
                *e.day
                    .website_seconds
                    .entry(sample.browser)
                    .or_default()
                    .entry(host)
                    .or_default() += 1;
            }
        }
    }
}

impl Worker {
    fn start() -> Self {
        let (requests, incoming) = mpsc::sync_channel::<Sample>(1);
        let (out, reports) = mpsc::sync_channel(2);
        std::thread::spawn(move || {
            let mut reader = None;
            while let Ok(sample) = incoming.recv() {
                if sample.at.elapsed() > Duration::from_millis(600)
                    || native::foreground(&sample.browser) != Some((sample.hwnd, sample.pid))
                {
                    continue;
                }
                if reader.is_none() {
                    reader = native::Reader::new();
                }
                if let Some(host) = reader.as_ref().and_then(|r| {
                    r.read(sample.hwnd, sample.pid, &sample.browser, sample.at, || {
                        sample.consent == CONSENT.load(Ordering::Acquire)
                            && native::foreground(&sample.browser)
                                == Some((sample.hwnd, sample.pid))
                    })
                }) {
                    if sample.at.elapsed() < Duration::from_millis(950)
                        && native::foreground(&sample.browser) == Some((sample.hwnd, sample.pid))
                    {
                        let _ = out.try_send((sample, host));
                    }
                }
            }
        });
        Self { requests, reports }
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    pub fn foreground(expected: &str) -> Option<(usize, u32)> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() || super::super::foreground_process_name().as_deref() != Some(expected) {
            return None;
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        (pid != 0 && hwnd == unsafe { GetForegroundWindow() }).then_some((hwnd as usize, pid))
    }

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    pub(super) struct Reader {
        automation: IUIAutomation,
        walker: IUIAutomationTreeWalker,
        _apartment: Apartment,
    }
    impl Reader {
        pub fn new() -> Option<Self> {
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
                let apartment = Apartment;
                let automation: IUIAutomation =
                    CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
                let control: IUIAutomation2 = automation.cast().ok()?;
                control.SetConnectionTimeout(180).ok()?;
                control.SetTransactionTimeout(180).ok()?;
                let walker = automation.RawViewWalker().ok()?;
                Some(Self {
                    automation,
                    walker,
                    _apartment: apartment,
                })
            }
        }

        // Follow native browser chrome one direct child at a time. No descendant
        // or desktop-wide search can lead this reader into a tab's document.
        unsafe fn child(
            &self,
            parent: &IUIAutomationElement,
            class: &str,
            start: Instant,
        ) -> Option<IUIAutomationElement> {
            let mut next = self.walker.GetFirstChildElement(parent).ok()?;
            for _ in 0..48 {
                if start.elapsed() > Duration::from_millis(850) {
                    return None;
                }
                if next.CurrentClassName().ok()?.to_string() == class {
                    return Some(next);
                }
                next = self.walker.GetNextSiblingElement(&next).ok()?;
            }
            None
        }

        unsafe fn firefox_address(
            &self,
            window: IUIAutomationElement,
            start: Instant,
        ) -> Option<IUIAutomationElement> {
            if window.CurrentClassName().ok()?.to_string() != "MozillaWindowClass"
                || window.CurrentAutomationId().ok()?.to_string() != "main-window"
                || window.CurrentControlType().ok()? != UIA_WindowControlTypeId
            {
                return None;
            }
            let mut element = window;
            // These are direct children of the browser window, the navigation
            // toolbar and its location group. Web documents live in another branch.
            for (id, kind) in [
                ("nav-bar", UIA_ToolBarControlTypeId),
                ("urlbar", UIA_GroupControlTypeId),
                ("urlbar-input", UIA_ComboBoxControlTypeId),
            ] {
                if start.elapsed() > Duration::from_millis(850) {
                    return None;
                }
                let condition = self
                    .automation
                    .CreatePropertyCondition(UIA_AutomationIdPropertyId, &id.into())
                    .ok()?;
                element = element.FindFirst(TreeScope_Children, &condition).ok()?;
                if element.CurrentControlType().ok()? != kind {
                    return None;
                }
            }
            Some(element)
        }

        unsafe fn chromium_address(
            &self,
            mut el: IUIAutomationElement,
            browser: &str,
            start: Instant,
        ) -> Option<IUIAutomationElement> {
            let (frame, toolbar) = match browser {
                "msedge.exe" => ("EdgeBrowserFrameViewWin", "EdgeToolbarView"),
                "chrome.exe" => ("BrowserFrameViewWin", "ToolbarView"),
                _ => return None,
            };
            if el.CurrentClassName().ok()?.to_string() != "Chrome_WidgetWin_1" {
                return None;
            }
            for class in [
                "BrowserRootView",
                "NonClientView",
                frame,
                "BrowserView",
                "TopContainerView",
                toolbar,
            ] {
                el = self.child(&el, class, start)?;
            }
            if el.CurrentControlType().ok()? != UIA_ToolBarControlTypeId {
                return None;
            }
            let location = self.child(&el, "LocationBarView", start)?;
            let address = self.child(&location, "OmniboxViewViews", start)?;
            (address.CurrentControlType().ok()? == UIA_EditControlTypeId).then_some(address)
        }

        pub fn read(
            &self,
            hwnd: usize,
            pid: u32,
            browser: &str,
            start: Instant,
            can_read: impl Fn() -> bool,
        ) -> Option<String> {
            unsafe {
                let root = self.automation.ElementFromHandle(HWND(hwnd as _)).ok()?;
                if root.CurrentProcessId().ok()? as u32 != pid {
                    return None;
                }
                let address = if browser == "firefox.exe" {
                    self.firefox_address(root, start)?
                } else {
                    self.chromium_address(root, browser, start)?
                };
                if address.CurrentProcessId().ok()? as u32 != pid
                    || address.CurrentIsPassword().ok()?.as_bool()
                    || address.CurrentIsOffscreen().ok()?.as_bool()
                    || address.CurrentHasKeyboardFocus().ok()?.as_bool()
                {
                    return None;
                }
                let value: IUIAutomationValuePattern =
                    address.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
                if !can_read() || start.elapsed() > Duration::from_millis(850) {
                    return None;
                }
                let address_text = value.CurrentValue().ok()?.to_string();
                hostname(&address_text)
            }
        }
    }
}

#[cfg(not(windows))]
mod native {
    pub struct Reader;
    impl Reader {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn read(
            &self,
            _: usize,
            _: u32,
            _: &str,
            _: std::time::Instant,
            _: impl Fn() -> bool,
        ) -> Option<String> {
            None
        }
    }
    pub fn foreground(_: &str) -> Option<(usize, u32)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_http_domains_reach_statistics() {
        assert_eq!(
            hostname("https://Stats.GazeOff.TEST:443/private/a?access=token#summary").as_deref(),
            Some("stats.gazeoff.test")
        );
        assert_eq!(
            hostname("docs.example.test/notes?q=private").as_deref(),
            Some("docs.example.test")
        );
        for address in [
            "chrome://settings",
            "edge://history",
            "file:///C:/secrets.txt",
            "search terms",
            "https://me:secret@example.test/a",
            "ftp://example.test/a",
            "data:text/plain,one",
            "about:blank",
            "https://127.0.0.1/",
            "https://a..example.test",
            "https://bad_look.example",
        ] {
            assert!(hostname(address).is_none(), "invalid address accepted");
        }
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "requires a disposable browser window and its known test PID and HWND"]
    fn isolated_browser_chrome_returns_the_fixture_domain() {
        let hwnd = std::env::var("GAZEOFF_FIXTURE_HWND")
            .unwrap()
            .parse()
            .unwrap();
        let pid = std::env::var("GAZEOFF_FIXTURE_PID")
            .unwrap()
            .parse()
            .unwrap();
        let exe = std::env::var("GAZEOFF_FIXTURE_EXE").unwrap();
        let reader = native::Reader::new().unwrap();
        let host = reader.read(hwnd, pid, &exe, Instant::now(), || true);
        assert_eq!(host.as_deref(), Some("sample.gazeoff.test"));
    }
}
