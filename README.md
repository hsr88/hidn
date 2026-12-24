<p align="center">
  <img src="docs/assets/hidn-cat.svg" width="300" alt="The black Hidn cat peeking over a terminal" />
</p>

<h1 align="center">Hidn Desktop</h1>

<p align="center">
  A free website blocker for Windows 10 and 11 (x64)<br /><br />
  <strong><a href="https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn-setup.exe">Download Hidn Desktop v0.3.1</a></strong><br />
  <a href="https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn-desktop.exe">Portable EXE</a> · <a href="https://github.com/hsr88/hidn/releases/download/v0.3.1/SHA256SUMS.txt">Checksums</a> · <a href="https://hidn.run/blog">Step-by-step guides</a> · <a href="#roadmap">Roadmap</a> · <a href="#command-line-version">Command line</a> · <a href="LICENSE">MIT license</a>
</p>

A friend needs your laptop to print a ticket. You close WhatsApp Web, but a click on your bookmark could bring the whole conversation back. With [Hidn](https://hidn.run/) you can block new visits to the sites you choose while staying signed in.

<p align="center">
  <img src="docs/assets/desktop-open.png" width="31%" alt="Hidn is ready to lock three sites" />
  <img src="docs/assets/desktop-manage.png" width="31%" alt="Manage websites lets you edit individual addresses" />
  <img src="docs/assets/desktop-locked.png" width="31%" alt="A sleeping cat shows that the three sites are locked" />
</p>

## Get started

Run [hidn-setup.exe](https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn-setup.exe) to install Hidn for your Windows account. If you prefer a single file, keep [hidn-desktop.exe](https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn-desktop.exe) in a folder you control and open it directly. Both editions use Microsoft Edge WebView2 Runtime.

1. Choose a Hidn password. **Minimum length** starts at 10 characters. You can set it as low as 6. A longer, unique passphrase is safer. Keep it somewhere safe. You'll need it to unlock sites or edit your settings.
2. On **Choose websites**, type an address such as `web.whatsapp.com` and click **+**. You can also pick a group like Messaging and remove the sites you don't need. Check the list before you continue.
3. Choose whether to **Start with Windows**, then click **Finish setup**. If you already use the CLI on this Windows account, Hidn opens your existing setup.

## Updates and passwords

<img align="right" src="docs/assets/desktop-settings.png" width="230" alt="Settings with automatic checks enabled and Check now" />

**Installed Desktop** checks GitHub Releases at most once a day while running. Click **Update now** to download, verify and install a newer version, or **Later** to keep working. Hidn restarts after installation. To turn checks off, open **Settings**, switch off **Check for updates automatically** and save. Use **Check now** whenever you like.

**Portable** never checks in the background. Open **Settings → Latest release**, download the portable file, exit Hidn and replace your old copy. The CLI and npm package update separately.

**Moved Hidn or switched from portable to the installer?** Right-click the cat by the clock and choose **Exit Hidn**. Open the copy you want to keep. If Hidn reports an old startup path, open **Settings**, choose **Use this copy** or **Turn off**, then click **Save settings**. Keep the portable EXE somewhere it won't get moved automatically.

**To use a shorter password**, open **Settings → Change password**, select a minimum, enter your new password twice and save. Changing just the minimum leaves your password alone.

<br clear="right" />

## Before you share your PC

Save your work and close private tabs. Click **Lock websites** and approve the Windows prompt with the same account. When the cat falls asleep, the rules are in place. Try your usual bookmark in a new tab and check every open window before handing over the computer.

When you get it back, click **Unlock websites**, enter your Hidn password and approve the change. Your list stays saved. You can open the sites again whenever you want.

### What happens if I close Hidn?

The **X** hides the window. Click the cat near the clock to bring it back, or right-click for shortcuts. If you enable startup, Hidn waits there quietly when you sign in.

The block survives **Exit Hidn**, a restart and a full shutdown. Windows keeps the rules in its HOSTS file even when Hidn isn't running. Keep the app so you can unlock later. Turn off startup in Settings before moving it.

### How do I change the list?

Click **Manage websites**, enter your password and edit the addresses. Click **Save websites**. If the block is on, approve the Windows prompt to update the rules. To clear the list, remove the last address and save. Hidn lifts the block and keeps your password and settings. The back arrow discards unsaved edits.

Enter `facebook.com` and `www.facebook.com` separately. Blocking a page like `www.facebook.com/messages/` affects all of `www.facebook.com`, including the feed. See the [Facebook guide](https://hidn.run/guides/block-facebook-on-windows) for an example.

### Can Hidn close tabs for me?

**Close matching tabs** is optional and experimental. Each time you lock, Hidn checks Chrome and Edge once. It can only close a tab if it can verify the address. Background tabs often stay open. Save drafts before turning this on. Unlocking won't reopen anything.

### Why can I still open a blocked site in Chrome?

Chrome can reuse a connection it opened before you locked the site. Save your work, choose **⋮ → Exit** in Chrome, then reopen it and try the address in a new tab. If the site still loads, check the exact address in **Manage websites**, including `www` if you use it.

### What can someone still see?

A tab that has already loaded, a notification or a restored session can still show messages. Hidn leaves your history, cookies and passwords alone. A cached page or an existing connection may still work. Some browsers, apps and proxies use their own address lookup.

The rules affect everyone on this PC. Other users can see blocked addresses in HOSTS. Your password protects actions in Hidn. Anyone with access to your files or administrator rights may be able to change the rules. If the person borrowing your PC needs more than a quick turn, [switch Windows accounts](https://hidn.run/guides/lending-your-laptop).

## Run the Windows download

The Windows files lack Authenticode signatures. The in-app updater separately checks the Tauri signature and version. Windows may show an unknown publisher. Only approve a change you started. To check a download, get [SHA256SUMS.txt](https://github.com/hsr88/hidn/releases/download/v0.3.1/SHA256SUMS.txt) and compare the line for your file with its SHA-256 hash. You can do that in PowerShell in your download folder.

```powershell
Get-FileHash .\hidn-setup.exe -Algorithm SHA256
```

If the values differ, don't run the file.

## Roadmap

We plan to improve blocking when a browser is already open.

- [ ] Refresh the Windows DNS cache automatically after locking websites.
- [ ] Check whether Windows still returns a usable address for each blocked site after saving the rules. Show which sites need attention.
- [ ] Improve how Hidn closes matching tabs in Chrome and Edge. Leave a tab open if Hidn can't verify its address.
- [ ] Investigate whether Hidn can immediately disconnect a blocked site without interrupting other sites that share the connection.

### Ideas for future releases

- [ ] **Smart Domains** — When you add `facebook.com`, choose whether to include `www.facebook.com` and `m.facebook.com` too.
- [ ] **Quick Lock** — Lock your sites with a keyboard shortcut such as `Ctrl + Alt + L`.
- [ ] **Temporary Unlock** — Enter your password to unlock sites for 5, 15 or 30 minutes. Hidn locks them again when time runs out.
- [ ] **Auto Lock** — Automatically block your sites when you lock Windows or put your PC to sleep.
- [ ] **Privacy Check** — Click once to check the block and see whether any browser tabs still need a manual check.
- [ ] **Profiles** — Save separate lists for Privacy, Work or Social and choose which one to block.

See the [full roadmap](docs/roadmap.md) for details and release plans.

## Command line version

The [CLI download](https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn.exe) and [CLI ZIP](https://github.com/hsr88/hidn/releases/download/v0.3.1/hidn-v0.3.1-windows-x86_64.zip) are optional. If you use the ZIP, extract it first. Open PowerShell in the folder with `hidn.exe` and run `.\hidn.exe --help`.

Desktop and the CLI share the same password, list, tab preference and rules on your Windows account. You can lock with one and unlock with the other. If you've already set up Desktop, skip `hidn init`.

### Run with npm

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

### Set up the CLI on a new account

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

<details>
<summary>Show the full CLI reference</summary>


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
hidn 0.3.1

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

</details>

## Diagnostics, recovery and uninstall

If you use Desktop, click **Unlock websites** before removing the app. In Settings, turn off **Start with Windows**, save, then right-click the cat by the clock and choose **Exit Hidn**. Uninstall Hidn Desktop in Windows Settings or delete the portable file. Removing the app leaves your list and settings on this computer.

For a read-only check, run `hidn doctor` with the CLI. A successful COM check alone cannot establish browser compatibility. If UAC was denied, retry as the original user. If a write was interrupted, the next modifying command compares the managed block with both journal states. Stop on conflicts. The [recovery guide](docs/security.md#recovery) covers damaged markers, lost passwords, private ACLs and backup review.

To erase the saved configuration, run `hidn reset`, verify the managed block is gone, then remove the executable or run `npm uninstall --global hidnrun`. Removing the package alone leaves HOSTS rules and saved settings in place. The owner can remove the remaining `%LOCALAPPDATA%\Hidn` directory and reviewed `hosts.hidn-*.bak` files after checking ownership and recovery needs. Never restore an old HOSTS file wholesale.

## Build from source

Use a native x86-64 Windows 10 or 11 machine with stable Rust MSVC (1.90 or later), Visual Studio C++ Build Tools and a Windows SDK. Building Desktop also requires Node.js 24 and npm. From the workspace root run the following commands.

```powershell
npm --prefix crates/hidn-desktop/ui ci
npm --prefix crates/hidn-desktop/ui run build
cargo build --locked --release
.\target\release\hidn.exe --version
.\target\release\hidn.exe --help
```

The outputs are `target\release\hidn-desktop.exe` and `target\release\hidn.exe`. The React app and fonts are embedded in Desktop. For a CLI-only build without Node.js, run `cargo build -p hidn-cli --locked --release`. See [testing](docs/testing.md) for all checks, including [offline npm packaging](docs/testing.md#offline-npm-packaging).

[Windows packaging](docs/distribution.md) · [Architecture](docs/architecture.md) · [Security](docs/security.md) · [Testing](docs/testing.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md)
