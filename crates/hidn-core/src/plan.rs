use crate::{
    Change, Config, MAX_SITES, Pending, Sites, random_id,
    tabs::{BrowserResult, TabCloser},
};
use anyhow::{Result, ensure};

#[derive(Clone)]
pub enum Command {
    Lock(Option<bool>),
    Unlock,
    Add(Sites),
    Remove(Sites),
    Replace(Sites),
    Reset,
    SetCloseTabs(bool),
}

pub struct Plan {
    pub before: Sites,
    pub after: Sites,
    pub next: Option<Config>,
    pub close_tabs: bool,
    pub change: Option<Change>,
}

impl Plan {
    pub fn new(current: &Config, actual: &Sites, cmd: Command) -> Result<Self> {
        ensure!(
            current.pending.is_none(),
            "Reconcile the pending update first"
        );
        ensure!(
            actual.is_empty() || actual == &current.sites,
            "HOSTS differs from the configuration. Run hidn doctor."
        );
        let mut next = current.clone();
        let mut after = actual.clone();
        let mut close_tabs = false;
        let reset = matches!(cmd, Command::Reset);
        match cmd {
            Command::Lock(choice) => {
                ensure!(
                    !current.sites.is_empty(),
                    "No sites configured. Run hidn add first."
                );
                after = current.sites.clone();
                close_tabs = choice.unwrap_or(current.close_tabs);
            }
            Command::Unlock | Command::Reset => after.clear(),
            Command::Add(sites) => next.sites.extend(sites),
            Command::Remove(sites) => next.sites.retain(|s| !sites.contains(s)),
            Command::Replace(sites) => next.sites = sites,
            Command::SetCloseTabs(enabled) => next.close_tabs = enabled,
        }
        ensure!(next.sites.len() <= MAX_SITES, "Too many hostnames");
        if !actual.is_empty() && next.sites != current.sites {
            after = next.sites.clone();
        }
        let change = if after == *actual {
            None
        } else if actual.is_empty() {
            Some(Change::Lock)
        } else if next.sites != current.sites {
            Some(Change::Replace(after.clone()))
        } else {
            Some(Change::Unlock)
        };
        Ok(Self {
            before: actual.clone(),
            after,
            next: (!reset).then_some(next),
            close_tabs,
            change,
        })
    }
}

pub trait Backend {
    /// Compare the full file to the last snapshot and check for conflicting entries.
    fn check(&self, before: &Sites, after: &Sites) -> Result<()>;
    fn store(&mut self, config: Option<&Config>) -> Result<()>;
    fn apply(&mut self, pending: &Config) -> Result<()>;
    fn verify(&self, expected: &Sites) -> Result<()>;
}

pub fn execute(
    backend: &mut impl Backend,
    tabs: &mut impl TabCloser,
    current: &Config,
    plan: &Plan,
    dry_run: bool,
) -> Result<Vec<BrowserResult>> {
    backend.check(&plan.before, &plan.after)?;
    if dry_run {
        return Ok(Vec::new());
    }
    if let Some(change) = &plan.change {
        let mut staged = current.clone();
        staged.pending = Some(Pending {
            nonce: random_id(),
            change: change.clone(),
        });
        staged.validate()?;
        let (before, after) = staged.transition()?;
        ensure!(
            before == plan.before && after == plan.after,
            "Invalid transition"
        );
        backend.store(Some(&staged))?;
        if let Err(err) = backend
            .apply(&staged)
            .and_then(|_| backend.verify(&plan.after))
        {
            // A denied elevation is safe to unwind. If a replacement may have
            // completed, retain the journal so the next run can inspect HOSTS.
            if backend.verify(&plan.before).is_ok() {
                backend.store(Some(current))?;
            }
            return Err(err);
        }
    } else {
        backend.verify(&plan.after)?;
    }
    if plan.change.is_some() || plan.next.as_ref() != Some(current) {
        backend.store(plan.next.as_ref())?;
    }
    if plan.close_tabs {
        Ok(tabs.close(&plan.after))
    } else {
        Ok(Vec::new())
    }
}
