use crate::security::{Owned, current, identity};
use hidn_core::tabs::{Issue, Scan};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::{RemoteDesktop::ProcessIdToSessionId, StationsAndDesktops::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PWSTR},
};

pub(super) struct Candidate {
    pub hwnd: HWND,
    pub pid: u32,
    pub tid: u32,
    _handle: Owned,
}
struct List {
    filter: Option<u32>,
    items: Vec<(HWND, u32, u32)>,
}

unsafe extern "system" fn collect(hwnd: HWND, arg: LPARAM) -> BOOL {
    // EnumWindows calls synchronously, with our live List as its only context.
    unsafe {
        let list = &mut *(arg.0 as *mut List);
        let mut pid = 0;
        let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if list.filter.is_some_and(|p| pid != p) {
            return true.into();
        }
        let mut class = [0u16; 80];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        if class[..len]
            .iter()
            .copied()
            .eq("Chrome_WidgetWin_1".encode_utf16())
            && IsWindowVisible(hwnd).as_bool()
            && GetWindow(hwnd, GW_OWNER).is_err()
        {
            list.items.push((hwnd, pid, tid));
        }
        true.into()
    }
}

fn desktop_name(desk: HDESK) -> Scan<Vec<u16>> {
    let mut name = [0u16; 128];
    let mut n = 0;
    // The OS receives the byte length of this exact output buffer.
    unsafe {
        GetUserObjectInformationW(
            HANDLE(desk.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            size_of_val(&name) as u32,
            Some(&mut n),
        )
    }
    .map_err(|_| Issue::Access)?;
    Ok(name.into_iter().take_while(|c| *c != 0).collect())
}

pub(super) fn candidates(exe: &str, filter: Option<u32>) -> Scan<(Vec<Candidate>, bool)> {
    let (our_sid, admin) = current().map_err(|_| Issue::Access)?;
    if admin {
        return Err(Issue::Access);
    }
    let mut list = List {
        filter,
        items: Vec::new(),
    };
    let mut found = Vec::new();
    let mut incomplete = false;
    // Inspect only top-level window metadata and query-limited process tokens.
    unsafe {
        EnumWindows(Some(collect), LPARAM(&mut list as *mut List as isize))
            .map_err(|_| Issue::Access)?;
        let mut session = 0;
        ProcessIdToSessionId(GetCurrentProcessId(), &mut session).map_err(|_| Issue::Access)?;
        if session == 0 {
            return Err(Issue::Access);
        }
        for (hwnd, pid, tid) in list.items {
            let mut other = 0;
            if ProcessIdToSessionId(pid, &mut other).is_err() || session != other {
                continue;
            }
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                incomplete = true;
                continue;
            };
            let handle = Owned(h);
            let mut name = [0u16; 1024];
            let mut n = name.len() as u32;
            if QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_FORMAT(0),
                PWSTR(name.as_mut_ptr()),
                &mut n,
            )
            .is_err()
            {
                incomplete = true;
                continue;
            }
            let path = String::from_utf16_lossy(&name[..n as usize]);
            if !path
                .rsplit('\\')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(exe))
            {
                continue;
            }
            if !matches!(identity(h),Ok((sid,false)) if sid==our_sid) {
                incomplete = true;
                continue;
            }
            found.push(Candidate {
                hwnd,
                pid,
                tid,
                _handle: handle,
            });
        }
    }
    Ok((found, incomplete))
}

impl Candidate {
    pub fn render_hosts(&self) -> Vec<HWND> {
        unsafe extern "system" fn renderer(hwnd: HWND, arg: LPARAM) -> BOOL {
            // Only request the native accessibility provider, never enumerate
            // page controls. The callback borrows the vector synchronously.
            unsafe {
                let mut pid = 0;
                let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let (owner, out) = &mut *(arg.0 as *mut (u32, Vec<HWND>));
                let mut buf = [0; 64];
                let len = GetClassNameW(hwnd, &mut buf) as usize;

                if *owner == pid
                    && IsWindowVisible(hwnd).as_bool()
                    && buf[..len]
                        .iter()
                        .copied()
                        .eq("Chrome_RenderWidgetHostHWND".encode_utf16())
                {
                    out.push(hwnd);
                }
                true.into()
            }
        }
        let mut out = (self.pid, Vec::new());
        unsafe {
            let _ = EnumChildWindows(
                Some(self.hwnd),
                Some(renderer),
                LPARAM(&mut out as *mut _ as isize),
            );
        }
        out.1
    }

    pub fn guard(&self, focus: HWND) -> Scan<()> {
        // Check the window and desktop again before each interaction.
        unsafe {
            let mut pid = 0;
            if GetWindowThreadProcessId(self.hwnd, Some(&mut pid)) != self.tid
                || pid != self.pid
                || !IsWindowVisible(self.hwnd).as_bool()
                || GetForegroundWindow() != focus
                || focus.0.is_null()
            {
                return Err(Issue::Changed);
            }
            let active = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS)
                .map_err(|_| Issue::Access)?;
            let name = desktop_name(active);
            let _ = CloseDesktop(active);
            if name? != desktop_name(GetThreadDesktop(self.tid).map_err(|_| Issue::Access)?)? {
                return Err(Issue::Access);
            }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(
                self.hwnd,
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                4,
            )
            .map_err(|_| Issue::Access)?;
            if cloaked != 0 {
                return Err(Issue::Access);
            }
            if IsIconic(self.hwnd).as_bool() {
                return Err(Issue::Minimized);
            }
            let popup = GetLastActivePopup(self.hwnd);
            if (popup != self.hwnd && IsWindowVisible(popup).as_bool())
                || GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_DISABLED.0 != 0
            {
                return Err(Issue::Dialog);
            }
        }
        Ok(())
    }
}
