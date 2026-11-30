//! Settings file: directory resolution, atomic save with a backup, schema migration (section 4.3).

use super::Config;
use crate::settings::{AppSettings, Extra, Legacy};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 2;
pub const FILE: &str = "settings.json";
const BACKUP: &str = "settings.json.bak";
const TEMP: &str = "settings.json.tmp";

#[derive(Debug)]
pub enum LoadError {
    /// The file was written by a newer program. The file is not changed.
    TooNew(u64),
    Damaged(String),
    Io(String),
}

#[derive(Debug)]
pub enum SaveError {
    Io(String),
}

#[derive(Serialize)]
struct FileOut<'a> {
    schema: u32,
    app: &'a AppSettings,
    config: &'a Config,
}

#[derive(Deserialize)]
struct FileIn {
    app: AppSettings,
    #[serde(default)]
    config: Config,
}

/// The fields of schema 1 that differ from schema 2. Unknown fields of old files are ignored.
#[derive(Deserialize, Default)]
#[serde(default)]
struct V1 {
    tls_strategy: String,
    quic_strategy: String,
    tls_extra: Vec<Extra>,
    hosts: String,
    use_hostlist: bool,
}

/// `ZAPRET2_EASY_HOME`, else `%APPDATA%\zapret2-easy`, else `$XDG_CONFIG_HOME/zapret2-easy`,
/// else `~/.config/zapret2-easy`.
pub fn data_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("ZAPRET2_EASY_HOME") {
        return PathBuf::from(home);
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("zapret2-easy")
}

/// Reads and migrates the file in `dir`. A missing file gives the defaults. Nothing is written.
pub fn load(dir: &Path) -> Result<(AppSettings, Config), LoadError> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok((AppSettings::default(), Config::default()))
        }
        Err(e) => Err(LoadError::Io(e.to_string())),
    }
}

/// Parses the text of a settings file of any known schema.
pub fn parse(text: &str) -> Result<(AppSettings, Config), LoadError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| LoadError::Damaged(e.to_string()))?;
    if !value.is_object() {
        return Err(LoadError::Damaged(
            "the settings file must hold one JSON object".into(),
        ));
    }
    let schema = value.get("schema").and_then(|s| s.as_u64()).unwrap_or(1);
    if schema > u64::from(SCHEMA) {
        return Err(LoadError::TooNew(schema));
    }
    if schema == 1 {
        return migrate_v1(value);
    }
    let file: FileIn =
        serde_json::from_value(value).map_err(|e| LoadError::Damaged(e.to_string()))?;
    Ok((file.app, file.config))
}

fn migrate_v1(value: serde_json::Value) -> Result<(AppSettings, Config), LoadError> {
    let old: V1 =
        serde_json::from_value(value.clone()).map_err(|e| LoadError::Damaged(e.to_string()))?;
    let mut app: AppSettings =
        serde_json::from_value(value).map_err(|e| LoadError::Damaged(e.to_string()))?;
    let legacy = Legacy {
        tls_strategy: old.tls_strategy,
        quic_strategy: old.quic_strategy,
        tls_extra: old.tls_extra,
        hosts: old.hosts,
        use_hostlist: old.use_hostlist,
    };
    app.legacy = if legacy == Legacy::default() {
        None
    } else {
        Some(legacy)
    };
    Ok((app, Config::default()))
}

/// The text of a settings file of the current schema.
pub fn render(app: &AppSettings, cfg: &Config) -> Result<String, SaveError> {
    serde_json::to_string_pretty(&FileOut {
        schema: SCHEMA,
        app,
        config: cfg,
    })
    .map_err(|e| SaveError::Io(e.to_string()))
}

pub fn save(dir: &Path, app: &AppSettings, cfg: &Config) -> Result<(), SaveError> {
    save_with(dir, app, cfg, || Ok(()))
}

/// `before_rename` runs after the temporary file is written and before it replaces the real one.
/// Tests use it to inject a failure at that point.
pub fn save_with(
    dir: &Path,
    app: &AppSettings,
    cfg: &Config,
    before_rename: impl FnOnce() -> std::io::Result<()>,
) -> Result<(), SaveError> {
    let io = |e: std::io::Error| SaveError::Io(e.to_string());
    let json = render(app, cfg)?;
    fs::create_dir_all(dir).map_err(io)?;
    let target = dir.join(FILE);
    if target.exists() {
        fs::copy(&target, dir.join(BACKUP)).map_err(io)?;
    }
    let temp = dir.join(TEMP);
    let mut file = fs::File::create(&temp).map_err(io)?;
    file.write_all(json.as_bytes()).map_err(io)?;
    file.sync_all().map_err(io)?;
    drop(file);
    if let Err(e) = before_rename() {
        let _ = fs::remove_file(&temp);
        return Err(io(e));
    }
    fs::rename(&temp, &target).map_err(io)
}

/// Writes a settings export to any path (the Application page).
pub fn export_to(path: &str, app: &AppSettings, cfg: &Config) -> Result<(), String> {
    let json = render(app, cfg).map_err(|SaveError::Io(e)| e)?;
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn import_from(path: &str) -> Result<(AppSettings, Config), String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse(&text).map_err(|e| match e {
        LoadError::TooNew(v) => format!("schema {v}"),
        LoadError::Damaged(m) | LoadError::Io(m) => m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Value};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("z2e-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn s0a_4_new_directory_gets_schema_2_after_first_save() {
        let dir = temp_dir("fresh");
        let (app, cfg) = load(&dir).unwrap();
        assert_eq!(app, AppSettings::default());
        assert!(!dir.join(FILE).exists());
        save(&dir, &app, &cfg).unwrap();
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["schema"], 2);
        assert_eq!(load(&dir).unwrap().0, AppSettings::default());
    }

    #[test]
    fn s0a_4_v020_fixture_opens_with_every_field_kept() {
        let (app, cfg) = parse(include_str!(
            "../../tests/fixtures/old-settings/v0.2.0.json"
        ))
        .unwrap();
        assert!(app.en && app.light && app.tray && app.test_http3 && app.remove_windivert);
        assert_eq!(app.install_dir, "D:\\zapret2");
        assert_eq!(app.domains, "youtube.com\ndiscord.com");
        assert_eq!(app.scan_level, 2);
        assert_eq!(app.list_src, "https://example.org/list.txt");
        assert_eq!(app.cfg_path, "D:\\backup\\z2e.json");
        assert_eq!(
            (
                app.ow_host.as_str(),
                app.ow_port.as_str(),
                app.ow_version.as_str(),
                app.ow_lan.as_str()
            ),
            ("10.0.0.1", "2222", "v1.0.6", "br-lan")
        );
        let legacy = app.legacy.expect("strategy fields go to legacy");
        assert_eq!(
            legacy.tls_strategy,
            "--payload=tls_client_hello --lua-desync=multisplit:pos=2"
        );
        assert_eq!(
            legacy.quic_strategy,
            "--lua-desync=fake:blob=fake_default_quic:repeats=6"
        );
        assert_eq!(legacy.hosts, "youtube.com\ngooglevideo.com");
        assert!(legacy.use_hostlist);
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn s0a_4_v030_fixture_opens_with_every_field_kept() {
        let (app, _) = parse(include_str!(
            "../../tests/fixtures/old-settings/v0.3.0.json"
        ))
        .unwrap();
        assert!(!app.ipv6 && app.tray && app.test_http3 && app.remove_files);
        assert_eq!(app.scan_level, 3);
        assert_eq!(app.list_src, "C:\\lists\\hosts.txt");
        let legacy = app.legacy.expect("strategy fields go to legacy");
        assert_eq!(legacy.tls_extra.len(), 1);
        assert_eq!(legacy.tls_extra[0].hosts, "a.example\nb.example");
        assert_eq!(
            legacy.tls_strategy,
            "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5:ip_ttl=4"
        );
        assert_eq!(legacy.hosts, "x.example");
        assert!(legacy.use_hostlist);
    }

    #[test]
    fn s0a_4_migrated_file_survives_a_save_and_load() {
        let dir = temp_dir("migrate");
        fs::write(
            dir.join(FILE),
            include_str!("../../tests/fixtures/old-settings/v0.3.0.json"),
        )
        .unwrap();
        let (app, cfg) = load(&dir).unwrap();
        save(&dir, &app, &cfg).unwrap();
        assert_eq!(load(&dir).unwrap().0, app);
        assert!(dir.join(BACKUP).exists());
    }

    #[test]
    fn s0a_4_file_with_newer_schema_is_refused_and_left_unchanged() {
        let dir = temp_dir("newer");
        let text = r#"{"schema": 3, "app": {}, "config": {}}"#;
        fs::write(dir.join(FILE), text).unwrap();
        match load(&dir) {
            Err(LoadError::TooNew(3)) => {}
            other => panic!("expected TooNew(3), got {other:?}"),
        }
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), text);
    }

    #[test]
    fn s0a_4_damaged_file_is_an_error_not_a_panic() {
        let dir = temp_dir("damaged");
        for text in [
            "",
            "{",
            "[]",
            r#"{"schema": 2}"#,
            r#"{"schema": 2, "app": {"en": "yes"}}"#,
        ] {
            fs::write(dir.join(FILE), text).unwrap();
            assert!(matches!(load(&dir), Err(LoadError::Damaged(_))), "{text:?}");
        }
    }

    #[test]
    fn s0a_4_config_round_trips_through_the_file() {
        let dir = temp_dir("config");
        let cfg = Config {
            globals: vec![Entry {
                id: "g.debug".into(),
                value: Value::Flag(true),
            }],
            lua_init: vec!["@zapret-lib.lua".into()],
            ..Config::default()
        };
        save(&dir, &AppSettings::default(), &cfg).unwrap();
        assert_eq!(load(&dir).unwrap().1, cfg);
    }

    #[test]
    fn s0a_5_failure_before_rename_keeps_the_old_file() {
        let dir = temp_dir("atomic");
        let first = AppSettings {
            install_dir: "C:\\first".into(),
            ..AppSettings::default()
        };
        save(&dir, &first, &Config::default()).unwrap();
        let before = fs::read_to_string(dir.join(FILE)).unwrap();
        let second = AppSettings {
            install_dir: "C:\\second".into(),
            ..AppSettings::default()
        };
        let result = save_with(&dir, &second, &Config::default(), || {
            Err(std::io::Error::other("injected"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), before);
        assert!(!dir.join(TEMP).exists());
        assert_eq!(load(&dir).unwrap().0.install_dir, "C:\\first");
    }

    #[test]
    fn s0a_5_successful_save_keeps_the_previous_content_as_backup() {
        let dir = temp_dir("backup");
        let first = AppSettings {
            install_dir: "C:\\first".into(),
            ..AppSettings::default()
        };
        save(&dir, &first, &Config::default()).unwrap();
        let first_text = fs::read_to_string(dir.join(FILE)).unwrap();
        let second = AppSettings {
            install_dir: "C:\\second".into(),
            ..AppSettings::default()
        };
        save(&dir, &second, &Config::default()).unwrap();
        assert_eq!(fs::read_to_string(dir.join(BACKUP)).unwrap(), first_text);
        assert_ne!(fs::read_to_string(dir.join(FILE)).unwrap(), first_text);
    }

    #[test]
    fn s0a_6_environment_variable_overrides_the_default_directory() {
        // One test owns both cases because the environment is shared by the test threads.
        let dir = temp_dir("home");
        std::env::set_var("ZAPRET2_EASY_HOME", &dir);
        assert_eq!(data_dir(), dir);
        std::env::remove_var("ZAPRET2_EASY_HOME");
        std::env::set_var("APPDATA", "/appdata-base");
        assert_eq!(
            data_dir(),
            PathBuf::from("/appdata-base").join("zapret2-easy")
        );
        std::env::remove_var("APPDATA");
        std::env::set_var("XDG_CONFIG_HOME", "/xdg-base");
        assert_eq!(data_dir(), PathBuf::from("/xdg-base").join("zapret2-easy"));
        std::env::remove_var("XDG_CONFIG_HOME");
    }

    #[test]
    fn s0a_4_export_and_import_round_trip_through_a_path() {
        let dir = temp_dir("export");
        let path = dir.join("nested").join("out.json");
        let path = path.to_string_lossy().into_owned();
        let app = AppSettings {
            install_dir: "C:\\exported".into(),
            ..AppSettings::default()
        };
        export_to(&path, &app, &Config::default()).unwrap();
        assert_eq!(import_from(&path).unwrap().0, app);
        assert!(import_from(&dir.join("missing.json").to_string_lossy()).is_err());
    }
}
