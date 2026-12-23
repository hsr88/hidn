use anyhow::{Result, ensure};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
    core::PWSTR,
};

pub(crate) struct Owned(pub HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // This wrapper only owns handles returned to this process.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub(crate) struct Local(pub HLOCAL);
impl Drop for Local {
    fn drop(&mut self) {
        // SID and security descriptor conversions allocate with LocalAlloc.
        unsafe {
            LocalFree(Some(self.0));
        }
    }
}

pub(crate) fn identity(process: HANDLE) -> Result<(String, bool)> {
    // TOKEN_USER points inside the aligned, stack-owned result buffer.
    unsafe {
        let mut h = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut h)?;
        let token = Owned(h);
        let mut data = [0usize; 128];
        let mut n = 0;
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(data.as_mut_ptr().cast()),
            size_of_val(&data) as u32,
            &mut n,
        )?;
        ensure!(n as usize >= size_of::<TOKEN_USER>(), "Missing token user");
        let user = &*data.as_ptr().cast::<TOKEN_USER>();
        let mut s = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut s)?;
        let _mem = Local(HLOCAL(s.0.cast()));
        let mut level = TOKEN_ELEVATION::default();
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&mut level as *mut TOKEN_ELEVATION).cast()),
            size_of_val(&level) as u32,
            &mut n,
        )?;
        Ok((s.to_string()?, level.TokenIsElevated != 0))
    }
}
pub(crate) fn current() -> Result<(String, bool)> {
    // Pseudo handle, owned by Windows.
    identity(unsafe { GetCurrentProcess() })
}
pub fn elevated() -> Result<bool> {
    Ok(current()?.1)
}

use std::{fs::File, io, os::windows::io::FromRawHandle, path::Path};
use tempfile::{Builder, NamedTempFile};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, WIN32_ERROR},
        Security::Authorization::{
            ConvertSecurityDescriptorToStringSecurityDescriptorW,
            ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW,
            SDDL_REVISION_1, SE_FILE_OBJECT,
        },
        Storage::FileSystem::{
            CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_TEMPORARY, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE,
        },
    },
    core::HSTRING,
};

fn with_private_attributes<T>(
    dir: bool,
    create: impl FnOnce(&SECURITY_ATTRIBUTES) -> Result<T>,
) -> Result<T> {
    let sid = current()?.0;
    // The token's default owner can be a group. Set the user as owner at creation.
    let flags = if dir { "OICI" } else { "" };
    let sddl = HSTRING::from(format!(
        "O:{sid}D:P(A;{flags};FA;;;SY)(A;{flags};FA;;;{sid})"
    ));
    // Keep the descriptor alive until the synchronous creation call returns.
    unsafe {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let _memory = Local(HLOCAL(descriptor.0));
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            ..Default::default()
        };
        create(&attributes)
    }
}

pub fn create_private(path: &Path) -> Result<()> {
    with_private_attributes(true, |attributes| {
        unsafe { CreateDirectoryW(&HSTRING::from(path.as_os_str()), Some(attributes))? };
        Ok(())
    })
}

pub fn private_config_temp(dir: &Path) -> Result<NamedTempFile> {
    with_private_attributes(false, |attributes| {
        let tmp = Builder::new().make_in(dir, |path| {
            // Only create a new file. Transfer its handle to File exactly once.
            let handle = unsafe {
                CreateFileW(
                    &HSTRING::from(path.as_os_str()),
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    Some(attributes),
                    CREATE_NEW,
                    FILE_ATTRIBUTE_TEMPORARY,
                    None,
                )
            }
            .map_err(|error| {
                // Preserve AlreadyExists so tempfile can retry a name collision.
                WIN32_ERROR::from_error(&error)
                    .map(|code| io::Error::from_raw_os_error(code.0 as i32))
                    .unwrap_or_else(|| io::Error::other(error))
            })?;
            Ok(unsafe { File::from_raw_handle(handle.0) })
        })?;
        check_private(tmp.path(), false)?;
        Ok(tmp)
    })
}

pub fn check_private(path: &Path, dir: bool) -> Result<()> {
    let sid = current()?.0;
    // Both output strings are allocated by the security APIs and freed locally.
    let acl = unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        GetNamedSecurityInfoW(
            &HSTRING::from(path.as_os_str()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut sd,
        )
        .ok()?;
        let _descriptor = Local(HLOCAL(sd.0));
        let mut result = PWSTR::null();
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION,
            &mut result,
            None,
        )?;
        let _string = Local(HLOCAL(result.0.cast()));
        result.to_string()?
    };
    let (owner, access) = acl
        .split_once("D:")
        .ok_or_else(|| anyhow::anyhow!("Missing configuration ACL"))?;
    ensure!(
        owner.strip_prefix("O:") == Some(&sid),
        "Unexpected configuration owner"
    );
    let mut entries = access.split('(');
    let flags = entries.next().unwrap_or_default();
    ensure!(
        !dir || flags.contains('P'),
        "Unprotected configuration directory"
    );
    let mut user = false;
    for ace in entries {
        let fields: Vec<_> = ace.trim_end_matches(')').split(';').collect();
        ensure!(
            fields.len() == 6
                && fields[0] == "A"
                && fields[2] == "FA"
                && (fields[5] == "SY" || fields[5] == sid),
            "Unexpected access to the configuration"
        );
        user |= fields[5] == sid;
    }
    ensure!(user, "Missing private access to the configuration");
    Ok(())
}

#[test]
fn staged_config_is_private_even_in_an_ordinary_temp_directory() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let staged = private_config_temp(dir.path())?;
    assert_eq!(staged.as_file().metadata()?.len(), 0);
    let path = dir.path().join("config.toml");
    staged.persist_noclobber(&path)?;
    check_private(&path, false)
}
