<p align="center">
  <img src="docs/assets/hidn-cat.svg" width="344" alt="The black Hidn cat peeking over a terminal" />
</p>

<h1 align="center">Hidn</h1>

<p align="center">
  <strong>Stay signed in. Stay private.</strong><br />
  <a href="https://hidn.run">hidn.run</a> · <a href="#run-with-npm">npm and npx</a> · <a href="#commands">Commands</a> · <a href="LICENSE">MIT license</a>
</p>

Hidn 0.1.0 is a Windows command-line tool for temporarily blocking selected hostnames when you lend someone your computer. It can also make **one pass** over ordinary Chrome and Edge windows to close tabs whose hosts it can verify. The command then exits.

[Download for Windows x64](https://github.com/hsr88/hidn/releases/download/v0.1.0/hidn-v0.1.0-windows-x86_64.zip) · [SHA-256 checksums](https://github.com/hsr88/hidn/releases/download/v0.1.0/SHA256SUMS.txt) · [Release notes](https://github.com/hsr88/hidn/releases/tag/v0.1.0)

You can run Hidn with [`hidnrun` on npm](https://www.npmjs.com/package/hidnrun), published by Krystian Welcel (hsr88), or [build it from source](#build-from-source). Tab closing is experimental.

## Before you start

- **The block stays in place after a restart or shutdown.** `hidn lock` saves the rules in the Windows HOSTS file. You can close the terminal. Hidn doesn't need to run in the background. Use `hidn unlock` to remove the rules and keep your saved list.
- HOSTS is machine-wide. Other Windows accounts are affected and can see the names. The password gates Hidn operations. It cannot stop an administrator or someone with access to your files.
- Existing connections, cached pages, alternative resolvers, proxies, app notifications, other browsers and PWAs may still expose content. File verification does not test connectivity.
- Closing tabs can discard drafts. The optional scan covers open profiles on the current interactive desktop. A matching tab can remain visible. Review all windows before handing over the computer.
- Ctrl+Shift+T or session restore can reopen a closed tab. Hidn leaves history, cookies and sign-in data alone. It never reopens tabs on unlock. For stronger protection, use a separate Windows account.

## Run the Windows download

The executable is unsigned. In PowerShell, compare the hash of the downloaded ZIP with its entry in `SHA256SUMS.txt`. Stop if they differ.

```powershell
Get-FileHash .\hidn-v0.1.0-windows-x86_64.zip -Algorithm SHA256
```

Extract the ZIP, open a normal PowerShell window in the extracted folder and run `.\hidn.exe --help`. No installer or Node.js runtime is required.

## Run with npm

With x64 Node.js and npm on Windows, open a normal PowerShell window. Run these commands to see the help and built-in presets without changing your settings.

```powershell
npx hidnrun --help
npx hidnrun presets
```

For everyday use, install the `hidnrun` package once. It adds the shorter `hidn` command to your terminal.

```powershell
npm install --global hidnrun
hidn --version
```

The [npm package](https://www.npmjs.com/package/hidnrun) by `hsr88` includes the native Windows executable. The launcher passes commands to it and preserves the interactive console and exit codes. There are no package dependencies or installation scripts. If you need to unlock offline, install it before locking or keep a verified copy of `hidn.exe`. The standalone executable works without Node.js.

## Build from source

Use a native x86-64 Windows 10 or 11 machine with stable Rust MSVC (1.90 or later), Visual Studio C++ Build Tools and a Windows SDK. The application was tested on Windows 11. From the workspace root run the following commands.

```powershell
cargo build --locked --release
.\target\release\hidn.exe --version
.\target\release\hidn.exe --help
```

The output is `target\release\hidn.exe`. No installer or PATH change is needed. The executable runs locally without a service, extension or outbound network client. Only the opt-in browser **tests** use loopback fixtures. See [testing](docs/testing.md) for all checks, including [offline npm packaging](docs/testing.md#offline-npm-packaging).

## Quick start

Open a normal PowerShell window in the folder containing `hidn.exe`. Use a disposable machine or VM for the first write test. If you installed Hidn globally, set `$hidn = "hidn"` instead of the local path. The first three commands after setup below leave the system file untouched.

```powershell
$hidn = ".\hidn.exe"
& $hidn init
& $hidn add private.example.test
& $hidn lock --dry-run
& $hidn status
```

At setup, press Enter to select no presets, approve the list, leave tab closing disabled and enter a new password twice. The test hostname is reserved for examples. A dry run performs no elevation or UIA scan. See [the reversible test](docs/testing.md#manual-hosts-test) before trying a real write.

For everyday use, choose exactly the names your browser uses. Remove the example first if you followed the steps above. Save drafts before requesting tab closure. Approve a system file change through UAC **under the same account**.

```powershell
& $hidn remove private.example.test
& $hidn add facebook.com www.facebook.com messenger.com www.messenger.com
& $hidn lock --close-tabs --dry-run
& $hidn lock --close-tabs
& $hidn status
& $hidn unlock
```

## Commands

Use `hidn` below as shorthand for the executable path.

| Command | Behavior |
| --- | --- |
| `hidn`, `hidn status` | Actual managed state and counts. No list or browser scan |
| `hidn init` | Set a password and preferences once. No tab closing unless explicitly chosen |
| `hidn presets` | Show the bundled sets without reading the saved list |
| `hidn add facebook.com messenger.com` | Authenticate, preview and save exact names |
| `hidn add https://www.facebook.com/messages/` | Add the **whole** `www.facebook.com` host |
| `hidn add --preset social` | Merge an editable set. Repeat the flag for multiple sets |
| `hidn remove facebook.com instagram.com` | Authenticate and remove exact names. Removing the last active name unlocks |
| `hidn list` | Authenticate and show the saved names |
| `hidn lock` | Verify or install HOSTS rules. Use the saved tab setting |
| `hidn lock --close-tabs`, `hidn lock --no-close-tabs` | Override the preference for this run only. Flags conflict |
| `hidn lock --dry-run` | Preview count and tab policy. Accepts either override. Browser matches are unknown |
| `hidn unlock`, `hidn unlock --dry-run` | Authenticate and remove only Hidn rules or preview removal |
| `hidn password` | Enter the current password and the new password twice |
| `hidn settings --close-tabs`, `hidn settings --no-close-tabs` | Authenticate and save the preference |
| `hidn doctor` | Read-only checks for local configuration, permissions, HOSTS, conflicts, backup and UIA |
| `hidn reset` | Authenticate and type `RESET`. Remove the managed block before deleting configuration |
| `hidn --help`, `hidn --version` | Show help or the build version |

Adding or removing entries while locked updates the active rules. Neither command closes tabs. Lock requires no password, including a one-shot override. It can be repeated to try another scan. Commands that reveal or change the list, unlock, reset or change credentials and preferences require the password. Set `NO_COLOR` for plain output. Results go to stdout, prompts and errors to stderr.

## Matching and presets

Manual names never expand automatically, including `www`. Scheme, port, path, query and fragment are discarded. IDNA, case, a trailing dot and duplicate names are normalized. IP literals, credentials, wildcards, controls and non-HTTP(S) URLs are rejected. `messenger.com` does not match `notmessenger.com`, `messenger.com.evil.test` or `example.test/?next=messenger.com`.

| Set | Included services |
| --- | --- |
| `social` | Facebook, Messenger, Instagram, X, Twitter, TikTok, Reddit |
| `messaging` | Messenger, WhatsApp Web, Discord, Telegram Web |
| `email` | Gmail, Outlook, Proton Mail |
| `ai` | ChatGPT, Claude, Gemini, Grok, Perplexity |
| `work` | GitHub, GitLab, Slack, Notion, Trello |

Run `hidn presets` for every explicit variant. Review the merged list before saving it. The [editable TOML](crates/hidn-core/presets.toml) is embedded at build time. After setup, customize the saved set with `add` and `remove`. Examples include [Gmail's mail.google.com](https://support.google.com/mail/answer/6557), [Slack's app.slack.com](https://slack.com/help/articles/221769328-Locate-your-Slack-URL-or-ID) and [Proton's mail.proton.me](https://proton.me/support/set-default-email-handler). The email preset leaves `google.com` alone. Presets are starting points. Redirects, mobile sites and organization-specific domains can change.

## Browser support and results

Both adapters are **experimental**. The [test record](docs/uia.md) covers Chrome for Testing 159 and Microsoft Edge 159 with English and Polish requested on Windows 11. In each controlled four-tab run, the selected protected tab closed first. The browser then selected the second protected tab, which was verified and closed. Both allowed tabs survived without reloading and a synthetic draft remained intact.

Neither tested browser supplied a reliable background URL on its native tabs. If a safe tab is active, a protected tab in the background may remain open. Hidn does not cycle through tabs. Unsupported layouts, minimized windows, unclear selection, dialogs, missing controls and unverifiable last tabs can produce partial results. A browser can change foreground or reveal another tab after closing one.

Here is an example of a partial result with one browser open.

```text
hidn 0.1.0

HOSTS rules active for 2 hostnames.
Chrome   2 matching tab(s) closed, 1 tab(s) skipped, host unavailable
Edge     no running browser window
Some tabs may still show private content.
Check them before sharing your computer.
```

| Exit | Meaning |
| --- | --- |
| 0 | Requested work succeeded. No browser windows and verified no-match scans also succeed |
| 1 | Invalid arguments, cancellation, authentication, diagnostics, configuration or HOSTS failure |
| 2 | HOSTS confirmed, browser result partial. Unverified tabs or actions may remain |

## Diagnostics, recovery and uninstall

Run `hidn doctor` first. A successful COM check alone cannot establish browser compatibility. If UAC was denied, retry as the original user. If a write was interrupted, the next modifying command compares the managed block with both journal states. Stop on conflicts. The [recovery guide](docs/security.md#recovery) covers damaged markers, lost passwords, private ACLs and backup review.

To uninstall, run `hidn reset`, verify the managed block is gone, then remove the executable or run `npm uninstall --global hidnrun`. Removing the package alone leaves HOSTS rules and saved settings in place. The owner can remove the remaining `%LOCALAPPDATA%\Hidn` directory and reviewed `hosts.hidn-*.bak` files after checking ownership and recovery needs. Never restore an old HOSTS file wholesale.

[Architecture](docs/architecture.md) · [Security](docs/security.md) · [Testing](docs/testing.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md)
