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
struct FakeStartup(Cell<StartupState>);
impl Startup for FakeStartup {
    fn startup_state(&self) -> Result<StartupState> {
        Ok(self.0.get())
    }
    fn set(&self, value: bool) -> Result<()> {
        self.0.set(if value {
            StartupState::Current
        } else {
            StartupState::Off
        });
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
        minimum: None,
        auto_updates: None,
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
    assert!(!f.state.saved.close_tabs && f.startup.startup_state()? == StartupState::Off);
    Ok(())
}

#[test]
fn stale_startup_requires_an_explicit_authorized_repair() -> Result<()> {
    let mut f = Fixture::new()?;
    f.startup.0.set(StartupState::Other);
    let save = |ticket, startup| Action::Preferences {
        ticket,
        startup,
        close: false,
        minimum: None,
        auto_updates: None,
        password: None,
    };
    assert!(f.run(save(random_id(), Some(true))).is_err());
    let first = f.open(Scope::Settings)?;
    assert_eq!(first.startup, Some(StartupState::Other));
    f.run(save(first.ticket.unwrap(), None))?;
    assert_eq!(f.startup.startup_state()?, StartupState::Other);
    let ticket = f.open(Scope::Settings)?.ticket.unwrap();
    let result = f.run(save(ticket, Some(true)))?;
    assert!(result.warning.is_none());
    assert_eq!(f.startup.startup_state()?, StartupState::Current);
    assert!(f.state.rules.is_empty());
    Ok(())
}

#[test]
fn settings_share_new_password_and_partial_scan_does_not_remove_block() -> Result<()> {
    let mut f = Fixture::new()?;
    let settings = f.open(Scope::Settings)?;
    assert!(settings.sites.is_none() && settings.startup == Some(StartupState::Off));
    let new = Secret::new(random_id());
    f.run(Action::Preferences {
        ticket: settings.ticket.unwrap(),
        close: true,
        startup: Some(true),
        minimum: None,
        auto_updates: None,
        password: Some(Password {
            first: new.clone(),
            second: new.clone(),
        }),
    })?;
    assert_eq!(f.startup.startup_state()?, StartupState::Current);
    assert!(f.open(Scope::Websites).is_err());
    f.state.saved.authenticate(|_| Ok(new.clone()))?;
    let view = f.run(Action::Lock)?;
    assert!(view.locked && view.partial && view.closed == Some(1));
    f.state.refuse = true;
    assert!(f.run(Action::Unlock { password: new }).is_err());
    assert!(!f.state.rules.is_empty() && f.state.saved.pending.is_none());
    Ok(())
}

#[test]
fn clearing_the_last_site_saves_an_empty_list_and_lifts_the_block() -> Result<()> {
    for locked in [false, true] {
        let mut f = Fixture::new()?;
        if locked {
            f.run(Action::Lock)?;
        }
        let ticket = f.open(Scope::Websites)?.ticket.unwrap();
        let cleared = f.run(Action::Replace {
            ticket,
            sites: vec![],
        })?;
        assert!(cleared.ready && !cleared.locked && cleared.count == 0);
        assert!(f.state.saved.pending.is_none() && f.state.rules.is_empty());
        f.engine = Engine::default();
        let reopened = f.open(Scope::Websites)?;
        assert_eq!(reopened.sites, Some(Sites::new()));
        assert!(f.run(Action::Lock).is_err());
    }
    Ok(())
}

#[test]
fn clearing_locked_sites_requires_a_valid_grant_and_windows_approval() -> Result<()> {
    let mut f = Fixture::new()?;
    f.run(Action::Lock)?;
    let original = f.state.saved.clone();
    let clear = |ticket| Action::Replace {
        ticket,
        sites: vec![],
    };
    assert!(f.run(clear(random_id())).is_err());
    let wrong = f.open(Scope::Settings)?.ticket.unwrap();
    assert!(f.run(clear(wrong)).is_err());
    let ticket = f.open(Scope::Websites)?.ticket.unwrap();
    f.state.refuse = true;
    assert!(f.run(clear(ticket.clone())).is_err());
    assert!(f.state.saved == original && f.state.rules == original.sites);
    f.state.refuse = false;
    assert!(f.run(clear(ticket)).is_err());
    let fresh = f.open(Scope::Websites)?.ticket.unwrap();
    assert!(!f.run(clear(fresh))?.locked);
    Ok(())
}

#[test]
fn shorter_password_and_background_check_preferences_are_authorized() -> Result<()> {
    let mut f = Fixture::new()?;
    f.run(Action::Lock)?;
    let rules = f.state.rules.clone();
    let pass = Secret::new(random_id()[..6].to_owned());
    let save = |ticket, minimum, auto_updates| Action::Preferences {
        ticket,
        close: false,
        startup: None,
        minimum: Some(minimum),
        auto_updates,
        password: Some(Password {
            first: pass.clone(),
            second: pass.clone(),
        }),
    };
    let grant = f.open(Scope::Settings)?;
    assert_eq!(grant.minimum, Some(10));
    let ticket = grant.ticket.unwrap();
    assert!(f.run(save(ticket.clone(), 5, None)).is_err());
    if !cfg!(feature = "installed") {
        assert!(f.run(save(ticket.clone(), 6, Some(false))).is_err());
    }
    assert!(f.state.saved.minimum == 10 && f.state.saved.auto_updates);
    let result = f.run(save(
        ticket,
        6,
        cfg!(feature = "installed").then_some(false),
    ))?;
    assert!(result.locked && f.state.rules == rules && result.minimum.is_none());
    assert_eq!(f.state.saved.minimum, 6);
    assert_eq!(f.state.saved.auto_updates, !cfg!(feature = "installed"));
    assert!(f.open(Scope::Settings).is_err());
    f.state.saved.authenticate(|_| Ok(pass.clone()))?;
    assert!(!f.run(Action::Unlock { password: pass })?.locked);
    Ok(())
}
