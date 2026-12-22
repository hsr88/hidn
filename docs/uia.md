# Windows UI Automation test record

**Experimental on both browsers.** This is a one-shot operation. No browser extension, CDP session, profile inspection, keyboard shortcut or background monitor is used by Hidn.

## Observed environment

Local interactive Windows 11 26H2 x86-64, build 26300.10251. Stable Rust 1.97.1, MSVC. Each browser was launched separately with its own disposable profile, horizontal tab strip and `en-US` or `pl` language request. UI language can depend on installation and OS policy. No English label or translated title participates in production recognition.

| Observation | Chrome for Testing 159.0.8154.112 | Microsoft Edge 159.0.4402.72 |
| --- | --- | --- |
| Window | `chrome.exe`, `Chrome_WidgetWin_1`, `BrowserFrameViewWin` | `msedge.exe`, `Chrome_WidgetWin_1`, `EdgeBrowserFrameViewWin` |
| Strip | `HorizontalTabStripRegionViewOld / TabStrip / TabContainer` | `EdgeTabStripRegionView / EdgeTabStrip / EdgeTabContainerImpl` with an additional scroll viewport |
| Native item | `Tab`, TabItem, SelectionItem, position and size | `EdgeTab`, TabItem, SelectionItem, position and size |
| Direct button | `TabCloseButton` with Invoke | `EdgeTabCloseButton` with Invoke |
| Address control checked for focus only | `OmniboxViewViews`, `view_1012` | `OmniboxViewViews`, `view_1017` |
| Committed active URL | Value on the visible `RootWebArea` document root | Value on the visible `RootWebArea` root under the Edge sidebar split views |
| Verified URLs on background TabItems | 0 of 3 | 0 of 3 |
| Two targets followed by two allowed tabs | 2 confirmed closures in each language | 2 confirmed closures in each language |
| Allowed tab and draft checks | Same IDs and order, no page reload, draft signal intact | Same IDs and order, no page reload, draft signal intact |
| Protected background tab behind an allowed selection | Skipped, active ID and document unchanged | Skipped, active ID and document unchanged |
| Reopening the URL in the fixture | Visible until the next explicit scan, which closed only the reopened tab | Visible until the next explicit scan, which closed only the reopened tab |
| Physical Ctrl+Shift+T / session restoration | Manual check outstanding | Manual check outstanding |

These runs used four neutral loopback pages with identical titles and distinct hostnames. The first two were the protected substitutes for messaging and social sites. The third represented a video site and the fourth a form. The fixture set a synthetic unsaved field and emitted a boolean heartbeat while the sentinel remained present. Request counts and UIA runtime IDs checked the surviving pages. This tests page lifetime, not actual media playback, real accounts, cookies or platform-specific applications.

The first matching tab was active. Its removal exposed the second one **through the browser's own selection**. Only then could Hidn verify and close it. The final result was partial on each browser, with two confirmed closures and one remaining background URL unverified. An allowed active tab can leave every private background tab visible. Ordinary installed Chrome, Windows 10, vertical tabs, mixed profiles, collapsed groups, pinning, multi-selection, last-tab replacement and unsaved-changes prompts still need broader manual validation. Simulated edge cases are covered by the core tests.

## Native tab search investigation

- In Chrome, a native `TabStripFlatEdgeButton` on the combo control supported Invoke in the disposable prototype. The organizer exposed `OrganizerTrayView`, `OrganizerPanelView` and an internal `organizer-panel.top-chrome` UI. Its item list exposed `crUrlListItem` controls and action buttons. Neither the control view nor a raw-view probe established an independent trustworthy URL field linking each open local row to its specific tab. Similar labels or search hits cannot establish identity.
- In Edge the `EdgeTabActionsMenuButton` (observed `view_1055`) had no usable Invoke. ExpandCollapse returned E_FAIL (0x80004005). A legacy default action reported success without an unambiguous open-tab list. FullDescription could contain domain text, which was rejected as evidence.
- The prototype used only test processes. The product opens no search panel, never enumerates suggestions, history or remote results and never switches through tabs. Attempts to locate a unique reopen command using the native strip context menu in test profiles did not yield a verified Ctrl+Shift+T control. No global key was sent. The automated re-open launches the same synthetic URL in the same disposable profile, without restoring session history. The [manual mode](testing.md#opt-in-interactive-uia-tests) tests the real shortcut separately.

## Runtime checks

1. A separate [COM MTA worker](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading) runs each browser pass. Connection and transaction timeouts are 900 and 1200 ms. A pass has an 18-second budget. A timeout is partial. An in-flight provider action can have an uncertain result and is never repeated.
2. Enumerate top-level unowned windows, checking the executable, process handle, PID, thread, same Windows session, same user SID, non-elevated token, input desktop, DWM cloaking, visibility and minimized state. A disabled window, active popup or ambiguous dialog blocks work. A PID filter precedes tree access in the tests.
3. Walk immediate children of known browser containers. Reject unexpected structure, duplicate runtime IDs, incomplete or inconsistent position sets, missing selection and multiple selections. On Edge, allow only the observed empty scroll wrappers. No automatic expansion, reordering, unpinning or scrolling occurs. A provider can still omit information undetectably.
4. Only the single visible active document root's URL metadata is needed. The provider may populate it lazily. Request [native wrapper accessibility](https://chromium.googlesource.com/chromium/src/+/main/content/browser/renderer_host/legacy_render_widget_host_win.cc) and retry bounded reads, never visit document children or query text. The omnibox is never used as the target URL. A focused omnibox aborts the pass for that window. For a background tab, require a read-only native tab URL and corroborate this field on the selected tab. No fallback to a title, description, list position or substring exists.
5. Immediately before Invoke, rebuild the window snapshot, require matching identities, selection, address, document and button, then check focus again. An observed foreground change interrupts work. A narrowly scoped exception allows the target itself to come forward immediately after its own Invoke if the [session input timestamp](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getlastinputinfo) has not changed. No keystroke or pointer data is captured. This timestamp cannot prove user intent.
6. Confirm the old ID disappeared and all other IDs remain in order. A background action must preserve the active document. A newly active tab needs a distinct document. Poll at most five times for a changed snapshot, with bounded retries for missing metadata. A closing animation can temporarily expose an old tab count. Tab IDs and all URL data stay in memory only. There is no atomic read-and-invoke operation in UIA. Stop on uncertainty.
7. For a sole target require a validated New Tab action and a means of rechecking the original tab while inactive. Verify a new blank selection, the original ID, hostname and close button before any closure. In the tested versions this prerequisite is typically absent, so the sole tab stays open. Do not dismiss any dialog or close a window as a fallback.

During development, occluded test windows sometimes omitted a visible document, loads were occasionally deferred and foreground changes interrupted verification. Those runs were treated as inconclusive. The harness keeps the fresh window visible, checks page readiness and may create a new isolated trial. Production does not move windows, set the foreground, call SetFocus or override browser flags. A provider's own Invoke can change focus.
