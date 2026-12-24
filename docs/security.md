# Security model and recovery

## Intended use

Hidn helps an owner lend an unlocked Windows computer for a short time. Its password gates Hidn operations. It cannot isolate someone already running programs as the same user. That user can read or replace files they own. An administrator can take ownership or edit HOSTS. Use a separate Windows account for a stronger boundary. The unauthenticated lock command can disrupt access and, if enabled, close tabs. Save drafts before using it.

HOSTS affects every account and exposes the configured names while active. Other software can retain connections, cache addresses, use proxies, perform independent DNS resolution or connect by IP. Loopback handling can vary. Rules point each exact name to `0.0.0.0` and `::`. Verification checks the file, with no DNS flush, connection test or network request. Existing pages, notifications, PWAs, native apps, cached data and other browsers may still expose content. Restoring a session or pressing Ctrl+Shift+T can bring closed tabs back. Hidn leaves history, credentials, cookies and session data alone.

## Password and storage

Desktop exposes counts and lock status without a password. Opening the list or settings requires the password. A successful check grants a random, single-scope editing ticket for up to three minutes. A save compares the current configuration and lock state with the authorized snapshot. Unlock always checks the password separately. Closing the window discards form data and invalidates the ticket. Leaving a private view also clears it. An in-progress Windows approval can temporarily take focus while a change completes.

The Desktop UI handles password strings in WebView2 memory, including the first setup step until setup finishes. It sends them through local Tauri IPC. It does not persist them in browser storage or pass them on a command line. JavaScript and IPC copies have no guaranteed erasure time. The CLI attempt limit below applies to each CLI invocation. Desktop verifies one submission at a time.

- Setup requires two matching entries up to 1024 bytes. The minimum defaults to 10 Unicode scalar values. Owners can choose 6–32 for new passwords. Short passwords increase offline guessing risk. Changing the minimum never changes verification of the existing password. Use a long unique passphrase. `rpassword` prompts without echo. Owned secret strings are zeroized on drop. OS buffers and transient library allocations are outside this guarantee.
- The verifier uses Argon2id v19, 64 MiB, three iterations, one lane, a fresh 16-byte random salt and a 32-byte result. The fixed PHC parameters are checked before verification. See [OWASP password storage guidance](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html). There are three attempts per invocation. A restart resets the limit. Offline guessing remains possible.
- `%LOCALAPPDATA%\Hidn\config.toml` contains plaintext hostnames and the verifier. Windows resolves Local AppData for the current token. Hidn explicitly assigns the current user as owner of the directory and each new configuration file at creation. A protected DACL grants access to that user and SYSTEM. Hidn checks the staged file before writing the verifier and checks the saved file again after replacement. It rejects reparse points and multi-link files, serializes writers and checks the previous config again before saving. Local NTFS with ordinary per-user ownership is expected.
- Passwords are never accepted as arguments. Hostnames and URLs passed to `add` or `remove` may appear in shell history. Prefer bare hostnames. Avoid URLs with sensitive paths or queries.

## Desktop network access

Installed Desktop checks the public GitHub Releases feed once a day by default. GitHub and its download hosts receive ordinary HTTPS request metadata such as an IP address. Checks send no Hidn password, list, configuration or machine identifier. You can disable checks in Settings. Explicitly choosing a link opens your browser. Blocking and unlocking work offline. The portable app and CLI have no update check.

The updater accepts a newer stable installer at the expected release URL. Tauri verifies the artifact and its signed version against the bundled public key. An invalid download never reaches the installer. This is separate from Windows publisher verification. See [distribution](distribution.md).

## Elevation and file safety

Start the CLI in an ordinary console. A change to the system file prompts for UAC using the **same account**. Elevating as another user cannot load this user's matching journal. The helper accepts only a validated transaction ID. It derives the action from the private configuration and resolves the system target through `GetSystemDirectoryW`. There is no user-selectable path, executable, command string or file payload. An elevated parent skips browser work. Run only a trusted, locally built or verified executable from a directory you control.

Only a matched `# BEGIN HIDN <id>` through `# END HIDN <id>` section may change. Conflicts with external aliases, unpaired IPv4/IPv6 rules, malformed markers or an unexpected owner halt the operation. The parser preserves external bytes, comments, BOM, mixed CRLF/LF and missing final newline. It supports non-NUL byte encodings and BOM-marked UTF-16 LE/BE. Unsupported encodings or files larger than 4 MiB fail closed. Preserving an encoding does not imply Windows will resolve it.

The helper holds a read handle denying competing writers, stages a sibling, flushes it, checks current bytes and calls [ReplaceFileW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew) without ignoring ACL merge errors. It checks displaced bytes and the new managed set. It retains the first clean `hosts.hidn-<id>.bak` beside HOSTS. Subsequent replacements use transaction-specific backups, removed only after verification. A failed check can roll back only while the live file still equals the staged bytes. An independent rename, crash, disk failure or security software can still interrupt the operation. These checks do not provide a distributed transaction across both files.

## Recovery

If Desktop says “Invalid configuration” after an upgrade or a restart, check which copy Windows opened first. An older portable build can reject settings saved by a newer version. Right-click the tray icon, choose **Exit Hidn**, then open the current version from the Start menu. Closing the window leaves the old process running. If the current version works, check **Start with Windows** in Settings and keep the configuration intact.

1. Stop other Hidn invocations. Run `hidn doctor` and `hidn status` from the original account. Do not send anyone the config, PHC string, HOSTS, backups, browser addresses or dumps.
2. If a valid journal exists and the observed block is exactly the old or intended set, the next modifying command reconciles it. A read-only check never commits it. Retry the intended command. On reset failure the configuration remains available unless rule removal and deletion already succeeded.
3. If markers are damaged, the account changed or the password is lost, the machine owner can use an elevated editor. Preserve separate copies of the **current** file and configuration before manual edits. Compare the ID in the config, if available, with both markers in `%SystemRoot%\System32\drivers\etc\hosts`. Review the matching backup and any transaction backup. Remove only the confirmed Hidn lines and markers. Preserve all unrelated changes, encoding and permissions. Never overwrite the entire live file from an old backup. If the file itself is missing, review the newest displaced copy and restore the missing content with administrator help before proceeding.
4. After confirming that the Hidn block is gone, rename the private Hidn configuration directory to a secure recovery location if the password or configuration is unusable. Start `hidn init` again. Verify status before discarding any recovery material. Any ambiguous ownership or unrelated changes require review by the machine owner.
5. Recovery backups can contain private entries from other applications. Keep them protected and remove only verified, obsolete Hidn backups when the owner no longer needs them.
