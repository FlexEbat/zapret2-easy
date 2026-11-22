//! Настройки приложения, сохраняются в JSON рядом с профилем пользователя.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub tls: String,
    pub quic: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub en: bool,
    pub light: bool,
    pub tray: bool,
    pub profiles: Vec<Profile>,
    pub profile_name: String,
    pub list_src: String,
    pub cfg_path: String,
    pub install_dir: String,
    // blockcheck2
    pub domains: String,
    pub test_tls12: bool,
    pub test_http3: bool,
    pub scan_level: usize,
    // готовые стратегии
    pub tls_strategy: String,
    pub quic_strategy: String,
    pub hosts: String,
    pub use_hostlist: bool,
    // удаление
    pub remove_windivert: bool,
    pub remove_files: bool,
    // OpenWrt
    pub ow_host: String,
    pub ow_port: String,
    pub ow_version: String,
    pub ow_lan: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            en: false,
            light: false,
            tray: false,
            profiles: Vec::new(),
            profile_name: String::new(),
            list_src: String::new(),
            cfg_path: default_cfg_path(),
            install_dir: r"C:\zapret2".into(),
            domains: "youtube.com".into(),
            test_tls12: true,
            test_http3: false,
            scan_level: 1,
            tls_strategy: String::new(),
            quic_strategy: String::new(),
            hosts: "youtube.com\nyoutu.be\nytimg.com\nggpht.com\ngooglevideo.com\nyoutubekids.com\nyoutube-nocookie.com\ndiscord.com\ndiscord.gg\ndiscord.media\ndiscord.gift\ndiscord.new\ndiscord.dev\ndiscord.design\ndiscord.store\ndiscord.tools\ndiscordapp.com\ndiscordapp.net\ndiscordmerch.com\ndiscordpartygames.com\ndiscordsays.com".into(),
            use_hostlist: true,
            remove_windivert: false,
            remove_files: false,
            ow_host: "192.168.1.1".into(),
            ow_port: "22".into(),
            ow_version: "v1.0.7".into(),
            ow_lan: "lan".into(),
        }
    }
}

pub const SCAN_LEVELS: [(&str, &str); 4] = [
    ("veryquick", "Очень быстро"),
    ("quick", "Быстро"),
    ("standard", "Стандартно"),
    ("force", "Полностью"),
];

pub fn default_cfg_path() -> String {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Documents").join("zapret2-easy-config.json").to_string_lossy().into_owned()
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("zapret2-easy").join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn export(&self, path: &str) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn import(path: &str) -> Result<Settings, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    #[cfg(test)]
    pub fn uninstall_all(&mut self) {
        self.remove_windivert = true;
        self.remove_files = true;
    }

    pub fn scan_key(&self) -> &'static str {
        SCAN_LEVELS[self.scan_level.min(SCAN_LEVELS.len() - 1)].0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_import_roundtrip() {
        let mut s = Settings::default();
        s.tls_strategy = "--x".into();
        s.profiles.push(Profile { name: "home".into(), tls: "--a".into(), quic: String::new() });
        let path = std::env::temp_dir().join("z2e-test-config.json");
        let path = path.to_string_lossy().into_owned();
        s.export(&path).unwrap();
        let back = Settings::import(&path).unwrap();
        assert_eq!(back.tls_strategy, "--x");
        assert_eq!(back.profiles.len(), 1);
        assert!(Settings::import("/nonexistent/zzz.json").is_err());
    }
}
