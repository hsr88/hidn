use crate::{
    Guard, Store, elevated,
    hosts::Hosts,
    security::Owned,
    storage::{plain, read_file, read_limited, unique},
};
use anyhow::{Context, Result, bail, ensure};
use hidn_core::{Backend, Config, Sites, valid_id};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
#[cfg(test)]
mod tests;
use windows::{
    Win32::{
        Foundation::WAIT_OBJECT_0,
        Storage::FileSystem::*,
        System::{
            SystemInformation::GetSystemDirectoryW,
            Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        },
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, PCWSTR, w},
};

fn system_hosts() -> Result<PathBuf> {
    ensure!(
        cfg!(target_arch = "x86_64") || cfg!(target_arch = "aarch64"),
        "Use a native 64-bit build"
    );
    let mut buffer = [0; 512];
    // Resolve the fixed system location, independent of PATH or environment variables.
    let len = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    ensure!(len > 0 && len < buffer.len(), "Cannot resolve System32");
    let mut base = PathBuf::from(String::from_utf16(&buffer[..len])?);
    for part in ["drivers", "etc"] {
        base.push(part);
        plain(&base, true)?;
    }
    Ok(base.join("hosts"))
}

fn backup_path(path: &Path, id: &str) -> Result<PathBuf> {
    ensure!(valid_id(id), "Invalid configuration identifier");
    Ok(path.with_file_name(format!("hosts.hidn-{id}.bak")))
}

fn replace(path: &Path, new: &Path, backup: Option<&Path>) -> Result<()> {
    let save = backup.map(|p| HSTRING::from(p.as_os_str()));
    // ReplaceFile preserves the destination DACL and file attributes. Never
    // ignore ACL merge errors or fall back to truncating the live file.
    unsafe {
        ReplaceFileW(
            &HSTRING::from(path.as_os_str()),
            &HSTRING::from(new.as_os_str()),
            save.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            REPLACE_FILE_FLAGS(0),
            None,
            None,
        )?;
    }
    Ok(())
}

fn write_checked(
    path: &Path,
    cfg: &Config,
    verify: impl FnOnce(&[u8]) -> Result<()>,
) -> Result<()> {
    cfg.validate()?;
    let (before, after) = cfg.transition()?;
    let pending = cfg.pending.as_ref().context("Missing journal")?;
    let parent = path.parent().context("Missing parent")?;
    plain(path, false)?;
    // Refuse existing writers and hold this handle until replacement. An
    // independent rename is detected by comparing the displaced file as well.
    let source = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    unique(&source)?;
    let bytes = read_limited(&source)?;
    let old = Hosts::parse(&bytes)?;
    ensure!(old.sites == before, "HOSTS changed since planning");
    let next = old.render(&cfg.id, &after)?;
    ensure!(
        next.len() <= 4 * 1024 * 1024,
        "HOSTS would exceed the safety limit"
    );
    let mut staged = NamedTempFile::new_in(parent)?;
    staged.write_all(&next)?;
    staged.as_file().sync_all()?;
    let temp = staged.into_temp_path();
    let original = backup_path(path, &cfg.id)?;
    let retained = before.is_empty() && !original.try_exists()?;
    let backup = if retained {
        original
    } else {
        backup_path(path, &pending.nonce)?
    };
    ensure!(!backup.try_exists()?, "Backup collision");
    ensure!(
        read_file(path)? == bytes,
        "Concurrent HOSTS change detected"
    );
    if let Err(err) = replace(path, &temp, Some(&backup)) {
        if !path.try_exists()? && backup.try_exists()? && read_file(&backup)? == bytes {
            fs::rename(&backup, path).context("Restore the Hidn backup manually")?;
        }
        return Err(err.context("Could not replace HOSTS"));
    }
    drop(source);
    let check = (|| {
        ensure!(
            read_file(&backup)? == bytes,
            "Concurrent HOSTS replacement detected"
        );
        let applied = read_file(path)?;
        ensure!(applied == next, "HOSTS changed during verification");
        verify(&applied)?;
        Ok(())
    })();
    if let Err(err) = check {
        if read_file(path)? == next && read_file(&backup)? == bytes {
            replace(path, &backup, None)
                .context("Rollback failed. Inspect the backup before retrying.")?;
        }
        return Err(err);
    }
    if !retained && read_file(&backup)? == bytes {
        fs::remove_file(backup)?;
    }
    Ok(())
}

fn apply_at(path: &Path, cfg: &Config) -> Result<()> {
    let (_, after) = cfg.transition()?;
    write_checked(path, cfg, |data| {
        let now = Hosts::parse(data)?;
        now.check_owner(&cfg.id)?;
        ensure!(
            now.sites == after && now.conflicts(&after) == 0,
            "HOSTS verification failed"
        );
        Ok(())
    })
}

/// The privileged entry point has no path, program, arbitrary bytes or host list argument.
pub fn apply_pending(nonce: &str) -> Result<()> {
    ensure!(
        valid_id(nonce) && elevated()?,
        "A pending update and administrator approval are required"
    );
    let cfg = Store::local()?
        .load()?
        .context("No configuration for the elevated account")?;
    ensure!(
        cfg.pending.as_ref().is_some_and(|p| p.nonce == nonce),
        "No matching operation"
    );
    apply_at(&system_hosts()?, &cfg)
}

fn request_uac(nonce: &str) -> Result<()> {
    ensure!(valid_id(nonce), "Invalid update identifier");
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let args = HSTRING::from(format!("__apply-hosts {nonce}"));
    // The OS runs this same executable with one fixed verb and a transaction ID.
    unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut info).context("Administrator approval denied or unavailable")?;
        ensure!(!info.hProcess.is_invalid(), "Missing elevation handle");
        let process = Owned(info.hProcess);
        ensure!(
            WaitForSingleObject(process.0, INFINITE) == WAIT_OBJECT_0,
            "Could not wait for HOSTS update"
        );
        let mut code = 0;
        GetExitCodeProcess(process.0, &mut code)?;
        ensure!(
            code == 0,
            "HOSTS update failed. Check administrator identity, antivirus and file permissions."
        );
    }
    Ok(())
}

pub struct Session<'a> {
    path: PathBuf,
    id: String,
    initial: Vec<u8>,
    pub hosts: Hosts,
    guard: Option<&'a mut Guard>,
}

impl<'a> Session<'a> {
    pub fn open(id: &str, guard: Option<&'a mut Guard>) -> Result<Self> {
        Self::at(system_hosts()?, id, guard)
    }
    fn at(path: PathBuf, id: &str, guard: Option<&'a mut Guard>) -> Result<Self> {
        let initial = read_file(&path).context("Cannot read HOSTS")?;
        let hosts = Hosts::parse(&initial)?;
        hosts.check_owner(id)?;
        Ok(Self {
            path,
            id: id.into(),
            initial,
            hosts,
            guard,
        })
    }
    pub fn inspect() -> Result<Hosts> {
        Hosts::parse(&read_file(&system_hosts()?)?)
    }
    pub fn read_only() -> Result<bool> {
        Ok(fs::metadata(system_hosts()?)?.permissions().readonly())
    }
    pub fn backup_valid(&self) -> Result<bool> {
        let path = backup_path(&self.path, &self.id)?;
        if !path.try_exists()? {
            return Ok(false);
        }
        ensure!(
            Hosts::parse(&read_file(&path)?)?.owner.is_none(),
            "Unexpected contents in the recovery backup"
        );
        Ok(true)
    }
}

impl Backend for Session<'_> {
    fn check(&self, before: &Sites, after: &Sites) -> Result<()> {
        ensure!(
            self.initial == read_file(&self.path)? && self.hosts.sites == *before,
            "HOSTS changed during planning"
        );
        ensure!(
            before == after || !fs::metadata(&self.path)?.permissions().readonly(),
            "HOSTS is marked read-only"
        );
        ensure!(
            self.hosts.render(&self.id, after)?.len() <= 4 * 1024 * 1024,
            "HOSTS would exceed the safety limit"
        );
        Ok(())
    }
    fn store(&mut self, cfg: Option<&Config>) -> Result<()> {
        self.guard
            .as_mut()
            .context("Read-only operation")?
            .save(cfg)
    }
    fn apply(&mut self, pending: &Config) -> Result<()> {
        if self.guard.is_none() {
            bail!("Read-only operation")
        }
        if cfg!(test) {
            ensure!(
                self.path != system_hosts()?,
                "Refusing to test on system HOSTS"
            );
            return apply_at(&self.path, pending);
        }
        {
            ensure!(self.path == system_hosts()?, "Invalid target");
            let nonce = &pending.pending.as_ref().context("Missing journal")?.nonce;
            if elevated()? {
                apply_pending(nonce)
            } else {
                request_uac(nonce)
            }
        }
    }
    fn verify(&self, expected: &Sites) -> Result<()> {
        let now = Hosts::parse(&read_file(&self.path)?)?;
        now.check_owner(&self.id)?;
        ensure!(
            now.sites == *expected && now.conflicts(expected) == 0,
            "Could not confirm HOSTS state"
        );
        Ok(())
    }
}
