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
            ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
            GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
        },
        Storage::FileSystem::{
            CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ALL_ACCESS, FILE_ATTRIBUTE_TEMPORARY,
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        },
        System::SystemServices::ACCESS_ALLOWED_ACE_TYPE,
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
    // The returned descriptor owns the owner SID and ACL until LocalFree.
    unsafe {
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
        validate_private(sd, &sid, dir)
    }
}

// SAFETY: sd must be a live Windows security descriptor throughout the call.
unsafe fn validate_private(sd: PSECURITY_DESCRIPTOR, sid: &str, dir: bool) -> Result<()> {
    // SDDL can abbreviate a SID in both the owner and ACE fields. Compare the
    // underlying SIDs so aliases cannot change the result of an identity check.
    unsafe {
        let mut expected = PSID::default();
        ConvertStringSidToSidW(&HSTRING::from(sid), &mut expected)?;
        let _expected = Local(HLOCAL(expected.0));
        let mut owner = PSID::default();
        let mut defaulted = Default::default();
        GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted)?;
        ensure!(
            !owner.is_invalid() && IsValidSid(owner).as_bool() && EqualSid(owner, expected).is_ok(),
            "Unexpected configuration owner"
        );
        if dir {
            let (mut control, mut revision) = (0, 0);
            GetSecurityDescriptorControl(sd, &mut control, &mut revision)?;
            ensure!(
                control & SE_DACL_PROTECTED.0 != 0,
                "Unprotected configuration directory"
            );
        }

        let mut present = Default::default();
        let mut acl = std::ptr::null_mut();
        GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted)?;
        ensure!(
            present.as_bool() && !acl.is_null() && IsValidAcl(acl).as_bool(),
            "Missing or invalid configuration ACL"
        );
        let mut user = false;
        for index in 0..u32::from((*acl).AceCount) {
            let mut raw = std::ptr::null_mut();
            GetAce(acl, index, &mut raw)?;
            let header = *raw.cast::<ACE_HEADER>();
            let size = usize::from(header.AceSize);
            let offset = std::mem::offset_of!(ACCESS_ALLOWED_ACE, SidStart);
            // Only a plain allow ACE has this layout. Check the SID header
            // and its variable-length tail before comparing the trustee.
            ensure!(
                u32::from(header.AceType) == ACCESS_ALLOWED_ACE_TYPE
                    && u32::from(header.AceFlags) & INHERIT_ONLY_ACE.0 == 0
                    && size >= offset + std::mem::offset_of!(SID, SubAuthority)
                    && (*raw.cast::<ACCESS_ALLOWED_ACE>()).Mask == FILE_ALL_ACCESS.0,
                "Unexpected configuration permissions"
            );
            let trustee = PSID(raw.byte_add(offset));
            ensure!(
                IsValidSid(trustee).as_bool() && GetLengthSid(trustee) as usize == size - offset,
                "Invalid configuration trustee"
            );
            let is_user = EqualSid(trustee, expected).is_ok();
            ensure!(
                is_user || IsWellKnownSid(trustee, WinLocalSystemSid).as_bool(),
                "Unexpected access to the configuration"
            );
            user |= is_user;
        }
        ensure!(user, "Missing private access to the configuration");
        Ok(())
    }
}

#[test]
fn sid_aliases_require_the_same_owner_and_only_private_access() -> Result<()> {
    // Local Service has the SDDL alias LS. These descriptors exist only in memory.
    let check = |sddl: &str| -> Result<()> {
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
            .expect("valid in-memory security descriptor fixture");
            let _descriptor = Local(HLOCAL(sd.0));
            validate_private(sd, "S-1-5-19", true)
        }
    };
    check("O:LSD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;LS)")?;
    for invalid in [
        "O:BAD:P(A;;FA;;;LS)",
        "O:LSD:P(A;;FA;;;LS)(A;;FA;;;BA)",
        "O:LSD:P(A;;FA;;;SY)",
        "O:LSD:P(A;;FR;;;LS)",
        "O:LSD:P(D;;FA;;;LS)",
        "O:LSD:P(A;OICIIO;FA;;;LS)",
        "O:LSD:(A;;FA;;;LS)",
    ] {
        assert!(check(invalid).is_err());
    }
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
