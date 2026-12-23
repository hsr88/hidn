//! Preserve unrelated bytes verbatim. The managed block starts after any BOM.
use anyhow::{Context, Result, bail, ensure};
use hidn_core::{Host, Sites, valid_id};
use std::ops::Range;
#[cfg(test)]
mod tests;

const BEGIN: &str = "# BEGIN HIDN ";
const END: &str = "# END HIDN ";
const V4: &str = "0.0.0.0";
const V6: &str = "::";

#[derive(Clone, Copy)]
enum Encoding {
    Bytes,
    Utf8Bom,
    Little,
    Big,
}
fn decode(bytes: &[u8]) -> Result<(Encoding, Vec<u8>)> {
    if let Some(data) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return Ok((Encoding::Utf8Bom, data.to_vec()));
    }
    let encoding = if bytes.starts_with(&[0xff, 0xfe]) {
        Encoding::Little
    } else if bytes.starts_with(&[0xfe, 0xff]) {
        Encoding::Big
    } else {
        return Ok((Encoding::Bytes, bytes.to_owned()));
    };
    ensure!(bytes.len().is_multiple_of(2), "Invalid UTF-16 HOSTS");
    let words: Vec<u16> = bytes[2..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&p| {
            if matches!(encoding, Encoding::Little) {
                u16::from_le_bytes(p)
            } else {
                u16::from_be_bytes(p)
            }
        })
        .collect();
    Ok((encoding, String::from_utf16(&words)?.into_bytes()))
}

pub struct Hosts {
    encoding: Encoding,
    text: Vec<u8>,
    region: Range<usize>,
    newline: &'static str,
    pub owner: Option<String>,
    pub sites: Sites,
    outside: Sites,
}

impl Hosts {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (encoding, text) = decode(bytes)?;
        ensure!(!text.contains(&0), "Unsupported HOSTS encoding");
        let newline = match text.iter().position(|c| *c == b'\n') {
            Some(i) if i == 0 || text[i - 1] != b'\r' => "\n",
            _ => "\r\n",
        };
        let mut region = 0..0;
        let mut owner = None;
        let mut inside = false;
        let mut sites = Sites::new();
        let mut outside = Sites::new();
        let mut expect_v6 = None;
        let mut pos = 0;
        for raw in text.split_inclusive(|c| *c == b'\n') {
            let start = pos;
            pos += raw.len();
            let decoded = String::from_utf8_lossy(raw);
            let line = decoded.trim_end_matches('\n');
            let line = line.strip_suffix('\r').unwrap_or(line);
            ensure!(!line.contains('\r'), "Unrecognized HOSTS line ending");
            if let Some(id) = line.strip_prefix(BEGIN) {
                ensure!(
                    owner.is_none() && valid_id(id),
                    "Damaged or repeated Hidn start marker"
                );
                owner = Some(id.to_owned());
                region.start = start;
                inside = true;
            } else if let Some(id) = line.strip_prefix(END) {
                ensure!(
                    inside
                        && owner.as_deref() == Some(id)
                        && !sites.is_empty()
                        && expect_v6.is_none(),
                    "Damaged Hidn end marker or incomplete rules"
                );
                region.end = pos;
                inside = false;
            } else if inside {
                let (ip, name) = line
                    .split_once(' ')
                    .context("Unexpected data inside the Hidn block")?;
                let host: Host = name.parse().context("Malformed Hidn rule")?;
                ensure!(host.as_str() == name, "Noncanonical Hidn rule");
                match expect_v6.take() {
                    Some(v4) => ensure!(ip == V6 && v4 == host, "IPv6 rule mismatch"),
                    None => {
                        ensure!(
                            ip == V4 && sites.insert(host.clone()),
                            "Duplicate or invalid Hidn rule"
                        );
                        expect_v6 = Some(host);
                    }
                }
            } else {
                let comment = line
                    .trim_start_matches([' ', '\t', '#'])
                    .to_ascii_lowercase();
                let words: Vec<_> = comment.split_ascii_whitespace().take(2).collect();
                ensure!(
                    !matches!(
                        words.as_slice(),
                        ["begin" | "end", "hidn"] | ["hidn", "begin" | "end"]
                    ),
                    "Ambiguous Hidn marker. Inspect HOSTS before continuing."
                );
                let mut parts = line
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .split_ascii_whitespace();
                if parts
                    .next()
                    .is_some_and(|ip| ip.parse::<std::net::IpAddr>().is_ok())
                {
                    outside.extend(parts.filter_map(|name| name.parse::<Host>().ok()));
                }
            }
        }
        ensure!(!inside, "Unterminated Hidn block");
        Ok(Self {
            encoding,
            text,
            region,
            newline,
            owner,
            sites,
            outside,
        })
    }

    pub fn check_owner(&self, id: &str) -> Result<()> {
        ensure!(
            valid_id(id) && self.owner.as_deref().is_none_or(|o| o == id),
            "HOSTS belongs to a different Hidn configuration"
        );
        Ok(())
    }

    pub fn conflicts(&self, sites: &Sites) -> usize {
        self.outside.intersection(sites).count()
    }

    pub fn render(&self, id: &str, sites: &Sites) -> Result<Vec<u8>> {
        self.check_owner(id)?;
        if self.conflicts(sites) > 0 {
            bail!("An external HOSTS entry conflicts with the requested rules. Resolve it first.")
        }
        let mut out = self.text.clone();
        if self.sites != *sites {
            let mut section = String::new();
            if !sites.is_empty() {
                let nl = self.newline;
                section.push_str(&format!("{BEGIN}{id}{nl}"));
                for host in sites {
                    section.push_str(&format!("{V4} {host}{nl}{V6} {host}{nl}"));
                }
                section.push_str(&format!("{END}{id}{nl}"));
            }
            out.splice(self.region.clone(), section.into_bytes());
        }
        Ok(match self.encoding {
            Encoding::Bytes => out,
            Encoding::Utf8Bom => [&[0xef, 0xbb, 0xbf][..], &out].concat(),
            Encoding::Little | Encoding::Big => {
                let mut bytes = Vec::new();
                for word in std::iter::once(0xfeff).chain(std::str::from_utf8(&out)?.encode_utf16())
                {
                    bytes.extend(if matches!(self.encoding, Encoding::Little) {
                        word.to_le_bytes()
                    } else {
                        word.to_be_bytes()
                    });
                }
                bytes
            }
        })
    }
}
