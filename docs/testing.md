# Testing Hidn

Run from the root of a Windows x86-64 checkout on local NTFS. Use the same stable Rust MSVC toolchain and C++ build prerequisites as [the README](../README.md).

## Automated checks

```powershell
npm --prefix crates/hidn-desktop/ui ci
npm --prefix crates/hidn-desktop/ui run build
Push-Location crates/hidn-desktop/ui
npx playwright install --only-shell chromium
npm test
Pop-Location
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked -p hidn-desktop --features installed --all-targets -- -D warnings
cargo test --locked -p hidn-desktop --features installed
cargo build --release
.\target\release\hidn.exe --help
.\target\release\hidn.exe --version
(Get-Item -LiteralPath .\target\release\hidn.exe).Length
```

The regular suite has no need for an interactive desktop. It never writes the system HOSTS file. Run on a filesystem that supports hard links and Windows ACLs. A restricted sandbox can deny creation of the temporary hard link used for the rejection test.

| Layer | Checks |
| --- | --- |
| CLI | clap invariants, required arguments, conflicting flags, version, help, preset output, NO_COLOR, invalid helper requests and error streams |
| Core | IDNA, exact host comparisons, malformed inputs, injection, duplicates, preset merge, password confirmation, verifier parameters, changing credentials and attempt limits |
| Planning | No-write previews, one-shot overrides, repeat lock, failed elevation or write, recovery, reset failure, partial UIA after success |
| Simulated windows | Exact identities, duplicate hosts, active and background tabs, multiple windows, pin or missing button, incomplete lists or groups, multiple selection, changed URL, reorder, dialog, hung or failed action, blank replacement and a restored tab |
| Windows temporary files | Private initialization and ACLs, writer lease, tampering, malformed or duplicate markers, external aliases, byte preservation, sharing failure, hard links, edits during lock, backup, rollback, repeat lock and unlock, active list updates, reset |

## Desktop coverage

The installed suite checks the daily throttle, installer URL, updater policy and password-gated preferences. The [release verifier](distribution.md) also tests the actual signature against modified bytes and a changed version with a simulated older client. It never runs the installer. Playwright covers both footer targets, portable mode, manual checks, update dismissal, failed installation and the password minimum.

The Playwright tests run the compiled interface against an isolated mock IPC transport. They cover first launch, presets, an invalid name, a manual entry, password gates, tray navigation, simulated UAC focus loss, tab warnings and private view dismissal. They do not use browser profiles from the machine. Rust tests use fake startup and browser adapters, an in-memory transaction backend and separate temporary-file Windows tests. No test registers a real login item.

For manual release validation use a disposable Windows VM. Check startup in both modes, closing to the tray, left and right clicks, single-instance reactivation and exit. Exercise both directions of CLI and Desktop locking and unlocking. Check denial and approval under the same Windows account. Confirm that terminating Desktop, rebooting, disabling startup and moving the executable leave the block in place. Restore the verified binary and unlock. Confirm no second setup is required with an existing v0.1.0 configuration. Use disposable browser profiles only.

### v0.2.0 VM results

The local candidate was tested in a disposable, offline Windows 11 Enterprise LTSC x64 VM (build 26100). Desktop created the configuration from a standard user session. The first CLI build could not start because the VM lacked `VCRUNTIME140.dll`. The rebuilt CLI links the VC runtime statically. The same VM ran it without a separate runtime installation.

| Check | Observed result |
|---|---|
| Desktop setup, then CLI lock | Closing Desktop hid the window. After UAC approval the CLI wrote both markers and the exact IPv4 and IPv6 rules for `probe.hidn.test`. |
| Restart with startup enabled | The HOSTS hash stayed the same. Desktop started silently and reopening it showed the original process. Unlocking in Desktop with the shared password restored the original HOSTS bytes. |
| Desktop lock, then CLI unlock | After disabling startup in Settings, locking and terminating Desktop, the rules stayed active. A second restart preserved the HOSTS hash without launching Desktop. CLI unlock restored the original bytes and kept the list. A repeat confirmed exit code 0. |
| Decline the CLI lock prompt | The CLI returned 1, the file remained unchanged and status stayed inactive. |

These checks covered the on-disk rules. Network requests, browser behavior, Windows 10 and migration from v0.1.0 were outside this VM run.

## Offline npm packaging

Use PowerShell 7 on Windows x64 with x64 Node.js and npm. The Windows workflow uses Node.js 24. Build the Rust release first. Run these commands from the workspace root.

```powershell
cargo build --workspace --locked --release
pwsh -File ./npm/pack.ps1
$version = (Get-Content -Raw npm/package.json | ConvertFrom-Json).version
npx --offline --yes "./target/npm/hidnrun-$version.tgz" --help
```

The source manifest is private to prevent accidental publication of a directory without the executable. The script checks the CLI version, stages the launcher with a specific executable and the MIT license, and builds a standalone archive. It checks the archive file list, launches the tarball with npx, tests a local install and an isolated global prefix, and compares both installed executables with the input by SHA-256. These checks use a temporary npm cache and no registry access. They never run setup or change system rules.

The tag workflow uses `-Binary` to select the same path-remapped CLI executable for npm and the ZIP. It stores both EXEs, the CLI ZIP, npm tarball and checksums as workflow artifacts. Neither workflow publishes to npm or creates a GitHub Release. Keep the versions in `npm/package.json`, the Desktop UI, Tauri configuration and `Cargo.toml` aligned.

## Opt-in interactive UIA tests

Use a dedicated non-elevated interactive Windows desktop. Do not interact with the fixture during the run. The tests temporarily display their own windows above other windows. They do not require any personal profiles, accounts, remote debugging, WebDriver, screenshot or external test site.

1. Put a trusted [Chrome for Testing](https://googlechromelabs.github.io/chrome-for-testing/) Windows x64 distribution at `.lab\chrome-win64\chrome.exe`. Make sure the distribution can be run by the browser sandbox. Never disable browser sandboxing. The Edge test expects `C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe`.
2. Run these tests serially. Only the test target launches a loopback HTTP fixture with temporary profiles and process-local resolution of `*.hidn.test`. No change to Windows HOSTS or DNS is required.

```powershell
cargo test --locked -p hidn-windows --lib uia::live -- --ignored --nocapture --test-threads=1
```

3. Each browser runs with `en-US` and `pl` requested. Observe the reports separately. The test checks four synthetic pages with the same title, two original allowed tab IDs, exactly one top-level request per page and an intact draft signal from the fixture. The input field is filled by the synthetic page. No page content is read by the adapter. A second background-only pass verifies that the allowed active tab stays selected.
4. An incomplete startup or changed focus can invalidate a trial. The harness can discard the entire synthetic window and try a fresh disposable profile up to three times. It must complete an uninterrupted trial per language. The application never retries an Invoke. Teardown dismisses only the fixture window identified by the controlled PID. If isolation is uncertain, stop and inspect the test environment.
5. Check [the UIA matrix](uia.md) for what has actually been observed. CI runs only the default suite.

The default test opens the same synthetic URL again in the existing disposable profile. It verifies that the page remains open after the first command and disappears only on another explicit scan. This does not exercise browser session restore.

For the **manual Ctrl+Shift+T variant** in a dedicated VM, set `$env:HIDN_TEST_RESTORE = "manual"` in a fresh PowerShell session and run the same opt-in command. At each prompt, focus only the new fixture browser and press Ctrl+Shift+T once within 30 seconds. The harness will check the restored host, allowed tab identities, lack of reloads and a new explicit scan. Close the test shell afterwards. No code sends keystrokes.

## Manual HOSTS test

**For a disposable Windows VM only.** These steps intentionally exercise real UAC and a real system file in that VM. Do not run them as development automation. Use a snapshot, an account that can approve its own UAC prompt and an ordinary console. Keep personal browsers closed.

1. Verify that no existing Hidn setup, markers or conflicting `private.example.test` aliases exist. Preserve a VM snapshot. Record the original bytes and security descriptor privately. Stop on an unexpected file or ownership issue.
2. Run the following in a normal PowerShell session. At setup choose no presets, approve the empty list and decline tab closing. Type a disposable password only at the private prompts.

```powershell
$hidn = ".\target\release\hidn.exe"
$file = Join-Path ([Environment]::SystemDirectory) "drivers\etc\hosts"
$original = (Get-FileHash -LiteralPath $file).Hash
$security = (Get-Acl -LiteralPath $file).Sddl
& $hidn init
& $hidn add private.example.test
& $hidn lock --dry-run
(Get-FileHash -LiteralPath $file).Hash -eq $original
& $hidn doctor
```

3. The hash should match and the dry run should not prompt for UAC. Run `& $hidn lock --no-close-tabs`. First cancel UAC and confirm exit 1 with unchanged bytes. Run it again and approve. Confirm exit 0, one marked block with a single IPv4/IPv6 pair, the expected backup and inactive tab automation. Repeat lock and check for no duplicate entries. Check the original DACL privately. This is a rule test. A reserved `.test` hostname is not expected to resolve publicly.
4. Check `& $hidn unlock --dry-run` with the password and verify the block remains. Then perform the cleanup.

```powershell
& $hidn unlock
& $hidn status
(Get-FileHash -LiteralPath $file).Hash -eq $original
(Get-Acl -LiteralPath $file).Sddl -eq $security
& $hidn reset
```

5. The checks should be true on a quiet VM. If anything differs, preserve the current file, inspect changes and follow [recovery](security.md#recovery). Never overwrite someone else's changes with a backup. Confirm that no rules remain before removing any reviewed test backups. Revert the disposable VM snapshot.

## Manual browser matrix

Use independent disposable profiles and neutral pages on an isolated test machine. Use a lab domain with an existing test endpoint and no private data. For example, use the test harness hostnames above with a lab-only browser resolver and local fixture. Record only version, requested language, counts, pass or skip and reason.

- Prepare four tabs with identical titles. Put the first protected tab in front, then the second, a playing test video and a form with a typed sentinel. Set only the first two names as protected. Run `hidn lock --close-tabs`. Verify surviving IDs or visible order, uninterrupted playback and the exact draft without a reload. Repeat with the allowed form active. Unidentified background hosts must be skipped.
- Repeat with pinned tabs, grouped and collapsed tabs, vertical tabs, multiple profiles, minimized windows, a second desktop and an elevated window. Incomplete structures or inaccessible windows should be skipped with a partial result. Verify that no other desktop, group or browser window was controlled.
- Try a last target tab. Its window must survive. If a replacement cannot be verified, expect a warning and an untouched original. Try a multi-selection and a page with an unsaved-changes dialog. No confirmation or group closure is permitted.
- Reorder, navigate or change focus while scanning. Expect the affected window to stop. Use an unsupported layout and a browser with no open windows to distinguish partial scans from absence.
- After the command exits, manually press **Ctrl+Shift+T in the disposable browser**. Check if a tab is restored and whether cached content remains visible. Wait and confirm that Hidn does nothing automatically. Another explicit lock can try to close a verified restored tab. Never count session restore as prevented. Unlock and reset inside the test VM.
