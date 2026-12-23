# Roadmap

The 0.3 series adds a Windows installer. Later versions describe possible work.

| Version | Scope |
| --- | --- |
| 0.1.0 | CLI, password, exact HOSTS rules, presets, diagnostics and selective UI Automation |
| 0.2.0 | Tauri 2 Desktop, React, TypeScript, shared CLI settings and a Windows tray icon |
| 0.2.1 | Save an empty website list even while the block is active |
| 0.3.0 | Signed Desktop updates, portable download, configurable password minimum and footer links |
| 0.4.0 | Evaluate temporary unlock, schedules and shortcuts |
| 0.5.0 | Evaluate Winget and Scoop |
| 1.0.0 | Security review, stabilization and production release |

For Desktop releases, verify the Desktop and CLI handoff, startup, tray behavior and UAC in a disposable Windows VM. Keep privileged writes narrowly scoped and leave user-interface automation in the interactive user's session.
