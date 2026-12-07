#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--toggle") {
        audio_switch_lib::run_cli_toggle();
    } else {
        audio_switch_lib::run()
    }
}
