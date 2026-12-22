use hidn_core::{Sites, tabs::*};
use std::collections::VecDeque;

fn host(name: &str) -> Address {
    Address::Web(name.parse().unwrap())
}
fn tab(id: i32, name: &str, selected: bool) -> Tab {
    Tab {
        id: vec![id],
        address: host(name),
        selected,
        close: Some(vec![100 + id]),
    }
}
fn snap(tabs: &[Tab]) -> Snapshot {
    Snapshot {
        window: vec![70],
        document: tabs
            .iter()
            .find(|t| t.selected)
            .map(|t| vec![200 + t.id[0]]),
        tabs: tabs.to_vec(),
        new_tab: Some(vec![99]),
    }
}
fn protected() -> Sites {
    ["facebook.com", "messenger.com"]
        .map(|s| s.parse().unwrap())
        .into()
}

struct Script {
    reads: VecDeque<Scan<Snapshot>>,
    live: Option<Snapshot>,
    clicked: Vec<Id>,
    error: Option<Issue>,
}
impl Script {
    fn with(events: impl IntoIterator<Item = Scan<Snapshot>>) -> Self {
        Self {
            reads: events.into_iter().collect(),
            live: None,
            clicked: Vec::new(),
            error: None,
        }
    }
    fn run(&mut self) -> Outcome {
        let mut out = Outcome::default();
        close_window(self, &protected(), &mut out);
        out
    }
}
impl Window for Script {
    fn read(&mut self) -> Scan<Snapshot> {
        let result = self
            .reads
            .pop_front()
            .unwrap_or_else(|| Ok(self.live.clone().unwrap()));
        if let Ok(ref value) = result {
            self.live = Some(value.clone());
        }
        result
    }
    fn invoke(&mut self, expected: &Snapshot, button: &Id) -> Scan<()> {
        if self.read()? != *expected {
            return Err(Issue::Changed);
        }
        self.clicked.push(button.clone());
        self.error.map_or(Ok(()), Err)
    }
}

#[test]
fn two_targets_same_title_allowed_active_form_and_video_keep_identity() {
    // No title field exists in the decision model. Only exact hosts count.
    let a = tab(1, "messenger.com", false);
    let b = tab(2, "facebook.com", false);
    let c = tab(3, "youtube.com", true);
    let d = tab(4, "github.com", false);
    let initial = snap(&[a, b.clone(), c.clone(), d.clone()]);
    let middle = snap(&[b, c.clone(), d.clone()]);
    let last = snap(&[c, d]);
    let mut window = Script::with([
        Ok(initial.clone()),
        Ok(initial),
        Err(Issue::Incomplete),
        Ok(middle.clone()),
        Ok(middle),
        Ok(last.clone()),
    ]);
    let out = window.run();
    assert_eq!(out.closed, 2);
    assert!(!out.partial());
    assert_eq!(window.clicked, [vec![101], vec![102]]);
    assert_eq!(window.live, Some(last));
}
#[test]
fn multiple_windows_duplicate_hosts_and_reopened_tab() {
    let active = tab(1, "facebook.com", true);
    let next = tab(2, "facebook.com", false);
    let safe = tab(3, "github.com", false);
    let start = snap(&[active, next.clone(), safe.clone()]);
    let mid = snap(&[
        Tab {
            selected: true,
            ..next
        },
        safe.clone(),
    ]);
    let end = snap(&[Tab {
        selected: true,
        ..safe
    }]);
    let mut first = Script::with([
        Ok(start.clone()),
        Ok(start),
        Ok(mid.clone()),
        Ok(mid),
        Ok(end.clone()),
    ]);
    let mut out = first.run();
    assert_eq!(out.closed, 2);
    let mut second = Script::with([Ok(snap(&[tab(7, "google.com", true)]))]);
    close_window(&mut second, &protected(), &mut out);
    assert_eq!(out.windows, 2);
    assert!(!out.partial());
    let mut restored = end.clone();
    restored.tabs.push(tab(32, "facebook.com", false));
    first
        .reads
        .extend([Ok(restored.clone()), Ok(restored), Ok(end)]);
    assert_eq!(first.clicked.len(), 2, "No background monitoring");
    assert_eq!(
        first.run().closed,
        1,
        "Only a new lock acts on a restored tab"
    );
}

#[test]
fn incomplete_groups_and_inaccessible_windows_are_partial() {
    for issue in [
        Issue::Minimized,
        Issue::Access,
        Issue::Incomplete,
        Issue::Unsupported,
        Issue::Timeout,
        Issue::Dialog,
    ] {
        let mut window = Script::with([Err(issue)]);
        assert!(window.run().issues.contains(&issue));
        assert!(window.clicked.is_empty());
    }
    let absent = Outcome::default();
    assert!(!absent.partial() && absent.windows == 0);
}
#[test]
fn no_guess_when_pinned_hidden_unknown_or_multiselected() {
    let target = tab(1, "facebook.com", true);
    let safe = tab(2, "github.com", false);
    for (first, second, issue) in [
        (
            Tab {
                close: None,
                ..target.clone()
            },
            safe.clone(),
            Issue::NoButton,
        ),
        (
            target.clone(),
            Tab {
                selected: true,
                ..safe.clone()
            },
            Issue::Multiple,
        ),
        (
            target.clone(),
            Tab {
                id: target.id.clone(),
                ..safe.clone()
            },
            Issue::Incomplete,
        ),
        (
            Tab {
                address: Address::Unknown,
                ..target.clone()
            },
            safe.clone(),
            Issue::Unverified,
        ),
    ] {
        let mut window = Script::with([Ok(snap(&[first, second]))]);
        assert!(window.run().issues.contains(&issue));
        assert!(window.clicked.is_empty());
    }
}
#[test]
fn order_address_button_and_focus_must_survive_revalidation() {
    let start = snap(&[tab(1, "messenger.com", true), tab(2, "github.com", false)]);
    for index in 0..5 {
        let mut different = start.clone();
        match index {
            0 => different.tabs.swap(0, 1),
            1 => different.tabs[0].address = host("notmessenger.com"),
            2 => different.tabs[0].close = Some(vec![999]),
            3 => different.window = vec![55],
            _ => different.document = Some(vec![77]),
        }
        let mut w = Script::with([Ok(start.clone()), Ok(different)]);
        assert!(w.run().issues.contains(&Issue::Changed));
        assert!(w.clicked.is_empty());
    }
}
#[test]
fn dialog_timeout_failed_invoke_and_unchanged_tree_never_retry() {
    let start = snap(&[tab(1, "messenger.com", true), tab(2, "youtube.com", false)]);
    for issue in [
        Issue::Dialog,
        Issue::Timeout,
        Issue::InvokeFailed,
        Issue::Unconfirmed,
        Issue::Changed,
    ] {
        let mut w = Script::with([Ok(start.clone()), Ok(start.clone())]);
        match issue {
            Issue::InvokeFailed => w.error = Some(issue),
            Issue::Unconfirmed => (),
            _ => w.reads.push_back(Err(issue)),
        }
        let out = w.run();
        assert_eq!(out.closed, 0);
        assert!(out.issues.contains(&issue));
        assert_eq!(w.clicked, [vec![101]]);
    }
}
#[test]
fn surviving_tab_navigation_stops_the_pass() {
    let start = snap(&[
        tab(1, "messenger.com", true),
        tab(2, "github.com", false),
        tab(3, "youtube.com", false),
    ]);
    let changed = snap(&[tab(2, "facebook.com", true), tab(3, "youtube.com", false)]);
    let mut window = Script::with([Ok(start.clone()), Ok(start), Ok(changed)]);
    let out = window.run();
    assert_eq!(out.closed, 1);
    assert!(out.issues.contains(&Issue::Changed));
    assert_eq!(window.clicked, [vec![101]]);
}

#[test]
fn old_document_cannot_be_charged_to_the_next_tab() {
    let start = snap(&[tab(1, "messenger.com", true), tab(2, "github.com", false)]);
    let mut stale = snap(&[tab(2, "messenger.com", true)]);
    stale.document = start.document.clone();
    let mut window = Script::with([Ok(start.clone()), Ok(start), Ok(stale)]);
    let out = window.run();
    assert_eq!(out.closed, 0);
    assert!(out.issues.contains(&Issue::Unconfirmed));
    assert_eq!(window.clicked, [vec![101]]);
}

#[test]
fn last_tab_needs_verified_blank_and_original_host() {
    let target = tab(1, "facebook.com", true);
    let only = snap(std::slice::from_ref(&target));
    let blank = Tab {
        address: Address::Blank,
        ..tab(9, "a.test", true)
    };
    let pair = snap(&[
        Tab {
            selected: false,
            ..target.clone()
        },
        blank.clone(),
    ]);
    let mut w = Script::with([
        Ok(only.clone()),
        Ok(only.clone()),
        Ok(pair.clone()),
        Ok(pair.clone()),
        Ok(snap(&[blank])),
    ]);
    assert_eq!(w.run().closed, 1);
    assert_eq!(w.clicked, [vec![99], vec![101]]);
    let mut unknown = pair;
    unknown.tabs[0].address = Address::Unknown;
    let mut w = Script::with([Ok(only.clone()), Ok(only.clone()), Ok(unknown)]);
    assert!(w.run().issues.contains(&Issue::LastTab));
    assert_eq!(w.clicked, [vec![99]]);
    let mut w = Script::with([Ok(Snapshot {
        new_tab: None,
        ..only
    })]);
    assert!(w.run().issues.contains(&Issue::LastTab));
    assert!(w.clicked.is_empty());
}
