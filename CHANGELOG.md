# Changelog

## [0.3.1](https://github.com/hsr88/hidn/releases/tag/v0.3.1) (2026-12-24)

- Desktop checks which copy Windows is set to launch at sign-in. If the startup path is out of date, open Settings and choose **Use this copy** or **Turn off**, then save.
- Saving unrelated preferences leaves the Windows startup entry alone.
- Desktop keeps the specific error visible when it checks the block again. The error clears when Hidn can read the current state.
- The CLI and npm package use the same release number. Commands, saved passwords and blocking rules are unchanged.

## [0.3.0](https://github.com/hsr88/hidn/releases/tag/v0.3.0) (2026-12-23)

- Choose a per-user Windows installer with daily update checks or keep the portable EXE. Updates require a click and a valid signature for the advertised version.
- Turn automatic checks off in Settings or check GitHub on demand.
- Set a minimum of 6–32 characters at setup or in Change password. The default is 10. Changing the minimum alone keeps the existing password valid.
- Open hidn.run and Ko-fi from the home screen.
- Upgrade the CLI before saving non-default settings. Version 0.3.0 reads earlier configurations and preserves active rules.

## [0.2.0](https://github.com/hsr88/hidn/releases/tag/v0.2.0) (2026-12-23)

- Added a portable Windows Desktop app built with Tauri 2, React and TypeScript. It uses the same Rust engine, version 1 configuration, password and rules as the CLI.
- Added three-step setup, a cat tray menu, optional quiet startup, password-protected editing and a single verified update for whole-list changes.
- Added Desktop tests and a separate Windows executable to the packaging workflow. The npm package continues to contain only the CLI.
- Fixed CLI startup on Windows installations without the Visual C++ Redistributable by linking the VC runtime into the executable.

## [0.1.0](https://github.com/hsr88/hidn/releases/tag/v0.1.0) (2026-12-23)

### Added

- Windows CLI with password setup, authenticated list management, five hostname presets and explicit tab-closing preferences.
- Exact IDNA-normalized host rules, paired IPv4/IPv6 entries, scoped UAC, recovery journal, backup, read-only plans and diagnostics.
- Experimental Chrome and Edge UIA adapters with per-window revalidation and partial exit status when any tab cannot be verified.
- Temporary-file and simulated browser tests, opt-in Windows browser fixtures and Windows build workflows.
- Windows x64 npm package [`hidnrun`](https://www.npmjs.com/package/hidnrun) with a bundled CLI, npx support and offline installation checks.

### Known limitations

Some browsers expose only the selected tab’s hostname. Review all windows after locking, especially when the command returns exit code 2. See [the test record](docs/uia.md) for limitations.
