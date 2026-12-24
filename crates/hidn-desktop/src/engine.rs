use anyhow::{Context, Result, ensure};
use hidn_core::{
    Backend, Command, Config, Host, MAX_SITES, Plan, Secret, Sites, execute, random_id,
    tabs::{BrowserResult, TabCloser},
};
use hidn_windows::{Session, Store, uia};
use serde::{Deserialize, Serialize};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const EDIT_TIME: Duration = Duration::from_secs(180);
const EXPIRED: &str =
    "The list or settings may have changed. Go back and enter your password again.";
const BUSY: &str = "Hidn is busy. Wait for the current change to finish.";
const INCONSISTENT: &str =
    "Hidn couldn’t verify the rules. Check the Windows hosts file before sharing this PC.";

#[derive(Deserialize)]
pub struct Password {
    first: Secret,
    second: Secret,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Websites,
    Settings,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Status {
        #[serde(default, rename = "checkStartup")]
        check_startup: bool,
    },
    Initialize {
        minimum: u8,
        password: Password,
        sites: Vec<String>,
        startup: bool,
    },
    Lock,
    Unlock {
        password: Secret,
    },
    Open {
        scope: Scope,
        password: Secret,
    },
    Replace {
        ticket: String,
        sites: Vec<String>,
    },
    Preferences {
        ticket: String,
        close: bool,
        startup: Option<bool>,
        password: Option<Password>,
        minimum: Option<u8>,
        #[serde(rename = "autoUpdates")]
        auto_updates: Option<bool>,
    },
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    ready: bool,
    installed: bool,
    minimum: Option<u8>,
    auto_updates: Option<bool>,
    count: usize,
    locked: bool,
    close: bool,
    sites: Option<Sites>,
    startup: Option<StartupState>,
    ticket: Option<String>,
    closed: Option<usize>,
    pub partial: bool,
    warning: Option<&'static str>,
}

impl View {
    fn current(config: &Config, actual: &Sites) -> Result<Self> {
        ensure!(actual.is_empty() || actual == &config.sites, INCONSISTENT);
        Ok(Self {
            ready: true,
            installed: cfg!(feature = "installed"),
            count: config.sites.len(),
            locked: !actual.is_empty(),
            close: config.close_tabs,
            ..Self::default()
        })
    }

    fn report(&mut self, reports: &[BrowserResult]) {
        if !reports.is_empty() {
            self.closed = Some(reports.iter().map(|r| r.outcome.closed).sum());
            self.partial = reports.iter().any(|r| r.outcome.partial());
        }
    }
}

fn names(input: Vec<String>) -> Result<Sites> {
    ensure!(input.len() <= MAX_SITES, "Choose at most 2,048 addresses.");
    input
        .into_iter()
        .map(|s| s.parse::<Host>().context("Enter a valid website address."))
        .collect()
}

fn authenticate(cfg: &Config, password: Secret) -> Result<()> {
    ensure!(
        cfg.verify_password(password)?,
        "Incorrect password. Try again."
    );
    Ok(())
}

// The webview gets a scoped ticket, never a stored password or verifier. A CLI
// edit or change to the active rules invalidates an outstanding edit.
struct Grant {
    ticket: String,
    issued: Instant,
    epoch: usize,
    scope: Scope,
    config: Config,
    locked: bool,
}

impl Grant {
    fn check(
        &self,
        ticket: &str,
        scope: Scope,
        config: &Config,
        locked: bool,
        epoch: usize,
    ) -> Result<()> {
        ensure!(
            self.ticket == ticket
                && self.scope == scope
                && self.epoch == epoch
                && self.issued.elapsed() < EDIT_TIME
                && &self.config == config
                && self.locked == locked,
            EXPIRED
        );
        Ok(())
    }
}

#[derive(Default)]
pub struct Engine {
    operation: Mutex<Option<Grant>>,
    epoch: AtomicUsize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupState {
    #[default]
    Off,
    Current,
    Other,
}

pub trait Startup {
    fn startup_state(&self) -> Result<StartupState>;
    fn set(&self, value: bool) -> Result<()>;
}

fn apply_startup(startup: &impl Startup, requested: Option<bool>, view: &mut View) {
    if let Some(value) = requested {
        let expected = if value {
            StartupState::Current
        } else {
            StartupState::Off
        };
        let matches = || startup.startup_state().ok() == Some(expected);
        let changed = matches() || (startup.set(value).is_ok() && matches());
        if !changed {
            view.warning = Some(
                "Your Hidn settings were saved, but Windows couldn’t update startup. Check Settings.",
            );
        }
    }
}

fn status() -> Result<View> {
    let store = Store::local()?;
    let Some(mut config) = store.load()? else {
        return Ok(View::default());
    };
    let actual = Session::inspect().context(INCONSISTENT)?;
    actual.check_owner(&config.id).context(INCONSISTENT)?;
    config.reconcile(&actual.sites).context(INCONSISTENT)?;
    ensure!(actual.conflicts(&actual.sites) == 0, INCONSISTENT);
    View::current(&config, &actual.sites)
}

fn run_change(
    backend: &mut impl Backend,
    tabs: &mut impl TabCloser,
    cfg: &Config,
    actual: &Sites,
    command: Command,
) -> Result<View> {
    let plan = Plan::new(cfg, actual, command).context(INCONSISTENT)?;
    let next = plan.next.as_ref().context("Missing settings")?;
    let reports = execute(backend, tabs, cfg, &plan, false)
        .context("Couldn’t confirm the change. Approve Windows access from this account and check the rules before sharing.")?;
    let mut view = View::current(next, &plan.after)?;
    view.report(&reports);
    Ok(view)
}

impl Engine {
    pub fn forget(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut grant) = self.operation.try_lock() {
            *grant = None;
        }
    }

    #[cfg(feature = "installed")]
    pub fn when_idle(
        &self,
        task: impl FnOnce() -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let _guard = self.operation.try_lock().map_err(|_| BUSY)?;
        task()
    }

    pub fn busy(&self) -> bool {
        self.operation.try_lock().is_err()
    }

    pub fn dispatch(&self, action: Action, startup: &impl Startup) -> Result<View> {
        if let Action::Status { check_startup } = action {
            let mut view = status()?;
            if check_startup
                && view.ready
                && startup.startup_state().ok() == Some(StartupState::Other)
            {
                view.warning =
                    Some("Windows has an old startup path for Hidn. Open Settings to fix it.");
            }
            return Ok(view);
        }
        let mut grant = self
            .operation
            .try_lock()
            .map_err(|_| anyhow::anyhow!(BUSY))?;
        let epoch = self.epoch.load(Ordering::SeqCst);
        if grant
            .as_ref()
            .is_some_and(|g| g.issued.elapsed() >= EDIT_TIME || g.epoch != epoch)
        {
            *grant = None;
        }
        if let Action::Initialize {
            minimum,
            password,
            sites,
            startup: enabled,
        } = action
        {
            let sites = names(sites)?;
            ensure!(!sites.is_empty(), "Choose at least one website.");
            let config =
                Config::with_minimum(sites, false, password.first, password.second, minimum)?;
            let mut guard = Store::local()?
                .guard(true)
                .context("Hidn may already be set up. Reopen the window to check.")?;
            ensure!(
                Session::inspect().context(INCONSISTENT)?.owner.is_none(),
                INCONSISTENT
            );
            guard
                .save(Some(&config))
                .context("Couldn’t save your setup. Check your Windows account.")?;
            let mut view = View::current(&config, &Sites::new())?;
            apply_startup(startup, Some(enabled), &mut view);
            return Ok(view);
        }

        let mut guard = Store::local()?
            .guard(false)
            .context("Reopen Hidn after any other changes have finished.")?;
        let cfg = guard.config().context("Please set up Hidn first.")?.clone();
        let mut session = Session::open(&cfg.id, Some(&mut guard)).context(INCONSISTENT)?;
        let actual = session.hosts.sites.clone();
        ensure!(session.hosts.conflicts(&actual) == 0, INCONSISTENT);
        Editor {
            engine: self,
            epoch,
            grant: &mut grant,
            startup,
        }
        .change(action, cfg, actual, &mut session, &mut uia::Automation)
    }
}

struct Editor<'a, S> {
    engine: &'a Engine,
    epoch: usize,
    grant: &'a mut Option<Grant>,
    startup: &'a S,
}

impl<S: Startup> Editor<'_, S> {
    fn change(
        self,
        action: Action,
        mut cfg: Config,
        actual: Sites,
        session: &mut impl Backend,
        tabs: &mut impl TabCloser,
    ) -> Result<View> {
        let Self {
            engine,
            epoch,
            grant,
            startup,
        } = self;
        let interrupted = cfg.pending.is_some();
        cfg.reconcile(&actual).context(INCONSISTENT)?;
        let mut view = View::current(&cfg, &actual)?;
        let command = match action {
            Action::Open { scope, password } => {
                *grant = None;
                authenticate(&cfg, password)?;
                ensure!(epoch == engine.epoch.load(Ordering::SeqCst), EXPIRED);
                let ticket = random_id();
                view.ticket = Some(ticket.clone());
                match scope {
                    Scope::Websites => view.sites = Some(cfg.sites.clone()),
                    Scope::Settings => {
                        view.startup = startup.startup_state().ok();
                        view.minimum = Some(cfg.minimum);
                        if cfg!(feature = "installed") {
                            view.auto_updates = Some(cfg.auto_updates);
                        }
                    }
                }
                *grant = Some(Grant {
                    ticket,
                    issued: Instant::now(),
                    epoch,
                    scope,
                    config: cfg,
                    locked: view.locked,
                });
                return Ok(view);
            }
            Action::Preferences {
                ticket,
                close,
                startup: requested,
                minimum,
                auto_updates,
                password,
            } => {
                grant.as_ref().context(EXPIRED)?.check(
                    &ticket,
                    Scope::Settings,
                    &cfg,
                    view.locked,
                    epoch,
                )?;
                if let Some(minimum) = minimum {
                    hidn_core::check_minimum(minimum)?;
                    cfg.minimum = minimum;
                }
                if let Some(enabled) = auto_updates {
                    ensure!(cfg!(feature = "installed"), "Portable uses manual updates.");
                    cfg.auto_updates = enabled;
                }
                if let Some(p) = password {
                    cfg.change_password(p.first, p.second)?;
                }
                cfg.close_tabs = close;
                session
                    .store(Some(&cfg))
                    .context("Couldn’t save settings. Reopen Hidn and try again.")?;
                *grant = None;
                view.close = close;
                apply_startup(startup, requested, &mut view);
                return Ok(view);
            }
            Action::Replace { ticket, sites } => {
                grant.as_ref().context(EXPIRED)?.check(
                    &ticket,
                    Scope::Websites,
                    &cfg,
                    view.locked,
                    epoch,
                )?;
                Command::Replace(names(sites)?)
            }
            Action::Lock => {
                ensure!(!cfg.sites.is_empty(), "Add a website before locking.");
                Command::Lock(None)
            }
            Action::Unlock { password } => {
                authenticate(&cfg, password)?;
                Command::Unlock
            }
            _ => unreachable!(),
        };
        *grant = None;
        if interrupted {
            session.store(Some(&cfg)).context(INCONSISTENT)?;
        }
        run_change(session, tabs, &cfg, &actual, command)
    }
}
