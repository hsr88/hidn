use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "hidn",
    version,
    about = "Stay signed in. Stay private.",
    after_help = "HOSTS applies to all accounts. Tab closing runs once and can discard drafts.\nExit codes: 0 success, 1 error, 2 partial tab result.  https://hidn.run"
)]
pub struct Cli {
    #[command(subcommand)]
    pub action: Option<Action>,
}

#[derive(Subcommand)]
pub enum Action {
    /// Set a password, choose presets and configure one-time tab closing
    Init,
    /// Add exact hostnames or HTTP(S) URLs and review the resulting list
    Add {
        #[arg(required_unless_present = "preset", value_name = "HOST_OR_URL")]
        hosts: Vec<String>,
        #[arg(long, value_delimiter = ',', value_name = "NAME")]
        preset: Vec<String>,
    },
    /// Remove exact hostnames and review the resulting list
    Remove {
        #[arg(required = true, value_name = "HOST_OR_URL")]
        hosts: Vec<String>,
    },
    /// Show protected hosts after authentication
    List,
    /// Show available hostname sets
    Presets,
    /// Activate HOSTS and optionally try to close matching tabs once
    Lock {
        #[command(flatten)]
        tabs: Tabs,
        /// Check the plan without writing or inspecting browser windows
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove Hidn rules without restoring tabs
    Unlock {
        #[arg(long)]
        dry_run: bool,
    },
    /// Show configuration counts and actual HOSTS state
    Status,
    /// Change the password
    Password,
    /// Set the saved tab-closing preference after authentication
    Settings {
        #[command(flatten)]
        tabs: Tabs,
    },
    /// Check local permissions, configuration, HOSTS and UI Automation
    Doctor,
    /// Remove the managed rules, then erase the local configuration
    Reset,
    #[command(name = "__apply-hosts", hide = true)]
    Apply { nonce: String },
}

#[derive(Args, Default)]
pub struct Tabs {
    /// Try closing verified matching tabs across open profiles. Drafts may be lost.
    #[arg(long, conflicts_with = "no_close_tabs")]
    close_tabs: bool,
    /// Keep all tabs open
    #[arg(long)]
    no_close_tabs: bool,
}
impl Tabs {
    pub fn choice(&self) -> Option<bool> {
        if self.close_tabs {
            Some(true)
        } else if self.no_close_tabs {
            Some(false)
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    #[test]
    fn supported_syntax() {
        Cli::command().debug_assert();
        for args in [
            "",
            "init",
            "add facebook.com messenger.com",
            "add https://www.facebook.com/messages/",
            "remove facebook.com instagram.com",
            "list",
            "presets",
            "add --preset social",
            "lock",
            "lock --close-tabs",
            "lock --no-close-tabs",
            "lock --close-tabs --dry-run",
            "lock --dry-run",
            "unlock",
            "unlock --dry-run",
            "status",
            "password",
            "doctor",
            "reset",
            "settings --close-tabs",
        ] {
            Cli::try_parse_from(std::iter::once("hidn").chain(args.split_whitespace())).unwrap();
        }
        for args in [
            "lock --close-tabs --no-close-tabs",
            "reset --yes",
            "password secret",
            "add",
            "remove",
            "unlock --close-tabs",
            "__apply-hosts --path foo",
        ] {
            assert!(
                Cli::try_parse_from(std::iter::once("hidn").chain(args.split_whitespace()))
                    .is_err()
            );
        }
    }
}
