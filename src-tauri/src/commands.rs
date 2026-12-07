use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;

use crate::audio::{Audio, Endpoint};
use crate::{config, panel, tray, AppSnapshot, AppState, Settings};

#[tauri::command]
pub fn get_state(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    snapshot(&state)
}

#[tauri::command]
pub fn list_endpoints(state: State<'_, AppState>) -> Result<Vec<Endpoint>, String> {
    state.audio.list().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_default(app: AppHandle) -> Result<AppSnapshot, String> {
    let state = app.state::<AppState>();
    crate::hotkey::debug_log("toggle: begin");
    let config = state.config.lock().expect("config lock").clone();
    let current = current_default_id(&state.audio)?;
    let target =
        if current == config.devices[0] { &config.devices[1] } else { &config.devices[0] };
    state.audio.set_default(target).map_err(|e| e.to_string())?;
    crate::hotkey::debug_log("toggle: set_default ok");
    emit_changed(&app);
    crate::hotkey::debug_log("toggle: emitted");
    snapshot(&state)
}

#[tauri::command]
pub fn set_default(app: AppHandle, id: String) -> Result<AppSnapshot, String> {
    let state = app.state::<AppState>();
    state.audio.set_default(&id).map_err(|e| e.to_string())?;
    emit_changed(&app);
    snapshot(&state)
}

#[tauri::command]
pub fn set_settings(app: AppHandle, settings: Settings) -> Result<AppSnapshot, String> {
    let state = app.state::<AppState>();
    let mut config = state.config.lock().expect("config lock");
    *config = settings.clone().into();
    config::save(&config)?;
    let launcher = app.autolaunch();
    if config.autostart {
        launcher.enable().map_err(|e| e.to_string())?;
    } else {
        launcher.disable().map_err(|e| e.to_string())?;
    }
    drop(config);
    emit_changed(&app);
    snapshot(&state)
}

#[tauri::command]
pub fn set_panel_screen(app: AppHandle, screen: &str) -> Result<(), String> {
    panel::set_screen(&app, screen);
    Ok(())
}

/// Pushes a fresh snapshot to the panel and syncs the tray tooltip. Must run
/// on the main thread where the COM audio objects live.
pub fn emit_changed(app: &AppHandle) {
    let state = app.state::<AppState>();
    match snapshot(&state) {
        Ok(snap) => {
            let _ = app.emit("device-changed", snap);
            tray::update_tray(app, &state);
        }
        Err(e) => eprintln!("snapshot failed: {e}"),
    }
}

fn current_default_id(audio: &Audio) -> Result<String, String> {
    Ok(audio
        .list()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.is_default)
        .map(|e| e.id)
        .ok_or("no default output device")?)
}

fn snapshot(state: &State<'_, AppState>) -> Result<AppSnapshot, String> {
    let config = state.config.lock().expect("config lock").clone();
    let devices = state.audio.list().map_err(|e| e.to_string())?;
    let mut pinned = config.devices.iter();
    Ok(AppSnapshot {
        devices,
        settings: Settings {
            hotkey: config.hotkey,
            devices: [
                pinned.next().cloned().unwrap_or_default(),
                pinned.next().cloned().unwrap_or_default(),
            ],
            autostart: config.autostart,
        },
    })
}
