#![forbid(unsafe_code)]
mod args;
mod output;

use anyhow::{Context, Result, ensure};
use args::{Action, Cli};
use clap::Parser;
use hidn_core::{Backend, Command, Config, Plan, execute, selection};
use hidn_windows::{Session, Store, elevated, uia};
use output::*;
use std::process::ExitCode;

const ERROR: ExitCode = ExitCode::FAILURE;
fn main() -> ExitCode {
    let args = match Cli::try_parse() {
        Ok(args) => args,
        Err(e) => {
            let code = if e.use_stderr() {
                ERROR
            } else {
                ExitCode::SUCCESS
            };
            let _ = e.print();
            return code;
        }
    };
    match run(args.action) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(2),
        Err(error) => {
            eprintln!("hidn: {error:#}");
            ERROR
        }
    }
}

fn init() -> Result<()> {
    let store = Store::local()?;
    ensure!(
        store.load()?.is_none(),
        "Already initialized. Use hidn password or hidn reset."
    );
    ensure!(
        Session::inspect()?.owner.is_none(),
        "An existing HOSTS block needs recovery. Run hidn doctor."
    );
    println!("HOSTS affects every Windows account and exposes the listed hostnames.");
    println!("The password gates Hidn commands. An administrator can edit the system manually.");
    println!(
        "Existing connections, caches, other resolvers, notifications and apps may bypass HOSTS."
    );
    println!(
        "Tab closing is a one-time attempt across open Chrome and Edge profiles on this desktop."
    );
    println!(
        "Drafts may be lost. Other tabs can remain visible. Ctrl+Shift+T or session restore can bring tabs back."
    );
    println!("Cookies and history are left alone.\n");
    show_presets()?;
    let names = prompt("Choose presets (comma or space separated, Enter for none):")?
        .split([',', ' ', '\t'])
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    let sites = selection(&[], &names)?;
    preview(&sites)?;
    let close = yes("Try closing matching tabs each time you lock? Drafts may be lost.")?;
    let (a, b) = new_password(hidn_core::DEFAULT_MINIMUM)?;
    let cfg = Config::new(sites, close, a, b)?;
    let mut guard = store.guard(true)?;
    let hosts = Session::inspect()?;
    ensure!(hosts.owner.is_none(), "HOSTS has changed. Run hidn doctor.");
    guard.save(Some(&cfg))?;
    println!("Initialized. HOSTS is unchanged.");
    if cfg.sites.is_empty() {
        println!("Use hidn add to choose hostnames.");
    }
    if hosts.conflicts(&cfg.sites) > 0 {
        eprintln!("Some entries conflict with HOSTS. Run hidn doctor before locking.");
    }
    Ok(())
}

fn status() -> Result<()> {
    let cfg = Store::local()?.load()?;
    let hosts = Session::inspect()?;
    match cfg {
        None => {
            println!("Not initialized. Run hidn init.");
            ensure!(
                hosts.owner.is_none(),
                "An orphaned Hidn block exists. See the recovery guide."
            );
        }
        Some(mut cfg) => {
            hosts.check_owner(&cfg.id)?;
            if cfg.pending.is_some() {
                println!("Interrupted operation detected. State below is read-only.");
            }
            cfg.reconcile(&hosts.sites)?;
            println!(
                "{} configured hostnames. {} managed in HOSTS.",
                cfg.sites.len(),
                hosts.sites.len()
            );
            ensure!(
                hosts.sites.is_empty() || hosts.sites == cfg.sites,
                "Inconsistent HOSTS rules. Run hidn doctor."
            );
            ensure!(
                hosts.conflicts(&hosts.sites) == 0,
                "Conflicting HOSTS rules. Run hidn doctor."
            );
            println!(
                "HOSTS rules {}.",
                if hosts.sites.is_empty() {
                    "inactive"
                } else {
                    "active"
                }
            );
            println!(
                "One-time closing on lock is {}. No tab monitoring.",
                if cfg.close_tabs {
                    "enabled"
                } else {
                    "disabled"
                }
            );
        }
    }
    Ok(())
}

fn doctor() -> Result<()> {
    let admin = elevated()?;
    println!(
        "Account    {}",
        if admin {
            "elevated, tab automation unavailable"
        } else {
            "standard token, HOSTS writes require UAC"
        }
    );
    let ui = uia::available();
    println!(
        "UIA        {}",
        if ui {
            "COM ready, windows not scanned"
        } else {
            "unavailable"
        }
    );
    let config = Store::local().and_then(|store| store.load());
    match &config {
        Ok(Some(cfg)) => {
            println!(
                "Config     validated with private ACL, {} hostnames",
                cfg.sites.len()
            );
            if cfg.pending.is_some() {
                println!("Journal    pending, next write will check recovery");
            }
        }
        Ok(None) => println!("Config     not initialized"),
        Err(e) => eprintln!("Config     {e:#}"),
    }
    let hosts = Session::inspect()?;
    println!("HOSTS      readable, {} managed names", hosts.sites.len());
    let read_only = Session::read_only()?;
    println!(
        "File       {}",
        if read_only {
            "read-only attribute set"
        } else {
            "no read-only attribute"
        }
    );
    let mut valid = ui && !admin && !read_only;
    if let Some(mut cfg) = config? {
        hosts.check_owner(&cfg.id)?;
        cfg.reconcile(&hosts.sites)?;
        let conflicts = hosts.conflicts(&cfg.sites);
        println!("Conflicts  {conflicts} external hostname overlaps");
        valid &= conflicts == 0 && (hosts.sites.is_empty() || hosts.sites == cfg.sites);
        let backup = Session::open(&cfg.id, None)?.backup_valid()?;
        println!(
            "Backup     {}",
            if backup {
                "readable, no managed block"
            } else if hosts.owner.is_some() {
                "missing for active block"
            } else {
                "none found"
            }
        );
        valid &= backup || hosts.owner.is_none();
    } else {
        ensure!(
            hosts.owner.is_none(),
            "Orphaned Hidn block. Check the recovery guide."
        );
        println!("Backup     no configuration to match");
    }
    ensure!(valid, "Review the checks above. No repairs attempted.");
    println!("No changes made. Write access can only be confirmed during an update.");
    Ok(())
}

fn run(action: Option<Action>) -> Result<bool> {
    if let Some(Action::Apply { nonce }) = action {
        hidn_windows::apply_pending(&nonce)?;
        return Ok(false);
    }
    heading();
    match action {
        None => {
            status()?;
            println!(
                "\nQuick commands    init   add   list   lock   unlock   status   doctor   --help"
            );
        }
        Some(Action::Init) => init()?,
        Some(Action::Presets) => show_presets()?,
        Some(Action::Status) => status()?,
        Some(Action::Doctor) => doctor()?,
        Some(action) => return configured(action),
    }
    Ok(false)
}

fn configured(action: Action) -> Result<bool> {
    let dry_run = matches!(
        action,
        Action::Lock { dry_run: true, .. } | Action::Unlock { dry_run: true }
    );
    let store = Store::local()?;
    let (mut guard, mut cfg) = if dry_run || matches!(action, Action::List) {
        (
            None,
            store.load()?.context("Not initialized. Run hidn init.")?,
        )
    } else {
        let lease = store.guard(false)?;
        let cfg = lease.config().context("Missing configuration")?.clone();
        (Some(lease), cfg)
    };
    if !matches!(action, Action::Lock { .. }) {
        authenticate(&cfg)?;
    }
    if matches!(action, Action::List) && cfg.pending.is_none() {
        list(&cfg.sites);
        return Ok(false);
    }
    let mut session = Session::open(&cfg.id, guard.as_mut())?;
    if cfg.pending.is_some() {
        cfg.reconcile(&session.hosts.sites)?;
        if !dry_run && !matches!(action, Action::List) {
            session.store(Some(&cfg))?;
        }
    }
    let command = match &action {
        Action::List => {
            list(&cfg.sites);
            return Ok(false);
        }
        Action::Password => {
            let (a, b) = new_password(cfg.minimum)?;
            cfg.change_password(a, b)?;
            session.store(Some(&cfg))?;
            println!("Password changed.");
            return Ok(false);
        }
        Action::Reset => {
            ensure!(
                prompt("Remove Hidn rules and delete this configuration? Type RESET to confirm:")?
                    == "RESET",
                "Cancelled"
            );
            Command::Reset
        }
        Action::Add { hosts, preset } => Command::Add(selection(hosts, preset)?),
        Action::Remove { hosts } => Command::Remove(selection(hosts, &[])?),
        Action::Settings { tabs } => {
            let enabled = tabs
                .choice()
                .context("Choose --close-tabs or --no-close-tabs")?;
            if enabled {
                ensure!(
                    yes("Try closing matching tabs across open profiles? Drafts may be lost.")?,
                    "Cancelled"
                );
            }
            Command::SetCloseTabs(enabled)
        }
        Action::Lock { tabs, .. } => Command::Lock(tabs.choice()),
        Action::Unlock { .. } => Command::Unlock,
        _ => unreachable!(),
    };
    let plan = Plan::new(&cfg, &session.hosts.sites, command)?;
    if matches!(action, Action::Add { .. } | Action::Remove { .. }) {
        let sites = &plan
            .next
            .as_ref()
            .context("Missing planned configuration")?
            .sites;
        if sites.is_empty() && !plan.before.is_empty() {
            println!("Removing the last host will also unlock HOSTS.");
        }
        preview(sites)?;
    }
    let reports = execute(&mut session, &mut uia::Automation, &cfg, &plan, dry_run)?;
    if dry_run {
        dry(&plan);
        return Ok(false);
    }
    match action {
        Action::Lock { .. } => {
            println!("HOSTS rules active for {} hostnames.", plan.after.len());
            if !plan.close_tabs {
                println!("Tab closing disabled for this run.");
            }
        }
        Action::Unlock { .. } => println!("Hidn rules removed. List retained. No tabs reopened."),
        Action::Reset => {
            println!("Hidn rules and local configuration removed. Recovery backups are retained.")
        }
        Action::Settings { .. } => println!("Tab preference saved."),
        _ => println!(
            "List saved. {} managed hostnames active in HOSTS.",
            plan.after.len()
        ),
    }
    Ok(results(&reports))
}
