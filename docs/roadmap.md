# Roadmap

## v0.3.1 · Browser blocking

These are the plans for the next update. Whether Hidn can safely interrupt an existing connection is still an open question.

- **Refresh DNS.** Refresh the Windows DNS cache automatically after a successful lock, including when a user adds sites to an active block.
- **Check the result.** Test each saved hostname with the Windows resolver. Report any usable IPv4 or IPv6 addresses and flag inconclusive results. A successful check can't tell us whether an open browser session still works.
- **Close matching tabs.** Improve Chrome and Edge coverage across windows. Keep the exact address check and explain when a tab needs to be closed by hand.
- **Investigate open connections.** Test whether an existing connection can be closed immediately for one site without interrupting other sites. Include shared connections and an unrelated tab with an unsaved draft. Avoid closing the whole browser or blocking a shared IP address.

Test a fresh browser session alongside one that already has the site open. Check both locking and unlocking in Desktop and the CLI.

## Ideas for future releases

These features are under consideration. Release dates are open.

- **Smart Domains** — Suggest related addresses when someone adds a site. For example, offer `www.facebook.com` and `m.facebook.com` alongside `facebook.com`. Add only the exact addresses the user selects.
- **Quick Lock** — Let users choose a system-wide shortcut such as `Ctrl + Alt + L` to lock their sites while Hidn is in the tray. Check for shortcut conflicts and keep the Windows approval prompt.
- **Temporary Unlock** — Require the Hidn password to unlock sites for 5, 15 or 30 minutes. Before shipping, test what happens if the timer expires while the PC is asleep, Hidn is closed or Windows is restarting.
- **Auto Lock** — Offer separate triggers for locking Windows and putting the PC to sleep. Test whether Windows can apply the rules before the next session starts, including when administrator approval is required.
- **Privacy Check** — Add a button that checks the saved rules and Windows address lookups, then reports any Chrome or Edge tabs Hidn couldn't verify. Run the check without closing tabs or changing the block.
- **Profiles** — Let users create named lists such as Privacy, Work and Social. Show which list is active and require the password before editing lists or switching profiles.

## Release history and longer-term ideas

| Version | Scope |
| --- | --- |
| 0.1.0 | CLI, password, exact HOSTS rules, presets, diagnostics and selective UI Automation |
| 0.2.0 | Tauri 2 Desktop, React, TypeScript, shared CLI settings and a Windows tray icon |
| 0.3.0 | Signed Desktop updates, portable download, configurable password minimum and footer links |
| 0.3.1 (planned) | DNS refresh, block checks, tab handling and research into existing connections |
| 0.4.0 | Evaluate temporary unlock, schedules and shortcuts |
| 0.5.0 | Evaluate Winget and Scoop |
| 1.0.0 | Security review, stabilization and production release |

For Desktop releases, verify the Desktop and CLI handoff, startup, tray behavior and UAC in a disposable Windows VM. Keep privileged writes narrowly scoped and leave user-interface automation in the interactive user's session.
