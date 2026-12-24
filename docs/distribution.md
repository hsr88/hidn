# Windows distribution

Use the repository root, stable Windows Rust and PowerShell 7. Build the webview first as described in the README. A regular Cargo build produces the portable EXE and CLI. Copy the portable EXE before building the installed edition. The binaries share an output path.

```powershell
cargo build --locked --release --workspace
Copy-Item target/release/hidn-desktop.exe target/hidn-portable.exe
cargo build --locked --release -p hidn-desktop --features installed
Push-Location crates/hidn-desktop
./ui/node_modules/.bin/tauri.cmd bundle --ci --bundles nsis --features installed
Pop-Location
```

The installer targets the current Windows user. It installs outside the private Hidn configuration. The portable and installed versions use the same credentials and rules. Exit one before opening the other. When switching paths, turn startup off in the old copy before exiting, then enable it from the new copy. If startup still points to a different file, open the copy you want to keep, choose **Settings → Use this copy** and save. No update writes HOSTS.

## Check, build, sign, publish

1. Run the [test suite](testing.md) and review the exact commit and release notes. The tag workflow packages the Windows files and a provisional checksum list, without access to the release key. Verify the workflow SHA, the expected files and all five SHA-256 values before signing.
2. Keep the release key outside Git and build jobs. Back it up securely off the release machine. Losing this key prevents updates to existing installations. A fork needs its own key, identifier, feed and allowed download URL. See [Tauri updater signing](https://v2.tauri.app/plugin/updater/).
3. From an isolated release directory, sign only the verified installer using the project CLI. Supply a protected temporary key file via the file option, never paste key material into a command or log. Remove the temporary copy immediately after signing. The signed version must match the tag. Run the finalizer against the selected directory. For example, with the directory and key paths held in PowerShell variables:

```powershell
$version = (Get-Content crates/hidn-desktop/tauri.conf.json -Raw | ConvertFrom-Json).version
./crates/hidn-desktop/ui/node_modules/.bin/tauri.cmd signer sign --private-key-path $keyPath --app-version $version "$dir/hidn-setup.exe"
./crates/hidn-desktop/release.ps1 -Directory $dir
```

4. The finalizer generates `latest.json`, runs the Tauri verifier in a mock runtime and rewrites `SHA256SUMS.txt`. A changed byte, unexpected version or mismatched key must fail. Upload only `hidn-setup.exe`, `hidn-setup.exe.sig`, `latest.json`, `hidn-desktop.exe`, `hidn.exe`, the CLI ZIP, npm tarball and final checksums to the draft. Check digests and the tag before making it latest. Never mark a release missing its signed update as latest.
5. Verify the public [feed](https://github.com/hsr88/hidn/releases/latest/download/latest.json) and downloaded bytes before linking the release on the website. Set `HIDN_VERIFY_LIVE=1` and `HIDN_VERIFY_DIR` to the verified folder to run `cargo test --locked -p hidn-desktop --features installed updates::tests::verify_release -- --exact --ignored` against GitHub without installing. Publish the exact checked npm tarball separately. The in-app installer updates Desktop only.

On a disposable Windows VM, install the current version, then test a later release using a separate test key and a test feed. Check startup, both lock states, saved preferences, refusal, offline checks and relaunch. Never sign a fabricated future release with the production key. Public GitHub assets and installer signatures are separate from Windows publisher certificates.
