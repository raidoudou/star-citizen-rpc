//! Icône de la barre des tâches et son menu.

use sc_rpc_core::settings::Lang;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::app_state::AppState;

const TRAY_ID: &str = "main";
const ID_OPEN: &str = "open";
const ID_PAUSE: &str = "pause";
const ID_QUIT: &str = "quit";

pub struct Labels {
    pub open: &'static str,
    pub pause: &'static str,
    pub quit: &'static str,
}

pub fn labels(lang: Lang, paused: bool) -> Labels {
    match (lang, paused) {
        (Lang::Fr, false) => Labels {
            open: "Ouvrir",
            pause: "Mettre en pause la présence",
            quit: "Quitter",
        },
        (Lang::Fr, true) => Labels {
            open: "Ouvrir",
            pause: "Reprendre la présence",
            quit: "Quitter",
        },
        (Lang::En, false) => Labels {
            open: "Open",
            pause: "Pause presence",
            quit: "Quit",
        },
        (Lang::En, true) => Labels {
            open: "Open",
            pause: "Resume presence",
            quit: "Quit",
        },
    }
}

fn build_menu(app: &AppHandle, lang: Lang, paused: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let l = labels(lang, paused);
    let open = MenuItem::with_id(app, ID_OPEN, l.open, true, None::<&str>)?;
    let pause = MenuItem::with_id(app, ID_PAUSE, l.pause, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, ID_QUIT, l.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &pause, &quit])
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Reconstruit le menu (changement de langue ou d'état de pause).
pub fn refresh(app: &AppHandle, lang: Lang, paused: bool) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app, lang, paused)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn setup(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    let menu = build_menu(app, lang, false)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("SC Rich Presence")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            ID_OPEN => show_main_window(app),
            ID_PAUSE => {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let state = app.state::<AppState>();
                    let paused = !state.paused();
                    state.set_paused(&app, paused);
                    tray_lang_refresh(&app, &state);
                });
            }
            ID_QUIT => {
                let app = app.clone();
                // L'arrêt du moteur bloque : hors du thread principal et du runtime async.
                tauri::async_runtime::spawn_blocking(move || {
                    app.state::<AppState>().stop();
                    app.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn tray_lang_refresh(app: &AppHandle, state: &AppState) {
    refresh(app, state.settings().lang, state.paused());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_language_and_pause_state() {
        assert_eq!(labels(Lang::Fr, false).pause, "Mettre en pause la présence");
        assert_eq!(labels(Lang::Fr, false).quit, "Quitter");
        assert_eq!(labels(Lang::En, false).open, "Open");
        assert_eq!(labels(Lang::En, true).pause, "Resume presence");
    }
}
