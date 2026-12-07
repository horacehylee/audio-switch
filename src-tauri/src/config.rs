use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::audio;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub hotkey: String,
    /// Exactly two pinned device ids; toggling swaps between them.
    pub devices: Vec<String>,
    /// Launch at Windows startup; synced with the autostart plugin on boot.
    pub autostart: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "ScrollLock".into(),
            devices: Vec::new(),
            autostart: true,
        }
    }
}

pub fn dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .expect("home directory is not set");
    home.join(".config").join("audio-switch")
}

pub fn config_path() -> PathBuf {
    dir().join("config.json")
}

/// Loads the config, writing defaults (first two render endpoints) on first run.
pub fn load_or_create() -> Result<Config, String> {
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    match fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
        Err(_) => {
            let endpoints = audio::list_free().map_err(|e| e.to_string())?;
            let devices: Vec<String> = endpoints.into_iter().take(2).map(|d| d.id).collect();
            if devices.len() < 2 {
                return Err("need at least two output devices to pin".into());
            }
            let config = Config { devices, ..Default::default() };
            save(&config)?;
            Ok(config)
        }
    }
}

pub fn save(config: &Config) -> Result<(), String> {
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(config_path(), json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let config = Config::default();
        let json = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }
}
