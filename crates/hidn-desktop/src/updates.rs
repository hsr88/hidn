//! Desktop checks only. The portable binary does not link the updater.
use crate::engine::Engine;
use hidn_windows::Store;
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};
use tauri::{AppHandle, Manager, State, async_runtime::Mutex};
use tauri_plugin_updater::{Update, UpdaterExt};

const DAY: Duration = Duration::from_secs(86_400);
const CHECK_FAILED: &str = "Couldn’t check GitHub. Try again when you’re online.";
const BUSY: &str = "An update is already in progress.";
const INSTALL_FAILED: &str =
    "Couldn’t download or verify the update. Check your connection and try again.";

#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

fn due(last: Option<SystemTime>, now: SystemTime) -> bool {
    last.and_then(|t| now.duration_since(t).ok())
        .is_none_or(|age| age >= DAY)
}

// Only the timestamp matters. Never follow an existing file to write the marker.
fn reserve(dir: &Path, manual: bool) -> std::io::Result<bool> {
    let path = dir.join("last-update-check");
    if !manual
        && !due(
            fs::metadata(&path).and_then(|m| m.modified()).ok(),
            SystemTime::now(),
        )
    {
        return Ok(false);
    }
    fs::create_dir_all(dir)?;
    tempfile::NamedTempFile::new_in(dir)?.persist(path)?;
    Ok(true)
}

fn official_release(version: &str, url: &str) -> bool {
    // Tauri has already parsed the manifest as semver and compared it with this app.
    version.split('.').count() == 3
        && version
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        && url
            == format!("https://github.com/hsr88/hidn/releases/download/v{version}/hidn-setup.exe")
}

#[tauri::command]
pub async fn check_updates(
    app: AppHandle,
    state: State<'_, Updates>,
    manual: bool,
) -> Result<Option<String>, &'static str> {
    let mut pending = state.0.try_lock().map_err(|_| BUSY)?;
    let dir = app.path().app_local_data_dir().map_err(|_| CHECK_FAILED)?;
    if !manual {
        let config = Store::local()
            .and_then(|store| store.load())
            .map_err(|_| CHECK_FAILED)?;
        if !config.is_some_and(|cfg| cfg.auto_updates) {
            return Ok(None);
        }
    }
    if !reserve(&dir, manual).unwrap_or(manual) {
        return Ok(pending.as_ref().map(|u| u.version.clone()));
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .restart_after_install(true)
        .build()
        .map_err(|_| CHECK_FAILED)?;
    let mut next = updater.check().await.map_err(|_| CHECK_FAILED)?;
    if let Some(update) = next.as_mut() {
        if !official_release(&update.version, update.download_url.as_str()) {
            return Err("The update doesn’t match an official Hidn release.");
        }
        update.timeout = Some(Duration::from_secs(180));
    }
    *pending = next;
    Ok(pending.as_ref().map(|u| u.version.clone()))
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, Updates>,
    version: String,
) -> Result<(), &'static str> {
    let pending = state.0.try_lock().map_err(|_| BUSY)?;
    let update = pending
        .as_ref()
        .filter(|u| u.version == version)
        .ok_or("Check for updates again before installing.")?;
    // Only the Rust-held candidate can be installed. Tauri checks the signature
    // and signed version on download and again before starting NSIS.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| INSTALL_FAILED)?;
    app.state::<Engine>().when_idle(|| {
        update
            .install(bytes)
            .map_err(|_| "Couldn’t start the installer. Close other copies of Hidn and try again.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn throttle_survives_restarts_and_manual_checks_bypass_it() {
        let d = tempfile::tempdir().unwrap();
        assert!(reserve(d.path(), false).unwrap());
        assert!(!reserve(d.path(), false).unwrap());
        assert!(reserve(d.path(), true).unwrap());
        let t = SystemTime::now();
        assert!(due(None, t));
        assert!(!due(Some(t), t + DAY - Duration::from_secs(1)));
        assert!(due(Some(t), t + DAY));
        assert!(due(Some(t + DAY), t));
    }

    #[test]
    fn accepts_only_the_expected_stable_installer() {
        let url = "https://github.com/hsr88/hidn/releases/download/v1.0.2/hidn-setup.exe";
        assert!(official_release("1.0.2", url));
        for other in [
            "http:",
            "github.com.example.org",
            "hidn-desktop.exe",
            "1.0.2-beta",
            "1.0.3",
        ] {
            let from = if other.starts_with("http") {
                "https:"
            } else if other.starts_with("github") {
                "github.com"
            } else if other.ends_with("exe") {
                "hidn-setup.exe"
            } else {
                "1.0.2"
            };
            assert!(!official_release("1.0.2", &url.replace(from, other)));
        }
        assert!(!official_release(
            "1.0.2-beta",
            &url.replace("1.0.2", "1.0.2-beta")
        ));
    }

    #[test]
    fn production_policy_requires_signed_versions_and_https() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let policy: tauri_plugin_updater::Config =
            serde_json::from_value(config["plugins"]["updater"].clone()).unwrap();
        assert!(policy.require_signed_version && !policy.allow_downgrades);
        assert_eq!(policy.endpoints.len(), 1);
        assert_eq!(
            policy.endpoints[0].as_str(),
            "https://github.com/hsr88/hidn/releases/latest/download/latest.json"
        );
        assert!(!policy.pubkey.is_empty());
    }

    // Run after signing locally, and again against the downloaded public assets.
    // No installation or access to the user's Hidn state.
    #[test]
    #[ignore = "requires a signed release directory"]
    fn verify_release() -> anyhow::Result<()> {
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let root = std::path::PathBuf::from(
            std::env::var_os("HIDN_VERIFY_DIR").expect("set HIDN_VERIFY_DIR"),
        );
        let metadata: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("latest.json"))?)?;
        let mut bytes = fs::read(root.join("hidn-setup.exe"))?;
        let mut context = mock_context(noop_assets());
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json"))?;
        context.config_mut().plugins = serde_json::from_value(config["plugins"].clone())?;
        const TEST_CLIENT: &str = "0.0.2";
        context.package_info_mut().version = TEST_CLIENT.parse()?;
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)?;
        let updater = app.updater_builder().build()?;
        let update = updater
            .restore_update(metadata.clone())?
            .expect("newer version");
        assert_eq!(update.version, env!("CARGO_PKG_VERSION"));
        assert!(official_release(
            &update.version,
            update.download_url.as_str()
        ));
        update.verify(&bytes)?;
        // Explicit post-publication check with the same HTTPS transport as Desktop.
        if std::env::var("HIDN_VERIFY_LIVE").as_deref() == Ok("1") {
            tauri::async_runtime::block_on(async {
                let found = app
                    .updater_builder()
                    .timeout(Duration::from_secs(60))
                    .build()?
                    .check()
                    .await?
                    .expect("published release");
                assert_eq!(found.version, update.version);
                assert_eq!(found.download_url, update.download_url);
                let downloaded = found.download(|_, _| {}, || {}).await?;
                anyhow::ensure!(downloaded == bytes, "Published setup does not match");
                Ok::<_, anyhow::Error>(())
            })?;
        }
        let mut altered = metadata.clone();
        altered["version"] = "1.0.0".into();
        assert!(
            updater
                .restore_update(altered)?
                .unwrap()
                .verify(&bytes)
                .is_err()
        );
        bytes[0] ^= 1;
        assert!(update.verify(&bytes).is_err());
        let mut old = metadata;
        for version in [TEST_CLIENT, "0.0.1"] {
            old["version"] = version.into();
            assert!(updater.restore_update(old.clone())?.is_none());
        }
        Ok(())
    }
}
