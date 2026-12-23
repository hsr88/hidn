use anyhow::{Result, bail, ensure};
use hidn_core::{
    Config, Plan, Secret, Sites, presets,
    tabs::{BrowserResult, Issue},
};
use std::io::{self, IsTerminal, Write};

pub fn heading() {
    let title = concat!("hidn ", env!("CARGO_PKG_VERSION"));
    if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        anstream::println!("\x1b[38;2;198;244;50m{title}\x1b[0m\n");
    } else {
        println!("{title}\n");
    }
}

pub fn prompt(question: &str) -> Result<String> {
    ensure!(
        io::stdin().is_terminal(),
        "Confirmation requires an interactive terminal"
    );
    eprint!("{question} ");
    io::stderr().flush()?;
    let mut line = String::new();
    ensure!(io::stdin().read_line(&mut line)? > 0, "Cancelled");
    Ok(line.trim().to_owned())
}
pub fn yes(question: &str) -> Result<bool> {
    match prompt(&format!("{question} [y/N]"))?
        .to_ascii_lowercase()
        .as_str()
    {
        "yes" | "y" => Ok(true),
        "" | "n" | "no" => Ok(false),
        _ => bail!("Expected yes or no. Cancelled."),
    }
}

fn password(question: &str) -> Result<Secret> {
    ensure!(
        io::stdin().is_terminal(),
        "Use an interactive console for the password"
    );
    Ok(Secret::new(rpassword::prompt_password(question)?))
}
pub fn authenticate(config: &Config) -> Result<()> {
    config.authenticate(|attempt| {
        if attempt > 1 {
            eprintln!("Incorrect password.")
        }
        password("Password: ")
    })
}
pub fn new_password(minimum: u8) -> Result<(Secret, Secret)> {
    Ok((
        password(&format!("New password (at least {minimum} characters): "))?,
        password("Confirm password: ")?,
    ))
}
pub fn list(sites: &Sites) {
    println!("{} exact hostnames", sites.len());
    for name in sites {
        println!("  {name}");
    }
}
pub fn preview(sites: &Sites) -> Result<()> {
    println!("Resulting list. Rules cover the whole host, including every path.");
    println!("No automatic www or subdomains. Each host maps to 0.0.0.0 and ::.");
    list(sites);
    ensure!(yes("Save this list?")?, "Cancelled");
    Ok(())
}
pub fn show_presets() -> Result<()> {
    for (name, sites) in presets()? {
        println!("{name}");
        for site in sites {
            println!("  {site}");
        }
    }
    Ok(())
}

pub fn dry(plan: &Plan) {
    println!(
        "Dry run. HOSTS would change from {} to {} managed hostnames.",
        plan.before.len(),
        plan.after.len()
    );
    if plan.close_tabs {
        println!(
            "Would request a one-time tab check after verification. No browser scanned. Matches unknown."
        );
    } else {
        println!("All tabs would remain untouched.");
    }
    println!("No writes or elevation. Runtime permissions and browser support remain unverified.");
}

fn reason(issue: Issue) -> &'static str {
    match issue {
        Issue::Unverified => "host unavailable",
        Issue::Unsupported => "unsupported browser interface",
        Issue::Incomplete => "incomplete or inconsistent tab list",
        Issue::Changed => "focus, window or tab changed",
        Issue::Dialog => "possible dialog left untouched",
        Issue::NoButton => "no verified close button",
        Issue::LastTab => "last tab kept, could not verify a safe replacement",
        Issue::InvokeFailed => "close or new-tab action failed",
        Issue::Unconfirmed => "action not confirmed",
        Issue::Timeout => "verification timed out",
        Issue::Access => "access unavailable, use a normal interactive desktop",
        Issue::Minimized => "minimized window skipped",
        Issue::Multiple => "ambiguous or multiple selection",
    }
}
pub fn results(reports: &[BrowserResult]) -> bool {
    let mut partial = false;
    for report in reports {
        let out = &report.outcome;
        let mut lines = Vec::new();
        if out.closed > 0 {
            lines.push(format!("{} matching tab(s) closed", out.closed));
        }
        if out.skipped > 0 {
            lines.push(format!("{} tab(s) skipped", out.skipped));
        }
        if !out.partial() && out.closed == 0 {
            lines.push(
                if out.windows == 0 {
                    "no running browser window"
                } else {
                    "no matching tabs"
                }
                .into(),
            );
        }
        lines.extend(out.issues.iter().map(|issue| reason(*issue).to_owned()));
        println!("{:<8} {}", report.browser.name(), lines.join(", "));
        partial |= out.partial();
    }
    if partial {
        eprintln!(
            "Some tabs may still show private content.\nCheck them before sharing your computer."
        );
    }
    partial
}
