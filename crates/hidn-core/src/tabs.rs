use crate::{Host, Sites};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Browser {
    Chrome,
    Edge,
}
impl Browser {
    pub fn name(self) -> &'static str {
        match self {
            Self::Chrome => "Chrome",
            Self::Edge => "Edge",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Issue {
    Unverified,
    Unsupported,
    Incomplete,
    Changed,
    Dialog,
    NoButton,
    LastTab,
    InvokeFailed,
    Unconfirmed,
    Timeout,
    Access,
    Minimized,
    Multiple,
}

#[derive(Default, Debug)]
pub struct Outcome {
    pub windows: usize,
    pub closed: usize,
    pub skipped: usize,
    pub issues: BTreeSet<Issue>,
}

impl Outcome {
    pub fn fail(&mut self, issue: Issue) {
        self.issues.insert(issue);
    }
    pub fn partial(&self) -> bool {
        !self.issues.is_empty() || self.skipped > 0
    }
}

#[derive(Debug)]
pub struct BrowserResult {
    pub browser: Browser,
    pub outcome: Outcome,
}

pub trait TabCloser {
    fn close(&mut self, sites: &Sites) -> Vec<BrowserResult>;
}

pub type Id = Vec<i32>;
pub type Scan<T> = Result<T, Issue>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Address {
    Web(Host),
    Blank,
    Unknown,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tab {
    pub id: Id,
    pub close: Option<Id>,
    pub selected: bool,
    pub address: Address,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub window: Id,
    pub document: Option<Id>,
    pub tabs: Vec<Tab>,
    pub new_tab: Option<Id>,
}

impl Snapshot {
    pub fn check(&self) -> Scan<()> {
        if self.tabs.is_empty()
            || self
                .tabs
                .iter()
                .map(|t| &t.id)
                .collect::<BTreeSet<_>>()
                .len()
                != self.tabs.len()
        {
            return Err(Issue::Incomplete);
        }
        if self.tabs.iter().filter(|t| t.selected).count() != 1 {
            return Err(Issue::Multiple);
        }
        Ok(())
    }
    fn ids(&self) -> Vec<&Id> {
        self.tabs.iter().map(|t| &t.id).collect()
    }
    fn active(&self) -> &Tab {
        self.tabs
            .iter()
            .find(|t| t.selected)
            .expect("checked snapshot")
    }
}

pub trait Window {
    fn read(&mut self) -> Scan<Snapshot>;
    /// Rebuild the live tree, compare the whole snapshot and only then invoke
    /// the specified child. The caller never passes coordinates or an index.
    fn invoke(&mut self, expected: &Snapshot, button: &Id) -> Scan<()>;
    fn wait_for_change(&self) {}
}

fn observe(window: &mut impl Window) -> Scan<Snapshot> {
    let s = window.read()?;
    s.check()?;
    Ok(s)
}

fn changed(window: &mut impl Window, before: &Snapshot) -> Scan<Snapshot> {
    for _ in 0..5 {
        window.wait_for_change();
        let now = match observe(window) {
            // Closing animations briefly expose both the departing tab and
            // the new size. Poll only the read side, never repeat Invoke.
            Err(Issue::Incomplete | Issue::Unverified) => continue,
            other => other?,
        };
        if now.window != before.window {
            return Err(Issue::Changed);
        }
        if now.ids() != before.ids() {
            if now.active().id != before.active().id
                && before.document.is_some()
                && now.document == before.document
            {
                continue;
            }
            return Ok(now);
        }
        if now.active().id != before.active().id {
            return Err(Issue::Changed);
        }
    }
    Err(Issue::Unconfirmed)
}

pub fn close_window(window: &mut impl Window, sites: &Sites, out: &mut Outcome) {
    out.windows += 1;
    if let Err(issue) = process(window, sites, out) {
        out.fail(issue);
    }
}

fn process(window: &mut impl Window, sites: &Sites, out: &mut Outcome) -> Scan<()> {
    let mut snap = observe(window)?;
    let mut originals: BTreeSet<_> = snap.tabs.iter().map(|t| t.id.clone()).collect();
    let mut created = false;
    while !originals.is_empty() {
        let Some(target) = snap.tabs.iter().find(|t| {
            originals.contains(&t.id)
                && matches!(&t.address,Address::Web(host) if sites.contains(host))
        }) else {
            break;
        };
        let id = target.id.clone();
        if snap.tabs.len() == 1 {
            if created || target.close.is_none() {
                return Err(Issue::LastTab);
            }
            window.invoke(&snap, snap.new_tab.as_ref().ok_or(Issue::LastTab)?)?;
            let next = changed(window, &snap).map_err(|e| {
                if e == Issue::Unconfirmed {
                    Issue::LastTab
                } else {
                    e
                }
            })?;
            if next.tabs.len() != 2
                || next.active().address != Address::Blank
                || next.active().id == id
                || !next
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.address == target.address && t.close == target.close)
            {
                return Err(Issue::LastTab);
            }
            created = true;
            snap = next;
            continue;
        }
        let expected: Vec<_> = snap
            .ids()
            .into_iter()
            .filter(|other| **other != id)
            .collect();
        window.invoke(&snap, target.close.as_ref().ok_or(Issue::NoButton)?)?;
        let next = changed(window, &snap)?;
        if next.ids() != expected || (!target.selected && snap.active().id != next.active().id) {
            return Err(Issue::Changed);
        }
        // A newly selected tab cannot inherit the last document's origin.
        if target.selected && snap.document.is_some() && snap.document == next.document {
            return Err(Issue::Unconfirmed);
        }
        out.closed += 1;
        // A tab which was already identifiable must not become a fresh target
        // through a concurrent navigation. A previously unknown background tab
        // can acquire a verified URL after the browser selects it.
        if (!target.selected && snap.document != next.document)
            || snap
                .tabs
                .iter()
                .filter(|t| t.id != id)
                .zip(&next.tabs)
                .any(|(old, new)| {
                    old.address != Address::Unknown
                        && new.address != Address::Unknown
                        && old.address != new.address
                })
        {
            return Err(Issue::Changed);
        }
        originals.remove(&id);
        snap = next;
    }
    let unknown = snap
        .tabs
        .iter()
        .filter(|t| t.address == Address::Unknown)
        .count();
    out.skipped += unknown;
    if unknown > 0 {
        out.fail(Issue::Unverified);
    }
    Ok(())
}
