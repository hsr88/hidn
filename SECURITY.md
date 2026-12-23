# Security policy

Hidn 0.1.0 is the first Windows x64 release. The executable is unsigned and tab closing is experimental. Review the [security model and recovery steps](docs/security.md) before use.

Report suspected vulnerabilities privately to Krystian Welcel (hsr88). Use the repository’s Security tab and choose **Report a vulnerability** if the option is available. Otherwise, request a private channel from the maintainer without disclosing details publicly.

Include the version, Windows build, expected behavior, observed impact and a minimal reproduction with synthetic names. Exclude real passwords, PHC strings, configuration files, HOSTS, browser history, screenshots, dumps and personal URLs.

Treat unintended tab closure, cross-session access, uncontrolled elevation, destructive file writes, leaking private data and unauthorized configuration changes as security issues. Stop reproducing against real data. There is no automatic updater or release guarantee.
