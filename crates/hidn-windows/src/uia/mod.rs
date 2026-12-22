mod chrome;
mod edge;
#[cfg(test)]
mod live;
mod session;
mod tree;

use hidn_core::{Sites, tabs::*};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        System::Com::*,
        UI::{Accessibility::*, WindowsAndMessaging::GetForegroundWindow},
    },
    core::Interface,
};

#[derive(Clone, Copy)]
struct Layout {
    exe: &'static str,
    frame: &'static str,
    region: &'static str,
    strip: &'static str,
    container: &'static str,
    tab: &'static str,
    close: &'static str,
    new_tab: &'static str,
    toolbar: &'static str,
    address_id: &'static str,
    sidebars: usize,
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // Balanced with the successful initialization on this worker.
        unsafe { CoUninitialize() }
    }
}
const LIMIT: Duration = Duration::from_secs(18);
fn mta<T: Send + 'static>(
    f: impl FnOnce(IUIAutomation, Instant) -> Scan<T> + Send + 'static,
) -> Scan<T> {
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + LIMIT;
    thread::spawn(move || {
        let result = (|| {
            // No COM interfaces or window handles cross the thread boundary.
            let (_apt, automation) = unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .map_err(|_| Issue::Access)?;
                let apt = Apartment;
                let api: IUIAutomation =
                    CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                        .map_err(|_| Issue::Unsupported)?;
                let timeout: IUIAutomation2 = api.cast().map_err(|_| Issue::Unsupported)?;
                timeout
                    .SetConnectionTimeout(900)
                    .map_err(|_| Issue::Unsupported)?;
                timeout
                    .SetTransactionTimeout(1200)
                    .map_err(|_| Issue::Unsupported)?;
                (apt, api)
            };
            f(automation, deadline)
        })();
        let _ = tx.send(result);
    });
    rx.recv_timeout(LIMIT).map_err(|_| Issue::Timeout)?
}

pub fn available() -> bool {
    mta(|_, _| Ok(())).is_ok()
}

pub struct Automation;
impl TabCloser for Automation {
    fn close(&mut self, sites: &Sites) -> Vec<BrowserResult> {
        [Browser::Chrome, Browser::Edge]
            .into_iter()
            .map(|browser| scan(browser, sites.clone(), None))
            .collect()
    }
}

fn scan(browser: Browser, sites: Sites, only_pid: Option<u32>) -> BrowserResult {
    let report = mta(move |api, deadline| {
        let layout = match browser {
            Browser::Chrome => chrome::CHROME,
            Browser::Edge => edge::EDGE,
        };
        let mut outcome = Outcome::default();
        let mut focus = unsafe { GetForegroundWindow() };
        let (windows, incomplete) = session::candidates(layout.exe, only_pid)?;
        if incomplete {
            outcome.fail(Issue::Access)
        }
        for candidate in &windows {
            if Instant::now() >= deadline {
                outcome.fail(Issue::Timeout);
                break;
            }
            let mut client = tree::Client {
                api: &api,
                layout: &layout,
                candidate,
                focus,
                deadline,
                invoked: None,
            };
            close_window(&mut client, &sites, &mut outcome);
            focus = client.focus;
            if unsafe { GetForegroundWindow() } != focus {
                outcome.fail(Issue::Changed);
                break;
            }
        }
        Ok(outcome)
    });
    BrowserResult {
        browser,
        outcome: report.unwrap_or_else(|issue| {
            let mut out = Outcome::default();
            out.fail(issue);
            out
        }),
    }
}
