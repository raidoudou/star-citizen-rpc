//! System tray app (Tauri 2) on top of `sc-rpc-core`.

mod app_state;
mod commands;
mod game_paths;
mod tray;
mod updater;

use sc_rpc_core::engine::AppDirs;
use sc_rpc_core::settings::Settings;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use app_state::AppState;

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let hidden = args.iter().any(|a| a == "--hidden");

    let app = tauri::Builder::default()
        // Must be the first plugin: a second instance only shows the window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_status,
            commands::platform_info,
            commands::sample_presence,
            commands::telemetry_overview,
            commands::enable_telemetry,
            commands::disable_telemetry,
            commands::remember_game_root,
            commands::pick_game_dir,
            updater::check_update,
            updater::pending_update,
            updater::install_update,
        ])
        .setup(move |app| {
            let path = app.path();
            let dirs = AppDirs {
                config: path.app_config_dir()?,
                cache: path.app_cache_dir()?,
                data: path.app_data_dir()?,
            };
            let settings = Settings::load(&dirs.config.join("settings.json"));
            let lang = settings.lang;
            // Until the player answers, the card goes without telemetry: ask in plain sight.
            let ask = settings.telemetry_consent.is_none();
            commands::apply_theme(app.handle(), settings.theme);
            // The startup entry is matched by name, not path: one a dev build
            // (or an older install) wrote still points there. A release build
            // rewrites it to its own path at each launch.
            if settings.autostart && !cfg!(debug_assertions) {
                use tauri_plugin_autostart::ManagerExt;
                let _ = app.autolaunch().enable();
            }
            let handle = app.handle().clone();
            let sink: app_state::Sink = std::sync::Arc::new(move |status| {
                let _ = handle.emit("status-changed", status.clone());
            });
            app.manage(AppState::new(
                dirs,
                settings,
                demo,
                app_state::real_launch(),
                sink,
            ));

            tray::setup(app.handle(), lang)?;

            if let Some(window) = app.get_webview_window("main") {
                let w = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = w.hide();
                    }
                });
                if !hidden || ask {
                    tray::show_main_window(app.handle());
                }
            }

            app.state::<AppState>().start();

            app.manage(updater::PendingUpdate::default());
            if !demo {
                tauri::async_runtime::spawn(updater::check_periodically(app.handle().clone()));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the application");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Safety net: `stop` is idempotent (briefly blocks the exit).
            if let Some(state) = app.try_state::<AppState>() {
                state.stop();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use sc_rpc_core::engine::HEALTH_KEYS;

    /// `app/src/lib/healthKeys.ts` must list exactly the engine's `HEALTH_KEYS`.
    #[test]
    fn health_keys_ts_matches_engine() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/healthKeys.ts");
        let src = std::fs::read_to_string(&path).expect("read healthKeys.ts");
        let mut listed: Vec<&str> = src
            .lines()
            .filter_map(|l| {
                let l = l.trim().trim_end_matches(',');
                l.strip_prefix('"')?.strip_suffix('"')
            })
            .collect();
        let mut expected: Vec<&str> = HEALTH_KEYS.to_vec();
        listed.sort_unstable();
        expected.sort_unstable();
        assert_eq!(listed, expected);
    }
}
