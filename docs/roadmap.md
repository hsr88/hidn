# Roadmap

## v0.3.1 · Browser blocking

These are the plans for the next update. Whether Hidn can safely interrupt an existing connection is still an open question.

- **Refresh DNS.** Refresh the Windows DNS cache automatically after a successful lock, including when a user adds sites to an active block.
- **Check the result.** Test each saved hostname with the Windows resolver. Report any usable IPv4 or IPv6 addresses and flag inconclusive results. A successful check can't tell us whether an open browser session still works.
- **Close matching tabs.** Improve Chrome and Edge coverage across windows. Keep the exact address check and explain when a tab needs to be closed by hand.
- **Investigate open connections.** Test whether an existing connection can be closed immediately for one site without interrupting other sites. Include shared connections and an unrelated tab with an unsaved draft. Avoid closing the whole browser or blocking a shared IP address.

Test a fresh browser session alongside one that already has the site open. Check both locking and unlocking in Desktop and the CLI.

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
