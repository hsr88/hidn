use crate::Sites;
use anyhow::{Result, bail, ensure};
use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version,
    password_hash::SaltString,
};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub type Secret = Zeroizing<String>;
pub const MAX_SITES: usize = 2048;
pub const ATTEMPTS: usize = 3;

fn argon() -> Argon2<'static> {
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(65536, 3, 1, None).expect("fixed Argon2 parameters"),
    )
}

pub const DEFAULT_MINIMUM: u8 = 10;

fn default_minimum() -> u8 {
    DEFAULT_MINIMUM
}
fn normal_minimum(value: &u8) -> bool {
    *value == DEFAULT_MINIMUM
}
fn automatic() -> bool {
    true
}
fn enabled(value: &bool) -> bool {
    *value
}

pub fn check_minimum(minimum: u8) -> Result<()> {
    ensure!(
        (6..=32).contains(&minimum),
        "Choose a minimum between 6 and 32 characters."
    );
    Ok(())
}

fn hash_password(first: Secret, second: Secret, minimum: u8) -> Result<String> {
    check_minimum(minimum)?;
    ensure!(first == second, "Passwords do not match");
    ensure!(
        first.chars().count() >= usize::from(minimum)
            && first.len() <= 1024
            && !first.trim().is_empty(),
        "Use at least {minimum} characters and at most 1,024 bytes."
    );
    drop(second);
    let salt = SaltString::generate(&mut OsRng);
    Ok(argon().hash_password(first.as_bytes(), &salt)?.to_string())
}

pub fn random_id() -> String {
    format!("{:016x}{:016x}", OsRng.next_u64(), OsRng.next_u64())
}

pub fn valid_id(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u8,
    pub id: String,
    password_phc: String,
    pub sites: Sites,
    pub close_tabs: bool,
    #[serde(default = "default_minimum", skip_serializing_if = "normal_minimum")]
    pub minimum: u8,
    #[serde(default = "automatic", skip_serializing_if = "enabled")]
    pub auto_updates: bool,
    pub pending: Option<Pending>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub nonce: String,
    pub change: Change,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Lock,
    Unlock,
    Replace(Sites),
}

impl Config {
    pub fn new(sites: Sites, close_tabs: bool, first: Secret, second: Secret) -> Result<Self> {
        Self::with_minimum(sites, close_tabs, first, second, DEFAULT_MINIMUM)
    }

    pub fn with_minimum(
        sites: Sites,
        close_tabs: bool,
        first: Secret,
        second: Secret,
        minimum: u8,
    ) -> Result<Self> {
        let config = Self {
            minimum,
            auto_updates: true,
            version: 1,
            id: random_id(),
            password_phc: hash_password(first, second, minimum)?,
            sites,
            close_tabs,
            pending: None,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        check_minimum(self.minimum)?;
        ensure!(
            self.version == 1 && valid_id(&self.id) && self.sites.len() <= MAX_SITES,
            "Invalid configuration or unsupported format"
        );
        let hash = PasswordHash::new(&self.password_phc)?;
        ensure!(
            hash.algorithm.as_str() == "argon2id"
                && hash.version == Some(19)
                && hash.params.as_str() == "m=65536,t=3,p=1"
                && hash.salt.is_some_and(|salt| salt.len() == 22)
                && hash.hash.is_some_and(|h| h.len() == 32),
            "Unsupported password verifier"
        );
        if let Some(p) = &self.pending {
            ensure!(
                valid_id(&p.nonce) && !self.sites.is_empty(),
                "Invalid pending update"
            );
            if let Change::Replace(next) = &p.change {
                ensure!(
                    next.len() <= MAX_SITES && next != &self.sites,
                    "Invalid pending sites"
                );
            }
        }
        Ok(())
    }

    pub fn verify_password(&self, password: Secret) -> Result<bool> {
        self.validate()?;
        let hash = PasswordHash::new(&self.password_phc)?;
        Ok(password.len() <= 1024 && argon().verify_password(password.as_bytes(), &hash).is_ok())
    }

    pub fn authenticate(&self, mut read: impl FnMut(usize) -> Result<Secret>) -> Result<()> {
        for attempt in 1..=ATTEMPTS {
            if self.verify_password(read(attempt)?)? {
                return Ok(());
            }
        }
        bail!("Incorrect password. Attempt limit reached.")
    }

    pub fn change_password(&mut self, first: Secret, second: Secret) -> Result<()> {
        self.password_phc = hash_password(first, second, self.minimum)?;
        Ok(())
    }

    pub fn transition(&self) -> Result<(Sites, Sites)> {
        let pending = self
            .pending
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("No update has been prepared"))?;
        Ok(match &pending.change {
            Change::Lock => (Sites::new(), self.sites.clone()),
            Change::Unlock => (self.sites.clone(), Sites::new()),
            Change::Replace(next) => (self.sites.clone(), next.clone()),
        })
    }

    /// The observed block is the commit point. Never guess after a third-party edit.
    pub fn reconcile(&mut self, actual: &Sites) -> Result<()> {
        if self.pending.is_some() {
            let (before, after) = self.transition()?;
            ensure!(
                actual == &before || actual == &after,
                "Interrupted update conflicts with HOSTS. Run hidn doctor."
            );
            if actual == &after
                && matches!(
                    self.pending.as_ref().map(|p| &p.change),
                    Some(Change::Replace(_))
                )
            {
                self.sites = after;
            }
            self.pending = None;
        }
        Ok(())
    }
}
