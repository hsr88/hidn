use anyhow::{Result, bail, ensure};
use hidn_core::{tabs::*, *};
use std::sync::LazyLock;

fn sites(s: &str) -> Sites {
    s.split_whitespace()
        .map(|name| name.parse().unwrap())
        .collect()
}
fn secret() -> Secret {
    Secret::new("test-only secret".into())
}
static USER: LazyLock<Config> =
    LazyLock::new(|| Config::new(sites("one.test two.test"), true, secret(), secret()).unwrap());

#[test]
fn password_phc_limit_and_change() {
    assert!(Config::new(Sites::new(), false, secret(), Secret::default()).is_err());
    assert!(
        Config::new(
            Sites::new(),
            false,
            Secret::new("tiny".into()),
            Secret::new("tiny".into())
        )
        .is_err()
    );
    let mut cfg = USER.clone();
    let data = toml::to_string(&cfg).unwrap();
    assert!(data.contains("$argon2id$v=19$m=65536,t=3,p=1$"));
    assert!(!data.contains(secret().as_str()));
    let mut attempts = 0;
    assert!(
        cfg.authenticate(|n| {
            attempts = n;
            Ok(Secret::default())
        })
        .is_err()
    );
    assert_eq!(attempts, ATTEMPTS);
    cfg.authenticate(|_| Ok(secret())).unwrap();
    let replacement = || Secret::new("a new test secret".into());
    assert!(cfg.change_password(replacement(), secret()).is_err());
    assert!(cfg == *USER);
    cfg.change_password(replacement(), replacement()).unwrap();
    cfg.authenticate(|_| Ok(replacement())).unwrap();
    let other = Config::new(cfg.sites.clone(), true, secret(), secret()).unwrap();
    assert_ne!(
        toml::to_string(&other).unwrap().split('$').nth(4),
        data.split('$').nth(4)
    );
    let bad: Config = toml::from_str(&data.replace("m=65536", "m=999999999")).unwrap();
    assert!(bad.validate().is_err());
    assert!(toml::from_str::<Config>(&data.replace("one.test", "ONE.TEST")).is_err());
}
#[derive(Default)]
struct Machine {
    live: Sites,
    saved: Option<Config>,
    writes: usize,
    apply_count: usize,
    deny: bool,
    corrupt: bool,
    fail_commit: bool,
}
impl Backend for Machine {
    fn check(&self, before: &Sites, _: &Sites) -> Result<()> {
        ensure!(&self.live == before, "changed");
        Ok(())
    }
    fn store(&mut self, cfg: Option<&Config>) -> Result<()> {
        if self.fail_commit && cfg.is_none_or(|c| c.pending.is_none()) {
            bail!("disk full")
        }
        self.writes += 1;
        self.saved = cfg.cloned();
        Ok(())
    }
    fn apply(&mut self, cfg: &Config) -> Result<()> {
        self.apply_count += 1;
        assert!(self.saved.as_ref() == Some(cfg));
        if self.deny {
            bail!("denied")
        }
        self.live = if self.corrupt {
            sites("unexpected.test")
        } else {
            cfg.transition()?.1
        };
        Ok(())
    }
    fn verify(&self, after: &Sites) -> Result<()> {
        ensure!(&self.live == after, "wrong rules");
        Ok(())
    }
}
#[derive(Default)]
struct Closer(Vec<Sites>);
impl TabCloser for Closer {
    fn close(&mut self, hosts: &Sites) -> Vec<BrowserResult> {
        self.0.push(hosts.clone());
        let mut outcome = Outcome::default();
        outcome.fail(Issue::Unverified);
        vec![BrowserResult {
            browser: Browser::Edge,
            outcome,
        }]
    }
}
#[test]
fn dry_runs_and_overrides() {
    let mut m = Machine::default();
    let mut tabs = Closer::default();
    let plan = Plan::new(&USER, &m.live, Command::Lock(None)).unwrap();
    assert!(plan.close_tabs);
    execute(&mut m, &mut tabs, &USER, &plan, true).unwrap();
    assert_eq!((m.writes, m.apply_count, tabs.0.len()), (0, 0, 0));
    let no = Plan::new(&USER, &m.live, Command::Lock(Some(false))).unwrap();
    execute(&mut m, &mut tabs, &USER, &no, false).unwrap();
    assert_eq!((m.writes, m.apply_count, tabs.0.len()), (2, 1, 0));
    assert!(m.saved.as_ref() == Some(&USER));
    let again = Plan::new(&USER, &m.live, Command::Lock(None)).unwrap();
    assert!(
        execute(&mut m, &mut tabs, &USER, &again, false).unwrap()[0]
            .outcome
            .partial()
    );
    assert_eq!(tabs.0.as_slice(), std::slice::from_ref(&USER.sites));
    assert_eq!(m.live, USER.sites);
    let unlock = Plan::new(&USER, &m.live, Command::Unlock).unwrap();
    execute(&mut m, &mut tabs, &USER, &unlock, true).unwrap();
    assert_eq!((m.writes, m.apply_count, tabs.0.len()), (2, 1, 1));
    let prefs = Plan::new(&USER, &m.live, Command::SetCloseTabs(false)).unwrap();
    let cfg = prefs.next.unwrap();
    assert!(
        !Plan::new(&cfg, &m.live, Command::Lock(None))
            .unwrap()
            .close_tabs
    );
    assert!(
        Plan::new(&cfg, &m.live, Command::Lock(Some(true)))
            .unwrap()
            .close_tabs
    );
}
#[test]
fn no_automation_after_failed_lock() {
    for mut machine in [
        Machine {
            deny: true,
            ..Default::default()
        },
        Machine {
            corrupt: true,
            ..Default::default()
        },
        Machine {
            fail_commit: true,
            ..Default::default()
        },
    ] {
        let mut tabs = Closer::default();
        let lock = Plan::new(&USER, &machine.live, Command::Lock(None)).unwrap();
        assert!(execute(&mut machine, &mut tabs, &USER, &lock, false).is_err());
        assert!(tabs.0.is_empty());
        let mut cfg = machine.saved.unwrap();
        assert_eq!(cfg.pending.is_none(), machine.deny);
        assert_eq!(cfg.reconcile(&machine.live).is_err(), machine.corrupt);
    }
}
#[test]
fn reset_preserves_data_on_denial() {
    let mut m = Machine {
        live: USER.sites.clone(),
        deny: true,
        ..Default::default()
    };
    let plan = Plan::new(&USER, &m.live, Command::Reset).unwrap();
    let mut tabs = Closer::default();
    assert!(execute(&mut m, &mut tabs, &USER, &plan, false).is_err());
    assert!(m.saved.as_ref() == Some(&USER));
    assert_eq!(m.live, USER.sites);
    m.deny = false;
    execute(&mut m, &mut tabs, &USER, &plan, false).unwrap();
    assert!(m.saved.is_none() && m.live.is_empty() && tabs.0.is_empty());
}
#[test]
fn crash_recovery_matches_live_rules_only() {
    let mut m = Machine {
        live: USER.sites.clone(),
        fail_commit: true,
        ..Default::default()
    };
    let add = Plan::new(&USER, &m.live, Command::Add(sites("extra.test"))).unwrap();
    assert!(execute(&mut m, &mut Closer::default(), &USER, &add, false).is_err());
    let mut staged = m.saved.unwrap();
    let mut old = staged.clone();
    old.reconcile(&USER.sites).unwrap();
    assert!(old == *USER);
    assert!(staged.reconcile(&sites("third.test")).is_err());
    staged.reconcile(&m.live).unwrap();
    assert_eq!(staged.sites, sites("one.test two.test extra.test"));
    let remove = Plan::new(&staged, &m.live, Command::Remove(staged.sites.clone())).unwrap();
    assert!(remove.after.is_empty() && !remove.close_tabs);
    assert!(Plan::new(&USER, &m.live, Command::Unlock).is_err());
}

#[test]
fn password_minimum_is_shared_without_invalidating_an_existing_password() -> Result<()> {
    let legacy = toml::to_string(&*USER)?;
    assert!(!legacy.contains("minimum") && !legacy.contains("auto_updates"));
    let old: Config = toml::from_str(&legacy)?;
    assert!(old.minimum == 10 && old.auto_updates);
    let sample = || Secret::new("ąż🌙ćø猫".to_owned());
    assert!(Config::new(Sites::new(), false, sample(), sample()).is_err());
    assert!(Config::with_minimum(Sites::new(), false, sample(), sample(), 5).is_err());
    let mut cfg = Config::with_minimum(Sites::new(), false, sample(), sample(), 6)?;
    assert!(cfg.verify_password(sample())?);
    cfg.minimum = 12;
    cfg.auto_updates = false;
    let mut cfg: Config = toml::from_str(&toml::to_string(&cfg)?)?;
    assert!(!cfg.auto_updates && cfg.minimum == 12);
    assert!(cfg.change_password(sample(), sample()).is_err());
    assert!(cfg.verify_password(sample())?);
    cfg.minimum = 33;
    assert!(cfg.validate().is_err());
    Ok(())
}
