use crate::engine::{Action, Engine, Startup, StartupState, View};
use anyhow::Result;
use hidn_core::{Host, Presets};
use tauri::{
    AppHandle, Emitter, Manager, WindowEvent,
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;

// auto-launch considers any Run value with the same product name enabled.
// Both editions use that name. Compare the entire command it would write.
fn startup_target(command: &str, exe: &std::path::Path) -> StartupState {
    let expected = format!("\"{}\" --startup", exe.display());
    if command.eq_ignore_ascii_case(&expected) && command.ends_with(" --startup") && exe.is_file() {
        StartupState::Current
    } else {
        StartupState::Other
    }
}

impl Startup for AppHandle {
    fn startup_state(&self) -> Result<StartupState> {
        if !self.autolaunch().is_enabled()? {
            return Ok(StartupState::Off);
        }
        let command = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Run")?
            .get_string(&self.package_info().name)?;
        Ok(startup_target(&command, &std::env::current_exe()?))
    }
    fn set(&self, value: bool) -> Result<()> {
        if value {
            anyhow::ensure!(std::env::current_exe()?.is_file(), "Hidn has moved.");
            self.autolaunch().enable()?;
        } else {
            self.autolaunch().disable()?;
        }
        Ok(())
    }
}

#[test]
fn startup_requires_the_current_file_and_the_exact_silent_flag() -> Result<()> {
    let file = std::env::current_exe()?;
    let command = format!("\"{}\" --startup", file.display());
    assert_eq!(startup_target(&command, &file), StartupState::Current);
    for wrong in [
        r#""C:\Downloads\hidn-desktop (1).exe" --startup"#.to_owned(),
        format!("\"{}\"", file.display()),
        format!("{command} extra"),
        command.replace("--startup", "--STARTUP"),
    ] {
        assert_eq!(startup_target(&wrong, &file), StartupState::Other);
    }
    let missing = file.join("moved.exe");
    let stale = format!("\"{}\" --startup", missing.display());
    assert_eq!(startup_target(&stale, &missing), StartupState::Other);
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Destination {
    Website,
    Support,
    Releases,
}

#[tauri::command]
fn visit(destination: Destination) -> Result<(), &'static str> {
    let url = match destination {
        Destination::Website => "https://hidn.run/",
        Destination::Support => "https://ko-fi.com/hsr",
        Destination::Releases => "https://github.com/hsr88/hidn/releases/latest",
    };
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|_| "Couldn’t open your browser.")
}

#[tauri::command]
fn presets() -> Result<Presets, &'static str> {
    hidn_core::presets().map_err(|_| "Couldn’t load website groups.")
}

#[tauri::command]
fn normalize(value: String) -> Result<Host, &'static str> {
    value
        .trim()
        .parse()
        .map_err(|_| "Enter a website like example.com, without wildcards or login details.")
}

#[tauri::command]
fn forget(engine: tauri::State<'_, Engine>) {
    engine.forget();
}

#[tauri::command]
async fn perform(app: AppHandle, action: Action) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Engine>()
            .dispatch(action, &app)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "The operation stopped. Check your block before sharing.".to_string())?
}

fn show(app: &AppHandle, target: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("navigate", target);
    }
}

fn menu_action(app: &AppHandle, target: &str) {
    if app.state::<Engine>().busy() {
        show(app, "busy");
        return;
    }
    app.state::<Engine>().forget();
    match target {
        "exit" => app.exit(0),
        "lock" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = app.emit("navigate", "locking");
                match perform(app.clone(), Action::Lock).await {
                    Ok(view) => {
                        if view.partial {
                            show(&app, "home");
                        }
                        let _ = app.emit("locked", view);
                    }
                    Err(message) => {
                        show(&app, "home");
                        let _ = app.emit("lock-error", message);
                    }
                }
            });
        }
        "unlock" | "websites" | "settings" => show(app, target),
        _ => {}
    }
}

pub fn start() {
    // The elevated helper must run before instance detection and WebView2.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| s == "__apply-hosts") {
        let ok = args.len() == 2
            && args[1]
                .to_str()
                .is_some_and(|nonce| hidn_windows::apply_pending(nonce).is_ok());
        std::process::exit(if ok { 0 } else { 1 });
    }
    let silent = args.len() == 1 && args[0] == "--startup";
    if !silent && !args.is_empty() {
        std::process::exit(1);
    }
    if hidn_windows::elevated().unwrap_or(true) {
        if !silent {
            hidn_windows::desktop_notice(
                "Open Hidn normally, without Run as administrator. Windows will ask for approval when you change the block.",
            );
        }
        std::process::exit(1);
    }

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if !argv.iter().any(|a| a == "--startup") {
                show(app, "home");
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--startup")
                .build(),
        )
        .manage(Engine::default());
    #[cfg(feature = "installed")]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(crate::updates::Updates::default())
        .invoke_handler(tauri::generate_handler![
            perform,
            presets,
            normalize,
            forget,
            visit,
            crate::updates::check_updates,
            crate::updates::install_update
        ]);
    #[cfg(not(feature = "installed"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        perform, presets, normalize, forget, visit
    ]);
    let result = builder
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window.state::<Engine>().forget();
                let _ = window.hide();
                // Discard the webview's form fields and any authorized list.
                if let Some(webview) = window.get_webview_window("main") {
                    let _ = webview.reload();
                }
            }
        })
        .setup(move |app| {
            let menu = MenuBuilder::new(app)
                .text("lock", "Lock websites")
                .text("unlock", "Unlock websites")
                .separator()
                .text("websites", "Manage websites")
                .text("settings", "Settings")
                .separator()
                .text("exit", "Exit Hidn")
                .build()?;
            TrayIconBuilder::new()
                .icon(tauri::include_image!("icons/icon.png"))
                .tooltip("Hidn Desktop")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| menu_action(app, event.id.as_ref()))
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show(tray.app_handle(), "home");
                    }
                })
                .build(app)?;
            if !silent {
                show(app.handle(), "home");
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if result.is_err() && !silent {
        hidn_windows::desktop_notice(
            "Couldn’t open Hidn. Check that Microsoft Edge WebView2 Runtime is installed and try again.",
        );
        std::process::exit(1);
    }
}
