use crate::security;
use anyhow::{Context, Result, bail, ensure};
use hidn_core::Config;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::*,
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
};

pub struct Store {
    pub(crate) dir: PathBuf,
}
pub struct Guard {
    store: Store,
    _lease: File,
    expected: Option<Config>,
}

pub(crate) fn plain(path: &Path, dir: bool) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && m.is_dir() == dir,
        "Expected an ordinary local file or directory"
    );
    Ok(())
}

pub(crate) fn unique(file: &File) -> Result<()> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // Borrowed handle remains valid for the duration of this call.
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)?;
    }
    ensure!(
        info.nNumberOfLinks == 1 && info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0,
        "Linked or redirected files are unsupported"
    );
    Ok(())
}

pub(crate) fn read_limited(mut file: &File) -> Result<Vec<u8>> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut data = Vec::new();
    Read::by_ref(&mut file)
        .take(LIMIT + 1)
        .read_to_end(&mut data)?;
    ensure!(
        (data.len() as u64) <= LIMIT,
        "File exceeds the 4 MiB safety limit"
    );
    Ok(data)
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>> {
    plain(path, false)?;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    unique(&f)?;
    read_limited(&f)
}

impl Store {
    pub fn local() -> Result<Self> {
        // Resolve the token's known folder without creating it on a read-only command.
        let base = unsafe {
            let p = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DONT_VERIFY, None)?;
            let s = p.to_string();
            CoTaskMemFree(Some(p.0.cast()));
            PathBuf::from(s?)
        };
        ensure!(
            matches!(base.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_))),
            "Local application data must be on a local drive"
        );
        Ok(Self {
            dir: base.join("Hidn"),
        })
    }

    fn path(&self) -> PathBuf {
        self.dir.join("config.toml")
    }

    fn inspect(&self) -> Result<()> {
        plain(&self.dir, true)?;
        security::check_private(&self.dir, true)
    }

    pub fn load(&self) -> Result<Option<Config>> {
        if !self.dir.try_exists()? {
            return Ok(None);
        }
        self.inspect()?;
        let path = self.path();
        if !path.try_exists()? {
            return Ok(None);
        }
        plain(&path, false)?;
        security::check_private(&path, false)?;
        let bytes = read_file(&path)?;
        let cfg: Config = toml::from_str(std::str::from_utf8(&bytes)?)
            .map_err(|_| anyhow::anyhow!("Invalid configuration. See the recovery guide."))?;
        cfg.validate()?;
        Ok(Some(cfg))
    }

    pub fn guard(self, init: bool) -> Result<Guard> {
        if !self.dir.try_exists()? {
            ensure!(init, "Not initialized. Run hidn init.");
            security::create_private(&self.dir)?;
        }
        self.inspect()?;
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(self.dir.join("operation.lock"))?;
        unique(&lease)?;
        lease
            .try_lock()
            .context("Another Hidn operation is in progress")?;
        let expected = self.load()?;
        if init && expected.is_some() {
            bail!("Already initialized. Use hidn password or hidn reset.")
        }
        if !init && expected.is_none() {
            bail!("Not initialized. Run hidn init.")
        }
        Ok(Guard {
            store: self,
            _lease: lease,
            expected,
        })
    }
}

impl Guard {
    pub fn config(&self) -> Option<&Config> {
        self.expected.as_ref()
    }

    pub fn save(&mut self, cfg: Option<&Config>) -> Result<()> {
        self.store.inspect()?;
        ensure!(
            self.store.load()? == self.expected,
            "Configuration changed during the operation"
        );
        let path = self.store.path();
        if let Some(cfg) = cfg {
            cfg.validate()?;
            let mut tmp = NamedTempFile::new_in(&self.store.dir)?;
            tmp.write_all(toml::to_string_pretty(cfg)?.as_bytes())?;
            tmp.as_file().sync_all()?;
            if self.expected.is_none() {
                tmp.persist_noclobber(path)?;
            } else {
                tmp.persist(path)?;
            }
        } else {
            ensure!(self.expected.is_some(), "No configuration to reset");
            fs::remove_file(path)?;
        }
        ensure!(
            self.store.load()?.as_ref() == cfg,
            "Configuration verification failed"
        );
        self.expected = cfg.cloned();
        Ok(())
    }
}
