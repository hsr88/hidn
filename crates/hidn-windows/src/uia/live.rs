//! Opt-in browser acceptance tests. The production binary contains no HTTP fixture.
use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
};

const TARGETS: [&str; 4] = [
    "one.hidn.test",
    "two.hidn.test",
    "video.hidn.test",
    "form.hidn.test",
];

#[derive(Default)]
struct Fixture {
    loads: [AtomicUsize; 4],
    form_checks: AtomicUsize,
    alive: [AtomicUsize; 4],
    visible: [AtomicUsize; 4],
}
impl Fixture {
    fn start() -> (Arc<Self>, u16) {
        let state = Arc::new(Self::default());
        let addr = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = addr.local_addr().unwrap().port();
        let weak = Arc::downgrade(&state);
        addr.set_nonblocking(true).unwrap();
        thread::spawn(move || {
            while weak.strong_count() > 0 {
                let Ok((mut conn, _)) = addr.accept() else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let weak = weak.clone();
                thread::spawn(move || {
                    let _ = conn.set_read_timeout(Some(Duration::from_secs(3)));
                    let mut buf = [0; 4096];
                    let Ok(len) = conn.read(&mut buf) else { return };
                    let req = String::from_utf8_lossy(&buf[..len]);
                    let Some(state) = weak.upgrade() else { return };
                    let Some(idx) = TARGETS
                        .iter()
                        .position(|host| req.contains(&format!("Host: {host}:{port}\r\n")))
                    else {
                        return;
                    };
                    let mut html = "<title>Same fixture</title><p>Neutral fixture</p>".to_owned();
                    if req.starts_with("GET / HTTP") {
                        state.loads[idx].fetch_add(1, Ordering::SeqCst);
                        html.push_str(r#"<script>setInterval(()=>fetch(document.hidden ? '/alive' : '/visible'),400)</script>"#);
                        if idx == 3 {
                            // Report a boolean only. No form content leaves this synthetic page.
                            html.push_str(
                                r#"<input id="draft"><script>
                        const field=document.getElementById('draft');
                        field.value="Synthetic draft";
                        setInterval(()=>{if(field.value==="Synthetic draft")fetch('/intact')},350);
                        </script>"#,
                            );
                        }
                    } else if req.starts_with("GET /visible HTTP") {
                        state.visible[idx].fetch_add(1, Ordering::SeqCst);
                    } else if req.starts_with("GET /alive HTTP") {
                        state.alive[idx].fetch_add(1, Ordering::SeqCst);
                    } else if idx == 3 && req.starts_with("GET /intact HTTP") {
                        state.form_checks.fetch_add(1, Ordering::SeqCst);
                    }
                    let _ = write!(
                        conn,
                        "HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n{html}"
                    );
                });
            }
        });
        (state, port)
    }
}

struct TestWindow {
    child: Child,
    pid: u32,
    exe: &'static str,
    profile: tempfile::TempDir,
}
impl Drop for TestWindow {
    fn drop(&mut self) {
        // Only dismiss the disposable fixture, never a user's browser.
        if self.child.id() != self.pid && edge_pid(&self.profile) != Some(self.pid) {
            return;
        }
        if self.child.id() == self.pid && !matches!(self.child.try_wait(), Ok(None)) {
            return;
        }
        if let Ok((windows, _)) = session::candidates(self.exe, Some(self.pid)) {
            for w in windows {
                unsafe {
                    let _ = PostMessageW(Some(w.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
        thread::sleep(Duration::from_millis(850));
    }
}

// Edge may hand off startup to a second process. Match only a fresh, random
// test-profile name, never a browser name alone. Fail on more than one result.
fn edge_pid(profile: &tempfile::TempDir) -> Option<u32> {
    let name = profile.path().file_name()?.to_str()?;
    if !name.starts_with("hidn-uia-")
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return None;
    }
    let query = format!(
        r#"Get-CimInstance Win32_Process -Filter "Name='msedge.exe' AND CommandLine LIKE '%{name}%'" | Where-Object {{$_.CommandLine -notmatch '--type='}} | Select-Object -ExpandProperty ProcessId"#
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &query])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

fn trial(browser: Browser, language: &str) -> Scan<()> {
    assert!(
        !crate::elevated().unwrap(),
        "Use an interactive, non-elevated desktop"
    );
    let (state, port) = Fixture::start();
    let profile = tempfile::Builder::new()
        .prefix("hidn-uia-")
        .rand_bytes(24)
        .tempdir()
        .unwrap();
    let (exe, layout) = match browser {
        Browser::Chrome => (
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.lab/chrome-win64/chrome.exe"),
            chrome::CHROME,
        ),
        Browser::Edge => (
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".into(),
            edge::EDGE,
        ),
    };
    let mut child = Command::new(&exe)
        .arg(format!("--user-data-dir={}", profile.path().display()))
        .arg(format!("--lang={language}"))
        .args([
            "--no-first-run",
            "--window-size=1040,680",
            "--disable-backgrounding-occluded-windows",
            "--disable-background-timer-throttling",
            "--disable-features=CalculateNativeWinOcclusion",
            "--disable-sync",
            "--disable-background-networking",
            "--no-proxy-server",
            "--no-default-browser-check",
            "--host-resolver-rules=MAP *.hidn.test 127.0.0.1, MAP * ~NOTFOUND",
            "--new-window",
        ])
        .args(TARGETS.map(|host| format!("http://{host}:{port}/")))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("Launch the isolated browser");
    thread::sleep(Duration::from_secs(3));
    let pid = if child.try_wait().unwrap().is_none() {
        child.id()
    } else {
        assert_eq!(browser, Browser::Edge);
        edge_pid(&profile).expect("Cannot isolate Edge")
    };
    let window = TestWindow {
        child,
        pid,
        exe: layout.exe,
        profile,
    };
    // Keep only the test window unobscured while the fixture loads.
    if let Ok((wins, false)) = session::candidates(layout.exe, Some(pid)) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        if wins.len() == 1 {
            unsafe {
                SetWindowPos(
                    wins[0].hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE,
                )
                .unwrap();
                let _ = SetForegroundWindow(wins[0].hwnd);
            }
        }
    }
    let counts = || state.loads.each_ref().map(|n| n.load(Ordering::SeqCst));
    for _ in 0..60 {
        if counts() == [1; 4]
            && state.form_checks.load(Ordering::SeqCst) > 0
            && state.visible[0].load(Ordering::SeqCst) > 0
        {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if counts().contains(&0) {
        eprintln!("Browser postponed loading one or more synthetic pages. No scan performed.");
        return Err(Issue::Incomplete);
    }
    assert_eq!(
        counts(),
        [1; 4],
        "Fixture must fully load in the new profile"
    );
    thread::sleep(Duration::from_millis(650));
    let read = move |focus_fixture| {
        mta(move |api, deadline| {
            let (wins, partial) = session::candidates(layout.exe, Some(pid))?;
            if wins.len() != 1 || partial {
                return Err(Issue::Incomplete);
            }
            let mut client = tree::Client {
                api: &api,
                layout: &layout,
                candidate: &wins[0],
                focus: unsafe { GetForegroundWindow() },
                deadline,
                invoked: None,
            };
            if focus_fixture {
                client.focus_fixture()?;
                thread::sleep(Duration::from_millis(300));
                client.focus = unsafe { GetForegroundWindow() };
            }
            client.read()
        })
    };
    assert!(state.form_checks.load(Ordering::SeqCst) > 0);
    assert!(state.visible[0].load(Ordering::SeqCst) > 0);
    let before = read(true)?;
    assert_eq!(before.tabs.len(), 4);
    let sites: Sites = TARGETS[..2]
        .iter()
        .map(|host| host.parse().unwrap())
        .collect();
    let hidden = before
        .tabs
        .iter()
        .filter(|t| !t.selected && matches!(t.address, Address::Web(_)))
        .count();
    println!(
        "{browser:?} {language}: {} verified background hosts",
        hidden
    );
    assert!(matches!(&before.tabs[0].address,Address::Web(h) if h.as_str()==TARGETS[0]));
    let report = scan(browser, sites, Some(pid));
    println!("{:?}", report.outcome);
    thread::sleep(Duration::from_secs(1));
    let after = read(false)?;
    println!("Surviving tabs {}", after.tabs.len());
    let checks = state.form_checks.load(Ordering::SeqCst);
    thread::sleep(Duration::from_millis(2100));
    assert!(
        state.form_checks.load(Ordering::SeqCst) > checks,
        "Draft missing or inactive"
    );
    assert_eq!(counts(), [1; 4], "No reloads");
    assert!(
        after
            .tabs
            .iter()
            .rev()
            .take(2)
            .map(|t| &t.id)
            .eq(before.tabs[2..].iter().rev().map(|t| &t.id)),
        "Allowed tabs changed"
    );
    if report.outcome.issues.contains(&Issue::Changed) {
        return Err(Issue::Changed);
    }
    assert!(
        after
            .tabs
            .iter()
            .map(|t| &t.id)
            .eq(before.tabs[2..].iter().map(|t| &t.id)),
        "Unexpected survivors"
    );
    assert_eq!(report.outcome.closed, 2);
    assert!(matches!(&after.tabs[0].address,Address::Web(h) if h.as_str()==TARGETS[2]));
    if hidden == 0 {
        assert!(report.outcome.partial());
        let background = scan(browser, [TARGETS[3].parse().unwrap()].into(), Some(pid));
        assert_eq!(background.outcome.closed, 0);
        if background.outcome.issues.contains(&Issue::Changed) {
            return Err(Issue::Changed);
        }
        assert!(background.outcome.issues.contains(&Issue::Unverified));
        let unchanged = read(false)?;
        assert_eq!(unchanged.tabs, after.tabs);
        assert_eq!(unchanged.document, after.document);
        assert_eq!(counts(), [1; 4]);
        println!("Allowed selection and unverified background tab preserved");
    }
    // Exercise a new tab in the *same disposable profile*. The optional manual
    // mode is the only keyboard test. The harness never sends a shortcut.
    let manual = std::env::var("HIDN_TEST_RESTORE").is_ok_and(|s| s == "manual");
    if manual {
        println!(
            "In the disposable {browser:?} fixture only, press Ctrl+Shift+T once within 30 seconds."
        );
    } else {
        let launched = Command::new(&exe)
            .arg(format!(
                "--user-data-dir={}",
                window.profile.path().display()
            ))
            .args([
                "--no-first-run",
                "--disable-sync",
                "--disable-background-networking",
                "--no-proxy-server",
                "--host-resolver-rules=MAP *.hidn.test 127.0.0.1, MAP * ~NOTFOUND",
            ])
            .arg(format!("http://{}:{port}/", TARGETS[1]))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("Reopen in the controlled profile");
        drop(launched);
    }
    let deadline = Instant::now() + Duration::from_secs(if manual { 30 } else { 8 });
    let reopened = loop {
        thread::sleep(Duration::from_millis(450));
        match read(false) {
            Ok(snapshot) if snapshot.tabs.len() == 3 => break snapshot,
            Err(Issue::Changed) => return Err(Issue::Changed),
            _ => assert!(Instant::now() < deadline, "Reopened tab did not appear"),
        }
    };
    thread::sleep(Duration::from_millis(700));
    // The second browser launch can leave the task's console in front.
    // Prepare the selected test tab exactly as at initial fixture startup.
    let stable = read(true)?;
    assert_eq!(
        stable.tabs, reopened.tabs,
        "No automatic closing after the scan"
    );
    assert!(
        stable
            .tabs
            .iter()
            .any(|t| t.selected && matches!(&t.address,Address::Web(h) if h.as_str()==TARGETS[1]))
    );
    assert_eq!(counts()[2..], [1; 2]);
    println!("Reopened test tab remained visible (manual shortcut: {manual})");
    let retry = scan(browser, [TARGETS[1].parse().unwrap()].into(), Some(pid));
    if retry.outcome.issues.contains(&Issue::Changed) {
        return Err(Issue::Changed);
    }
    assert_eq!(retry.outcome.closed, 1);
    let remaining = read(false)?;
    assert!(
        remaining
            .tabs
            .iter()
            .map(|t| &t.id)
            .eq(after.tabs.iter().map(|t| &t.id))
    );
    assert_eq!(counts()[2..], [1; 2]);
    println!("A new explicit scan closed the reopened tab only");
    Ok(())
}

fn run(browser: Browser, language: &str) {
    // A disturbed desktop is not evidence that closing succeeded. Discard
    // the whole test window and require a complete run in a fresh profile.
    for attempt in 1..=3 {
        match trial(browser, language) {
            Err(Issue::Changed | Issue::Incomplete) if attempt < 3 => eprintln!(
                "{browser:?} {language}: incomplete or interrupted trial {attempt}. Starting a new fixture."
            ),
            result => return result.expect("Uninterrupted browser verification required"),
        }
    }
}

#[test]
#[ignore = "Requires a dedicated Chrome for Testing window on an interactive desktop"]
fn chrome_fixture() {
    for language in ["en-US", "pl"] {
        run(Browser::Chrome, language)
    }
}
#[test]
#[ignore = "Requires an interactive Edge desktop with a fresh test profile"]
fn edge_fixture() {
    for language in ["en-US", "pl"] {
        run(Browser::Edge, language)
    }
}
