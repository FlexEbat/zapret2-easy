//! Настройки приложения, сохраняются в JSON рядом с профилем пользователя.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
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

    pub fn scan_key(&self) -> &'static str {
        SCAN_LEVELS[self.scan_level.min(SCAN_LEVELS.len() - 1)].0
    }
}
