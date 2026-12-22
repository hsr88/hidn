# Roadmap

Only 0.1.0 is in this workspace. Later versions describe possible work.

| Version | Scope |
| --- | --- |
| 0.1.0 | CLI, password, exact HOSTS rules, presets, diagnostics and selective UI Automation |
| 0.2.0 | Temporary unlock, schedules, shortcuts and an optional service |
| 0.3.0 | Additional blocking mechanisms, profiles and broader browser support |
| 0.4.0 | Optional Tauri 2 GUI, React, TypeScript, Tailwind and tray |
| 0.5.0 | Installer with a CLI, GUI or combined choice, Winget and Scoop |
| 1.0.0 | Security review, stabilization and production release |

Before 0.2.0, reproduce the browser matrix on more Windows builds and review how an authenticated temporary unlock expires across sleep, clock changes, reboots and file conflicts. Keep privileged writes narrowly scoped and leave user-interface automation in the interactive user's session.
