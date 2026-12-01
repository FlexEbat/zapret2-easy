//! Application settings (section 4.3 of tech.md). The file layout and migration live in `model/storage.rs`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// An extra strategy for a part of the domains (a result of the coverage plan).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub args: String,
    pub hosts: String,
}

/// The strategy fields of schema 1, kept unchanged until slice 7 converts them into profiles.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Legacy {
    pub tls_strategy: String,
    pub quic_strategy: String,
    pub tls_extra: Vec<Extra>,
    pub hosts: String,
    pub use_hostlist: bool,
}

/// Screen level of the settings catalog.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScreenLevel {
    #[default]
    Basic,
    Advanced,
    Expert,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub en: bool,
    pub light: bool,
    pub tray: bool,
    pub install_dir: String,
    pub domains: String,
    pub scan_level: usize,
    pub test_http3: bool,
    pub ipv6: bool,
    pub list_src: String,
    pub cfg_path: String,
    pub remove_windivert: bool,
    pub remove_files: bool,
    pub ow_host: String,
    pub ow_port: String,
    pub ow_version: String,
    pub ow_lan: String,
    pub level: ScreenLevel,
    pub show_flags: bool,
    pub legacy: Option<Legacy>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            en: false,
            light: false,
            tray: false,
            install_dir: r"C:\zapret2".into(),
            domains: crate::domains::DEFAULT_SWEEP.into(),
            scan_level: 1,
            test_http3: false,
            ipv6: true,
            list_src: String::new(),
            cfg_path: default_cfg_path(),
            remove_windivert: false,
            remove_files: false,
            ow_host: "192.168.1.1".into(),
            ow_port: "22".into(),
            ow_version: "v1.0.7".into(),
            ow_lan: "lan".into(),
            level: ScreenLevel::Basic,
            show_flags: false,
            legacy: None,
        }
    }
}

/// Sweep depth keys passed to blockcheck2, indexed by `scan_level`.
pub const SCAN_KEYS: [&str; 4] = ["veryquick", "quick", "standard", "force"];

static NO_LEGACY: Legacy = Legacy {
    tls_strategy: String::new(),
    quic_strategy: String::new(),
    tls_extra: Vec::new(),
    hosts: String::new(),
    use_hostlist: false,
};

pub fn default_cfg_path() -> String {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Documents")
        .join("zapret2-easy-config.json")
        .to_string_lossy()
        .into_owned()
}

impl AppSettings {
    /// The schema 1 strategy fields, empty when there are none.
    pub fn legacy(&self) -> &Legacy {
        self.legacy.as_ref().unwrap_or(&NO_LEGACY)
    }

    pub fn legacy_mut(&mut self) -> &mut Legacy {
        self.legacy.get_or_insert_with(Legacy::default)
    }

    pub fn scan_key(&self) -> &'static str {
        SCAN_KEYS[self.scan_level.min(SCAN_KEYS.len() - 1)]
    }

    #[cfg(test)]
    pub fn uninstall_all(&mut self) {
        self.remove_windivert = true;
        self.remove_files = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_key_follows_the_level_and_stays_in_range() {
        let mut s = AppSettings::default();
        for (level, key) in SCAN_KEYS.iter().enumerate() {
            s.scan_level = level;
            assert_eq!(s.scan_key(), *key);
        }
        s.scan_level = 99;
        assert_eq!(s.scan_key(), "force");
    }

    #[test]
    fn legacy_is_empty_until_a_field_is_written() {
        let mut s = AppSettings::default();
        assert_eq!(s.legacy(), &Legacy::default());
        assert!(s.legacy.is_none());
        s.legacy_mut().hosts = "a.example".into();
        assert_eq!(s.legacy().hosts, "a.example");
        assert!(s.legacy.is_some());
    }

    #[test]
    fn the_default_export_path_ends_with_the_config_file_name() {
        assert!(default_cfg_path().ends_with("zapret2-easy-config.json"));
    }

    #[test]
    fn uninstall_all_sets_both_remove_flags() {
        let mut s = AppSettings::default();
        s.uninstall_all();
        assert!(s.remove_windivert && s.remove_files);
    }
}
