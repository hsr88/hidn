use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt, str::FromStr};
use url::Url;

pub type Sites = BTreeSet<Host>;

/// ASCII DNS names only. Deserialization never bypasses validation.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Host(String);

impl Host {
    pub fn from_document(value: &str) -> Option<Self> {
        let (scheme, _) = value.split_once("://")?;
        if !matches!(scheme, "http" | "https") {
            return None;
        }
        value.parse().ok()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Host {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl TryFrom<String> for Host {
    type Error = anyhow::Error;
    fn try_from(s: String) -> Result<Self> {
        let host: Host = s.parse()?;
        ensure!(host.0 == s, "Noncanonical hostname in configuration");
        Ok(host)
    }
}

impl FromStr for Host {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        ensure!(
            !s.is_empty()
                && s.len() <= 8192
                && !s.contains(|c: char| c.is_control()
                    || c.is_whitespace()
                    || c == '\\'
                    || c == '*'),
            "Invalid input. Use an exact hostname or HTTP(S) URL"
        );
        let body = if s
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
        {
            &s[8..]
        } else if s
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        {
            &s[7..]
        } else {
            s
        };
        let authority = body.split(['/', '?', '#']).next().unwrap_or_default();
        ensure!(
            !authority.is_empty() && !authority.ends_with(':') && !authority.contains(['@', '%']),
            "Expected HTTP(S) without credentials or encoded host characters"
        );
        let parsed = Url::parse(&format!("https://{body}"))
            .map_err(|_| anyhow::anyhow!("Invalid hostname, scheme or port"))?;
        let Some(domain) = parsed.domain() else {
            bail!("Use a DNS hostname, not an IP address")
        };
        let name = domain.strip_suffix('.').unwrap_or(domain);
        ensure!(
            name.contains('.')
                && name.len() <= 253
                && name.split('.').all(|label| (1..=63).contains(&label.len())
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')),
            "Invalid DNS hostname"
        );
        Ok(Host(name.into()))
    }
}

pub const PRESETS: &str = include_str!("../presets.toml");
pub type Presets = std::collections::BTreeMap<String, Sites>;

pub fn presets() -> Result<Presets> {
    Ok(toml::from_str(PRESETS)?)
}

pub fn selection(values: &[String], names: &[String]) -> Result<Sites> {
    let mut result: Sites = values.iter().map(|s| s.parse()).collect::<Result<_>>()?;
    let presets = presets()?;
    for name in names {
        result.extend(
            presets
                .get(name)
                .ok_or_else(|| anyhow::anyhow!("Unknown preset. Run hidn presets."))?
                .iter()
                .cloned(),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_hosts() {
        for s in [
            "MESSENGER.com.",
            "https://Messenger.COM.:443/path#frag",
            "HTTP://messenger.com?q=1",
            "messenger.com:123/foo",
        ] {
            assert_eq!(s.parse::<Host>().unwrap().as_str(), "messenger.com");
        }
        assert_eq!(
            "żółć.pl".parse::<Host>().unwrap(),
            "xn--kda4b0koi.pl".parse().unwrap()
        );
        for s in [
            "notmessenger.com",
            "messenger.com.evil.test",
            "example.test/?next=messenger.com",
            "www.messenger.com",
        ] {
            assert_ne!(s.parse::<Host>().unwrap().as_str(), "messenger.com");
        }
        assert!(Host::from_document("chrome://newtab/").is_none());
    }
    #[test]
    fn rejects_injections_and_credentials() {
        for s in [
            "",
            "localhost",
            "*.evil.test",
            "bad.\0org",
            "evil.test#\n0.0.0.0 git.test",
            "a.test\r",
            "# BEGIN HIDN",
            "foo_bar.test",
            "ftp://x.test",
            "https:///foo.org",
            "a..test",
            "-a.test",
            "a-.test",
            "a.test..",
            "a.test:65536",
            "http://@a.test",
            "a:b@x.test",
            "a.test\\@evil.com",
            "[::1]",
            "127.1",
            "%0aevil.test",
            "a.test example.com",
            "xxx:password@foo.test",
        ] {
            assert!(s.parse::<Host>().is_err(), "{s:?}");
        }
        assert!(format!("{}.com", "a".repeat(64)).parse::<Host>().is_err());
    }
    #[test]
    fn all_presets_are_exact_and_editable() {
        let all = presets().unwrap();
        assert_eq!(all.len(), 5);
        assert!(
            all.values()
                .all(|hosts| !hosts.contains(&"google.com".parse().unwrap()))
        );
        let both = selection(
            &["MESSENGER.com".into()],
            &["social".into(), "messaging".into()],
        )
        .unwrap();
        assert!(both.contains(&"www.messenger.com".parse().unwrap()));
        assert_eq!(both.len(), all["social"].union(&all["messaging"]).count());
        assert_eq!(
            selection(&["x.com".into(), "X.COM.".into()], &[])
                .unwrap()
                .len(),
            1
        );
    }
}
