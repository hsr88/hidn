use super::*;
use hidn_core::{tabs::*, *};
use std::sync::LazyLock;
use tempfile::tempdir;
fn sites(s: &str) -> Sites {
    s.split_whitespace()
        .map(|name| name.parse().unwrap())
        .collect()
}
static USER: LazyLock<Config> = LazyLock::new(|| {
    let p = || Secret::new("temporary setup".into());
    Config::new(sites("one.test two.test"), false, p(), p()).unwrap()
});
struct NoUi;
impl TabCloser for NoUi {
    fn close(&mut self, _: &Sites) -> Vec<BrowserResult> {
        panic!("Unexpected browser scan")
    }
}

#[test]
fn config_acl_init_locks_and_tamper_detection() -> Result<()> {
    let temp = tempdir()?;
    let store = || Store {
        dir: temp.path().join("Hidn"),
    };
    assert!(store().load()?.is_none());
    assert!(!store().dir.exists());
    assert!(store().guard(false).is_err());
    let mut lease = store().guard(true)?;
    lease.save(Some(&USER))?;
    assert!(store().guard(false).is_err());
    assert!(store().load()?.as_ref() == Some(&USER));
    drop(lease);
    assert!(store().guard(true).is_err());
    let mut held = store().guard(false)?;
    let path = store().dir.join("config.toml");
    let mut modified = USER.clone();
    modified.close_tabs = true;
    fs::write(&path, toml::to_string(&modified)?)?;
    assert!(held.save(Some(&USER)).is_err());
    fs::write(&path, "invalid")?;
    assert!(store().load().is_err());
    let unsafe_dir = temp.path().join("ordinary");
    fs::create_dir(&unsafe_dir)?;
    assert!((Store { dir: unsafe_dir }).load().is_err());
    Ok(())
}

#[test]
fn roundtrip_and_unlock_keep_external_changes() -> Result<()> {
    let temp = tempdir()?;
    let store = || Store {
        dir: temp.path().join("Hidn"),
    };
    let mut lease = store().guard(true)?;
    lease.save(Some(&USER))?;
    let path = temp.path().join("hosts");
    let original = b"# Original comment \xf3\r\n127.0.0.1 localhost\r\n::1 localhost";
    fs::write(&path, original)?;
    let mut run = |cmd: Command, dry: bool| -> Result<Sites> {
        let cfg = lease.config().unwrap().clone();
        let mut backend = Session::at(path.clone(), &cfg.id, Some(&mut lease))?;
        let plan = Plan::new(&cfg, &backend.hosts.sites, cmd)?;
        execute(&mut backend, &mut NoUi, &cfg, &plan, dry)?;
        Ok(Hosts::parse(&fs::read(&path)?)?.sites)
    };
    assert!(run(Command::Lock(Some(true)), true)?.is_empty());
    assert_eq!(fs::read(&path)?, original);
    assert!(!backup_path(&path, &USER.id)?.exists());
    assert_eq!(run(Command::Lock(None), false)?, USER.sites);
    let first = fs::read(&path)?;
    assert!(first.ends_with(original));
    assert_eq!(run(Command::Lock(None), false)?, USER.sites);
    assert_eq!(fs::read(&path)?, first);
    // Desktop submits a whole edited list. This must remain compatible with
    // subsequent incremental CLI changes, without unlocking between saves.
    let updated = sites("one.test four.test");
    assert_eq!(run(Command::Replace(updated.clone()), false)?, updated);
    assert_eq!(store().load()?.unwrap().sites, updated);
    assert_eq!(
        run(Command::Replace(USER.sites.clone()), false)?,
        USER.sites
    );
    assert_eq!(run(Command::Add(sites("third.test")), false)?.len(), 3);
    assert_eq!(
        run(Command::Remove(sites("two.test")), false)?,
        sites("one.test third.test")
    );
    let extra = b"\n192.0.2.1 new.test # other app\n";
    OpenOptions::new()
        .append(true)
        .open(&path)?
        .write_all(extra)?;
    assert!(run(Command::Unlock, false)?.is_empty());
    assert!(run(Command::Unlock, false)?.is_empty());
    let combined = [&original[..], &extra[..]].concat();
    assert_eq!(fs::read(&path)?, combined);
    assert_eq!(fs::read(backup_path(&path, &USER.id)?)?, original);
    assert!(Session::at(path.clone(), &USER.id, None)?.backup_valid()?);
    run(Command::Lock(None), false)?;
    // Saving an empty Desktop list removes the last active rule, even after reopening.
    assert_eq!(
        run(Command::Replace(sites("last.test")), false)?,
        sites("last.test")
    );
    assert!(run(Command::Replace(Sites::new()), false)?.is_empty());
    assert_eq!(fs::read(&path)?, combined);
    let reopened = store().load()?.unwrap();
    assert!(reopened.sites.is_empty() && reopened.pending.is_none());
    assert_eq!(reopened.id, USER.id);
    assert_eq!(run(Command::Add(USER.sites.clone()), false)?, Sites::new());
    run(Command::Lock(None), false)?;
    assert!(run(Command::Reset, false)?.is_empty());
    assert_eq!(fs::read(&path)?, combined);
    assert!(store().load()?.is_none());
    Ok(())
}
fn staged() -> Config {
    let mut cfg = USER.clone();
    cfg.pending = Some(Pending {
        nonce: random_id(),
        change: Change::Lock,
    });
    cfg
}
#[test]
fn detects_concurrent_edits_and_sharing_violations() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("hosts");
    fs::write(&path, b"# start")?;
    let backend = Session::at(path.clone(), &USER.id, None)?;
    fs::write(&path, b"# later")?;
    assert!(backend.check(&Sites::new(), &USER.sites).is_err());
    let writer = OpenOptions::new().write(true).share_mode(0).open(&path)?;
    assert!(apply_at(&path, &staged()).is_err());
    drop(writer);
    assert_eq!(fs::read(&path)?, b"# later");
    fs::hard_link(&path, dir.path().join("other"))?;
    assert!(apply_at(&path, &staged()).is_err());
    Ok(())
}

#[test]
fn read_only_and_conflicting_hosts_stop_before_staging() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("hosts");
    let mut lease = Store {
        dir: temp.path().join("Hidn"),
    }
    .guard(true)?;
    lease.save(Some(&USER))?;
    for data in ["127.0.0.1 alias.test ONE.TEST.\n", "# read-only\n"] {
        fs::write(&path, data)?;
        let ordinary = fs::metadata(&path)?.permissions();
        if data.starts_with('#') {
            let mut protected = ordinary.clone();
            protected.set_readonly(true);
            fs::set_permissions(&path, protected)?;
        }
        let mut backend = Session::at(path.clone(), &USER.id, Some(&mut lease))?;
        let lock = Plan::new(&USER, &backend.hosts.sites, Command::Lock(Some(true)))?;
        assert!(execute(&mut backend, &mut NoUi, &USER, &lock, false).is_err());
        assert!(lease.config() == Some(&USER));
        assert!(!backup_path(&path, &USER.id)?.exists());
        assert_eq!(fs::read_to_string(&path)?, data);
        fs::set_permissions(&path, ordinary)?;
    }
    Ok(())
}

#[test]
fn rollback_only_if_still_our_update() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("hosts");
    let original = b"# keep this\n";
    fs::write(&path, original)?;
    let rejected = write_checked(&path, &staged(), |_| bail!("injected verification failure"));
    assert!(rejected.unwrap_err().to_string().contains("injected"));
    assert_eq!(fs::read(&path)?, original);
    let rejected = write_checked(&path, &staged(), |_| {
        fs::write(&path, b"# third party change")?;
        bail!("concurrent modification")
    });
    assert!(rejected.is_err());
    assert_eq!(fs::read(&path)?, b"# third party change");
    assert_eq!(fs::read(backup_path(&path, &USER.id)?)?, original);
    Ok(())
}
