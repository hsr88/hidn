use super::*;
use hidn_core::tabs::{Browser, Issue, Outcome};
use std::cell::Cell;

struct Memory {
    saved: Config,
    rules: Sites,
    refuse: bool,
}
impl Backend for Memory {
    fn check(&self, before: &Sites, _: &Sites) -> Result<()> {
        ensure!(*before == self.rules, "Changed state");
        Ok(())
    }
    fn store(&mut self, cfg: Option<&Config>) -> Result<()> {
        self.saved = cfg.context("Unexpected deletion")?.clone();
        Ok(())
    }
    fn apply(&mut self, pending: &Config) -> Result<()> {
        ensure!(!self.refuse, "Simulated UAC refusal");
        self.rules = pending.transition()?.1;
        Ok(())
    }
    fn verify(&self, expected: &Sites) -> Result<()> {
        ensure!(self.rules == *expected, "Unexpected rules");
        Ok(())
    }
}
#[derive(Default)]
struct FakeStartup(Cell<bool>);
impl Startup for FakeStartup {
    fn enabled(&self) -> Result<bool> {
        Ok(self.0.get())
    }
    fn set(&self, value: bool) -> Result<()> {
        self.0.set(value);
        Ok(())
    }
}
struct BrowserFixture;
impl TabCloser for BrowserFixture {
    fn close(&mut self, _: &Sites) -> Vec<BrowserResult> {
        let mut outcome = Outcome {
            closed: 1,
            ..Default::default()
        };
        outcome.fail(Issue::Unverified);
        vec![BrowserResult {
            browser: Browser::Edge,
            outcome,
        }]
    }
}
struct Fixture {
    state: Memory,
    startup: FakeStartup,
    engine: Engine,
    pass: Secret,
}

impl Fixture {
    fn new() -> Result<Self> {
        let pass = Secret::new(random_id());
        let saved = Config::new(
            names(vec!["example.test".into()])?,
            false,
            pass.clone(),
            pass.clone(),
        )?;
        Ok(Self {
            state: Memory {
                saved,
                rules: Sites::new(),
                refuse: false,
            },
            startup: FakeStartup::default(),
            engine: Engine::default(),
            pass,
        })
    }
    fn run(&mut self, action: Action) -> Result<View> {
        let engine = &self.engine;
        let mut grant = engine.operation.lock().unwrap();
        Editor {
            engine,
            epoch: engine.epoch.load(Ordering::SeqCst),
            grant: &mut grant,
            startup: &self.startup,
        }
        .change(
            action,
            self.state.saved.clone(),
            self.state.rules.clone(),
            &mut self.state,
            &mut BrowserFixture,
        )
    }
    fn open(&mut self, scope: Scope) -> Result<View> {
        self.run(Action::Open {
            scope,
            password: self.pass.clone(),
        })
    }
}

#[test]
fn shared_password_and_persistent_rules_survive_reopening() -> Result<()> {
    let mut f = Fixture::new()?;
    let locked = f.run(Action::Lock)?;
    assert!(locked.locked && locked.sites.is_none() && locked.ticket.is_none());
    f.engine = Engine::default();
    assert!(View::current(&f.state.saved, &f.state.rules)?.locked);
    assert!(
        f.run(Action::Unlock {
            password: Secret::new(random_id())
        })
        .is_err()
    );
    assert!(!f.state.rules.is_empty());
    let edit = f.open(Scope::Websites)?;
    assert!(edit.sites.as_ref() == Some(&f.state.saved.sites));
    let ticket = edit.ticket.unwrap();
    let changed = f.run(Action::Replace {
        ticket: ticket.clone(),
        sites: vec!["MAIL.test".into(), "mail.test".into()],
    })?;
    assert!(changed.locked && changed.count == 1 && changed.sites.is_none());
    assert_eq!(f.state.saved.sites, f.state.rules);
    assert!(
        f.run(Action::Replace {
            ticket,
            sites: vec![]
        })
        .is_err()
    );
    assert!(
        !f.run(Action::Unlock {
            password: f.pass.clone()
        })?
        .locked
    );
    assert!(f.state.rules.is_empty() && f.state.saved.sites.len() == 1);
    Ok(())
}

#[test]
fn wrong_scope_stale_and_expired_tickets_cannot_change_settings() -> Result<()> {
    let mut f = Fixture::new()?;
    let save = |ticket| Action::Preferences {
        ticket,
        close: true,
        startup: Some(true),
        password: None,
    };
    assert!(
        f.run(Action::Open {
            scope: Scope::Websites,
            password: Secret::new(random_id())
        })
        .is_err()
    );
    assert!(f.run(save(random_id())).is_err());
    let key = f.open(Scope::Websites)?.ticket.unwrap();
    assert!(f.run(save(key)).is_err());
    let key = f.open(Scope::Settings)?.ticket.unwrap();
    f.engine.forget();
    assert!(f.run(save(key)).is_err());
    let key = f.open(Scope::Settings)?.ticket.unwrap();
    f.engine.operation.lock().unwrap().as_mut().unwrap().issued -= EDIT_TIME;
    assert!(f.run(save(key)).is_err());
    let key = f.open(Scope::Settings)?.ticket.unwrap();
    f.state.saved.sites.insert("new.test".parse()?);
    assert!(f.run(save(key)).is_err());
    assert!(!f.state.saved.close_tabs && !f.startup.enabled()?);
    Ok(())
}

#[test]
fn settings_share_new_password_and_partial_scan_does_not_remove_block() -> Result<()> {
    let mut f = Fixture::new()?;
    let settings = f.open(Scope::Settings)?;
    assert!(settings.sites.is_none() && settings.startup == Some(false));
    let new = Secret::new(random_id());
    f.run(Action::Preferences {
        ticket: settings.ticket.unwrap(),
        close: true,
        startup: Some(true),
        password: Some(Password {
            first: new.clone(),
            second: new.clone(),
        }),
    })?;
    assert!(f.startup.enabled()?);
    assert!(f.open(Scope::Websites).is_err());
    f.state.saved.authenticate(|_| Ok(new.clone()))?;
    let view = f.run(Action::Lock)?;
    assert!(view.locked && view.partial && view.closed == Some(1));
    f.state.refuse = true;
    assert!(f.run(Action::Unlock { password: new }).is_err());
    assert!(!f.state.rules.is_empty() && f.state.saved.pending.is_none());
    Ok(())
}
