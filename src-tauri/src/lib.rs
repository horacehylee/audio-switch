mod audio;
mod commands;
mod config;
mod hotkey;
mod panel;
mod tray;
mod webview_memory;

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri::Manager;

use crate::audio::Endpoint;
use crate::config::Config;

pub struct AppState {
    pub config: Mutex<Config>,
    pub audio: AudioGuard,
}

/// Ownership wrapper; commands reach the audio objects through Deref.
pub struct AudioGuard(audio::Audio);

impl std::ops::Deref for AudioGuard {
    type Target = audio::Audio;
    fn deref(&self) -> &audio::Audio {
        &self.0
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub devices: Vec<Endpoint>,
    pub settings: Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub hotkey: String,
    pub devices: [String; 2],
    pub autostart: bool,
}

impl From<Settings> for Config {
    fn from(s: Settings) -> Self {
        Self { hotkey: s.hotkey, devices: s.devices.to_vec(), autostart: s.autostart }
    }
}

pub fn run() {
    audio::init_com();
    let config = match config::load_or_create() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config load failed: {e}");
            Config::default()
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Second launch: focus the existing popup instead of a second hook.
            panel::show_panel(app);
        }))
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        // Tao's default raw-input filtering swallows WH_KEYBOARD_LL events
        // while a WebView2 exists (wry issue #1761); always pass them through.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::list_endpoints,
            commands::toggle_default,
            commands::set_default,
            commands::set_settings,
            commands::set_panel_screen,
        ])
        .setup(move |app| {
            app.manage(panel::DismissGuard::default());
            let audio = audio::Audio::new().expect("COM audio init");
            app.manage(AppState { config: Mutex::new(config), audio: AudioGuard(audio) });
            // Sync the OS autostart entry with the saved preference; the
            // config defaults it on, so first runs register themselves.
            let launcher = app.autolaunch();
            let enabled = launcher.is_enabled().unwrap_or(false);
            let wanted = app.state::<AppState>().config.lock().expect("config lock").autostart;
            match (wanted, enabled) {
                (true, false) => launcher.enable()?,
                (false, true) => launcher.disable()?,
                _ => {}
            }
            tray::install(app.handle())?;
            tray::update_tray(app.handle(), &app.state::<AppState>());
            audio::start_watcher(app.handle().clone()).expect("notification watcher");
            hotkey::start(app.handle().clone());
            if std::env::var_os("AUDIO_SWITCH_AUTOSHOW").is_some() {
                panel::show_panel(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| panel::handle_window_event(window, event))
        .run(tauri::generate_context!())
        .expect("error while running audio-switch");
}

/// Headless `--toggle`: same swap the hotkey performs, for scripting/tests.
pub fn run_cli_toggle() {
    audio::init_com();
    let config = match config::load_or_create() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config load failed: {e}");
            std::process::exit(1);
        }
    };
    let audio = match audio::Audio::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("COM audio init: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("audio ready");
    let endpoints = match audio.list() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("list failed: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("list ok: {} devices", endpoints.len());
    let Some(current) = endpoints.iter().find(|e| e.is_default) else {
        eprintln!("no default output device");
        std::process::exit(1);
    };
    let target =
        if current.id == config.devices[0] { &config.devices[1] } else { &config.devices[0] };
    if let Err(e) = audio.set_default(target) {
        eprintln!("set_default failed: {e}");
        std::process::exit(1);
    }
    eprintln!("set_default ok");
    let after = audio.list().unwrap();
    let now_default = after.iter().find(|e| e.is_default).map(|e| e.name.clone()).unwrap_or_default();
    println!("toggled to: {now_default}");
}

