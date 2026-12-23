# Hidn architecture

Hidn 0.3.0 ships a Windows CLI, portable Desktop and an installed Desktop. The CLI exits after each command. Desktop can stay in the tray. Neither process needs to keep running to enforce a saved block.

## Dependencies and boundaries

| Package | Responsibility |
| --- | --- |
| `hidn-core` | Validated `Host` and ordered sets, embedded preset data, Argon2id verifier, configuration, transition plans, generic backend and tab outcome model |
| `hidn-windows` | Win32 token and file handling, private configuration, fixed HOSTS path, UAC, COM MTA, UIA and browser layouts |
| `hidn-cli` | clap arguments, hidden input, confirmations, user-facing diagnostics and exit codes |
| `hidn-desktop` | Tauri 2 shell, native tray, Windows startup preference, isolated React frontend and authenticated desktop operations |

The CLI decides which commands require authentication. A new front end must apply the same policy before disclosing the list, editing it, changing settings, resetting or unlocking. The core is free of console prompts, window handles and unsafe code. It can be reused by another interface. Win32 calls stay behind the Windows boundary. Only native 64-bit Windows is supported for the application. Use `cargo test -p hidn-core` for portable policy tests.

The installed build uses [signed updates](distribution.md). Portable omits the updater. The native visit command maps three fixed identifiers to the website, Ko-fi and GitHub Releases. It cannot open caller-supplied URLs.

Desktop opens the same private configuration and takes the same writer lease as the CLI. Its commands call the engine directly. App startup registration is per Windows user and independent of the shared configuration. The WebView uses embedded assets. Its capabilities cover window controls and receiving events. Only the Rust side can request startup changes. The elevated helper handles a pending transaction before Tauri or the single-instance plugin starts.

## State transitions

1. Read the user configuration. A writer takes an exclusive lease on `operation.lock`. Read-only commands use no lease and create no directories. For protected commands authenticate before showing any entries.
2. Parse HOSTS and check the owner ID. A pending journal encodes a random nonce and a constrained transition. Resolve a pending operation against the **observed** managed set. If it equals the previous state, retain the previous list. If it equals the intended state, commit that list. Any third state requires inspection. On read-only paths reconciliation stays in memory.
3. `Plan::new` separates the proposed saved list, actual and desired rules, one-shot browser choice and reset intent. An empty set means no block. Removing the last active hostname also unlocks. A repeat lock still checks the rules and can request another scan.
4. `execute` checks the original file snapshot and conflicts. A dry run ends here. A config-only change never needs UAC. For a HOSTS change, persist an operation journal, request a fixed elevated verb and re-read the result in the parent. Failed writes that leave the original state unwind the journal. Uncertain outcomes keep recovery data.
5. The helper validates the account's stored transaction again and computes the change from structured data. It preserves current outside entries, stages a synced sibling, replaces the file and verifies both the displaced and installed bytes. See [security and recovery](security.md).
6. Commit the configuration or remove it for reset. Run UIA only for a requested lock after verification and a successful commit. A partial result keeps verified HOSTS rules. No process monitors new or restored tabs.

## Browser boundary

`TabCloser` returns independent reports per browser. The core compares typed snapshots and requests a specific button by runtime ID. Each Windows client rebuilds the live tree before acting. A COM worker owns its interfaces and checks the caller's foreground and desktop at each step. Failures are classified, never turned into a successful zero count. See [UIA measurements](uia.md).

## Data lifetime

Configuration version 1 uses TOML, a random owner ID, a PHC verifier, a set of exact hostnames, a boolean and an optional journal. The private file lives under Windows Local AppData. Neither tab state nor UIA data is serialized. HOSTS and its recovery copies have machine scope. Synthetic HTTP and isolated browser launch code are compiled only into explicit tests.
