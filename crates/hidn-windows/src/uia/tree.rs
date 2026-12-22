use super::{Layout, session::Candidate};
use hidn_core::{Host, tabs::*};
use std::{
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::HWND, System::Ole::*, UI::Accessibility::*},
    core::Interface,
};

type Element = IUIAutomationElement;

// Windows exposes one session idle timestamp. No keys, positions or event stream.
fn input_tick() -> Option<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe { GetLastInputInfo(&mut info) }
        .as_bool()
        .then_some(info.dwTime)
}

fn unsupported<T>(_: T) -> Issue {
    Issue::Unsupported
}

fn runtime_id(element: &Element) -> Scan<Id> {
    // UIA allocates a one-dimensional SAFEARRAY of signed 32-bit integers.
    // Always release the array, including on a failed element read.
    unsafe {
        let array = element.GetRuntimeId().map_err(unsupported)?;
        if array.is_null() {
            return Err(Issue::Incomplete);
        }
        let result = (|| {
            if SafeArrayGetDim(array) != 1 || SafeArrayGetElemsize(array) != 4 {
                return Err(Issue::Incomplete);
            }
            let lo = SafeArrayGetLBound(array, 1).map_err(unsupported)?;
            let hi = SafeArrayGetUBound(array, 1).map_err(unsupported)?;
            if hi < lo || hi.saturating_sub(lo) > 64 {
                return Err(Issue::Incomplete);
            }
            (lo..=hi)
                .map(|i| {
                    let mut n = 0i32;
                    SafeArrayGetElement(array, &i, (&mut n as *mut i32).cast())
                        .map_err(unsupported)?;
                    Ok(n)
                })
                .collect()
        })();
        let _ = SafeArrayDestroy(array);
        result
    }
}

fn class(e: &Element) -> Scan<String> {
    // The returned BSTR owns its storage.
    unsafe {
        e.CurrentClassName()
            .map(|s| s.to_string())
            .map_err(unsupported)
    }
}

fn value(e: &Element) -> Option<String> {
    // Only called on a native tab or the active document root, never its descendants.
    unsafe {
        let pattern = e
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .ok()?;
        if e.CurrentControlType().ok()? == UIA_TabItemControlTypeId
            && !pattern.CurrentIsReadOnly().ok()?.as_bool()
        {
            return None;
        }
        pattern.CurrentValue().ok().map(|s| s.to_string())
    }
}

fn address_from_url(url: &str) -> Address {
    match url {
        "chrome://newtab/" | "chrome://new-tab-page/" | "edge://newtab/" | "about:blank" => {
            Address::Blank
        }
        _ => Host::from_document(url)
            .map(Address::Web)
            .unwrap_or(Address::Unknown),
    }
}

struct Live {
    snapshot: Snapshot,
    buttons: Vec<(Id, Element)>,
}

pub(super) struct Client<'a> {
    pub api: &'a IUIAutomation,
    pub layout: &'a Layout,
    pub candidate: &'a Candidate,
    pub focus: HWND,
    pub deadline: Instant,
    pub invoked: Option<u32>,
}

impl Client<'_> {
    fn guard(&self) -> Scan<()> {
        if Instant::now() >= self.deadline {
            return Err(Issue::Timeout);
        }
        self.candidate.guard(self.focus)
    }

    fn children(&self, parent: &Element) -> Scan<Vec<Element>> {
        // Restrict walking to immediate control-view children of a known container.
        let mut result = Vec::new();
        unsafe {
            let walker = self.api.ControlViewWalker().map_err(unsupported)?;
            let mut item = walker.GetFirstChildElement(parent);
            while let Ok(child) = item {
                if Instant::now() >= self.deadline {
                    return Err(Issue::Timeout);
                }
                if result.len() >= 256 {
                    return Err(Issue::Incomplete);
                }
                item = walker.GetNextSiblingElement(&child);
                result.push(child);
            }
            if let Err(e) = item
                && e.code().is_err()
                && e.code() != windows::Win32::Foundation::E_POINTER
            {
                return Err(Issue::Incomplete);
            }
        }
        Ok(result)
    }

    fn find(&self, parent: &Element, name: &str) -> Scan<Element> {
        let mut found = None;
        for child in self.children(parent)? {
            if class(&child)? == name && found.replace(child).is_some() {
                return Err(Issue::Incomplete);
            }
        }
        found.ok_or(Issue::Unsupported)
    }
    fn path(&self, root: &Element, names: &[&str]) -> Scan<Element> {
        names.iter().try_fold(root.clone(), |p, n| self.find(&p, n))
    }

    // Fixture setup only. Focus the already selected control in the new
    // disposable window, so that the test does not depend on launcher focus.
    #[cfg(test)]
    pub(super) fn focus_fixture(&self) -> Scan<()> {
        self.guard()?;
        let (_, _, region) = self.browser()?;
        let strip = self.path(&region, &[self.layout.strip, self.layout.container])?;
        for element in self.children(&strip)? {
            if class(&element)? != self.layout.tab {
                continue;
            }
            unsafe {
                if element
                    .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                    .map_err(unsupported)?
                    .CurrentIsSelected()
                    .map_err(unsupported)?
                    .as_bool()
                {
                    return element.SetFocus().map_err(unsupported);
                }
            }
        }
        Err(Issue::Incomplete)
    }

    fn document(&self, browser: &Element) -> Scan<(Id, Address)> {
        let mut parent = browser.clone();
        for _ in 0..self.layout.sidebars {
            parent = self.find(&parent, "SidebarContentsSplitView")?
        }
        let content = self.find(&parent, "MultiContentsView")?;

        let mut docs = Vec::new();
        for child in self.children(&content)? {
            if unsafe { child.CurrentControlType().map_err(unsupported)? }
                != UIA_DocumentControlTypeId
                && matches!(class(&child)?.as_str(), "Chrome_WidgetWin_1" | "View")
            {
                docs.extend(self.children(&child)?);
            } else {
                docs.push(child)
            }
        }
        let mut active = None;
        // Only the root's URL metadata is used. Do not query names, text or forms.
        for doc in docs {
            unsafe {
                if doc.CurrentControlType().map_err(unsupported)? != UIA_DocumentControlTypeId {
                    continue;
                }
                if active.is_some()
                    || doc.CurrentAutomationId().map_err(unsupported)? != "RootWebArea"
                    || doc.CurrentIsOffscreen().map_err(unsupported)?.as_bool()
                {
                    return Err(Issue::Incomplete);
                }
            }
            let url = value(&doc).ok_or(Issue::Unverified)?;
            let address = address_from_url(&url);
            active = Some((runtime_id(&doc)?, address));
        }
        if active.is_none() {
            // A newly contacted Chromium provider can initially hide the renderer
            // from the control view. Query the host wrapper to request metadata.
            unsafe {
                for hwnd in self.candidate.render_hosts() {
                    let mut raw = std::ptr::null_mut();
                    if AccessibleObjectFromWindow(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::OBJID_CLIENT.0 as u32,
                        &IAccessible::IID,
                        &mut raw,
                    )
                    .is_ok()
                        && !raw.is_null()
                    {
                        let acc = IAccessible::from_raw(raw);
                        // Only the role of the native client, never text or descendants.
                        let _ = acc.get_accRole(&0i32.into());
                    }
                    if let Ok(provider) = self.api.ElementFromHandle(hwnd) {
                        let _ = provider.CurrentControlType();
                        let _ = provider
                            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
                        let _ = provider
                            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId);
                    }
                }
            }
        }
        active.ok_or(Issue::Unverified)
    }

    fn button(
        &self,
        parent: &Element,
        name: &str,
        buttons: &mut Vec<(Id, Element)>,
    ) -> Scan<Option<Id>> {
        let Ok(b) = self.find(parent, name) else {
            return Ok(None);
        };
        // Require an exposed, enabled button belonging to this browser process.
        unsafe {
            if b.CurrentProcessId().map_err(unsupported)? as u32 != self.candidate.pid
                || b.CurrentControlType().map_err(unsupported)? != UIA_ButtonControlTypeId
                || !b.CurrentIsEnabled().map_err(unsupported)?.as_bool()
                || b.CurrentIsOffscreen().map_err(unsupported)?.as_bool()
                || b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                    .is_err()
            {
                return Ok(None);
            }
        }
        let id = runtime_id(&b)?;
        if buttons.iter().any(|(i, _)| i == &id) {
            return Err(Issue::Incomplete);
        }
        buttons.push((id.clone(), b));
        Ok(Some(id))
    }

    fn snapshot(&self) -> Scan<Live> {
        self.guard()?;
        let (window, browser, region) = self.browser()?;
        let strip = self.path(&region, &[self.layout.strip, self.layout.container])?;
        let mut elements = Vec::new();
        for element in self.children(&strip)? {
            if self.layout.exe == "msedge.exe" && class(&element)? == "ScrollView" {
                for viewport in self.children(&element)? {
                    if class(&viewport)? != "ScrollView::Viewport" {
                        return Err(Issue::Incomplete);
                    }
                    for filler in self.children(&viewport)? {
                        if class(&filler)? != "View" || !self.children(&filler)?.is_empty() {
                            return Err(Issue::Incomplete);
                        }
                    }
                }
                continue;
            }
            elements.push(element);
        }
        let mut buttons = Vec::new();
        let mut tabs = Vec::new();
        let mut document = None;
        let mut tab_value_verified = false;
        for (index, e) in elements.iter().enumerate() {
            // Require a direct native tab with a complete, stable position set.
            if class(e)? != self.layout.tab {
                return Err(Issue::Incomplete);
            }
            let selected = unsafe {
                if e.CurrentProcessId().map_err(unsupported)? as u32 != self.candidate.pid
                    || e.CurrentControlType().map_err(unsupported)? != UIA_TabItemControlTypeId
                    || !e.CurrentIsEnabled().map_err(unsupported)?.as_bool()
                {
                    return Err(Issue::Incomplete);
                }
                let info: IUIAutomationElement4 = e.cast().map_err(unsupported)?;

                if info.CurrentSizeOfSet().map_err(unsupported)? != elements.len() as i32
                    || info.CurrentPositionInSet().map_err(unsupported)? != index as i32 + 1
                {
                    return Err(Issue::Incomplete);
                }
                e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                )
                .map_err(unsupported)?
                .CurrentIsSelected()
                .map_err(unsupported)?
                .as_bool()
            };
            let address = if selected {
                let (root, address) = self.document(&browser)?;
                document = Some(root);
                tab_value_verified = address != Address::Unknown
                    && value(e).as_deref().map(address_from_url).as_ref() == Some(&address);
                address
            } else {
                value(e)
                    .as_deref()
                    .and_then(Host::from_document)
                    .map(Address::Web)
                    .unwrap_or(Address::Unknown)
            };
            tabs.push(Tab {
                id: runtime_id(e)?,
                close: self.button(e, self.layout.close, &mut buttons)?,
                selected,
                address,
            });
        }
        // A provider with an uncorroborated tab value must not drive background
        // actions, even when the current selection is a new tab.
        if !tab_value_verified {
            for tab in tabs.iter_mut().filter(|tab| !tab.selected) {
                tab.address = Address::Unknown;
            }
        }
        // Opening a blank would hide the current document. Do not even try it
        // unless this tab also offers a dedicated URL for the follow-up check.
        let new_tab = if elements.len() == 1 && tab_value_verified {
            self.button(&region, self.layout.new_tab, &mut buttons)?
        } else {
            None
        };
        let snapshot = Snapshot {
            window,
            document,
            tabs,
            new_tab,
        };
        snapshot.check()?;
        self.guard()?;
        Ok(Live { snapshot, buttons })
    }

    fn browser(&self) -> Scan<(Id, Element, Element)> {
        let root =
            unsafe { self.api.ElementFromHandle(self.candidate.hwnd) }.map_err(unsupported)?;
        let _ = unsafe {
            root.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
        };
        let browser = self.path(
            &root,
            &[
                "BrowserRootView",
                "NonClientView",
                self.layout.frame,
                "BrowserView",
            ],
        )?;
        let bar = self.path(
            &browser,
            &[
                "TopContainerView",
                self.layout.toolbar,
                "LocationBarView",
                "OmniboxViewViews",
            ],
        )?;
        // An edited omnibox, prompt, or separate panel invalidates the association.
        unsafe {
            if root.CurrentProcessId().map_err(unsupported)? as u32 != self.candidate.pid
                || root.CurrentNativeWindowHandle().map_err(unsupported)? != self.candidate.hwnd
                || bar.CurrentAutomationId().map_err(unsupported)? != self.layout.address_id
                || bar
                    .CurrentHasKeyboardFocus()
                    .map_err(unsupported)?
                    .as_bool()
            {
                return Err(Issue::Changed);
            }
            for child in self.children(&browser)? {
                if child.CurrentControlType().map_err(unsupported)? == UIA_WindowControlTypeId
                    || child
                        .cast::<IUIAutomationElement9>()
                        .is_ok_and(|v| v.CurrentIsDialog().is_ok_and(|b| b.as_bool()))
                    || matches!(
                        class(&child)?.as_str(),
                        "OrganizerTrayView" | "DialogClientView" | "BubbleDialogDelegateView"
                    )
                {
                    return Err(Issue::Dialog);
                }
            }
        }
        let region = self.find(&browser, self.layout.region)?;
        Ok((runtime_id(&root)?, browser, region))
    }
}

impl Window for Client<'_> {
    fn read(&mut self) -> Scan<Snapshot> {
        // Chromium can foreground its own window during Invoke. Only accept that
        // exact transition on the first verification read with no intervening input.
        if let Some(tick) = self.invoked.take() {
            let foreground =
                unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
            if foreground == self.candidate.hwnd && input_tick() == Some(tick) {
                self.focus = foreground;
            }
        }
        // Some providers populate the root URL only after first accessibility contact.
        for attempt in 0..9 {
            match self.snapshot() {
                Err(Issue::Unverified | Issue::Unsupported) if attempt < 8 => {
                    self.wait_for_change()
                }
                other => return other.map(|s| s.snapshot),
            }
        }
        Err(Issue::Unverified)
    }

    fn invoke(&mut self, expected: &Snapshot, button: &Id) -> Scan<()> {
        let live = self.snapshot()?;
        if live.snapshot != *expected {
            return Err(Issue::Changed);
        }
        let (_, element) = live
            .buttons
            .iter()
            .find(|(id, _)| id == button)
            .ok_or(Issue::NoButton)?;
        let action = unsafe {
            element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
        }
        .map_err(|_| Issue::NoButton)?;
        self.guard()?;
        // Never retry an invocation. Its result is checked against a new snapshot.
        let tick = input_tick();
        unsafe { action.Invoke() }.map_err(|_| Issue::InvokeFailed)?;
        self.invoked = tick;
        Ok(())
    }
    fn wait_for_change(&self) {
        thread::sleep(Duration::from_millis(170));
    }
}
