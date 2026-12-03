//! Settings file: directory resolution, atomic save with a backup, schema migration (section 4.3).

use super::import::import_args_with;
use super::{Config, Entry, Profile, Step, Value};
use crate::catalog::{self, Def};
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

/// What a successful read gives: the settings, the configuration and the names of the settings
/// whose value in the file was not valid and was replaced by the default.
#[derive(Debug)]
pub struct Loaded {
    pub app: AppSettings,
    pub cfg: Config,
    pub reset: Vec<String>,
}

/// Reads and migrates the file in `dir`. A missing file gives the defaults. Nothing is written.
pub fn load(dir: &Path) -> Result<Loaded, LoadError> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => parse_report(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Loaded {
            app: AppSettings::default(),
            cfg: Config::default(),
            reset: Vec::new(),
        }),
        Err(e) => Err(LoadError::Io(e.to_string())),
    }
}

/// Parses the text of a settings file of any known schema; a value that is not valid for its
/// setting is replaced by the default and named in `reset`.
pub fn parse_report(text: &str) -> Result<Loaded, LoadError> {
    parse_report_with(catalog::all(), text)
}

/// `parse_report` against an explicit list of definitions, which the conversion of schema 1
/// needs to read the old strategy strings.
pub(crate) fn parse_report_with(defs: &[Def], text: &str) -> Result<Loaded, LoadError> {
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
        let (app, cfg) = migrate_v1(defs, value)?;
        return Ok(Loaded {
            app,
            cfg,
            reset: Vec::new(),
        });
    }
    let config = value
        .get("config")
        .cloned()
        .unwrap_or(serde_json::Value::Object(Default::default()));
    let cfg: Config =
        serde_json::from_value(config).map_err(|e| LoadError::Damaged(e.to_string()))?;
    let app_value = value
        .get("app")
        .cloned()
        .ok_or_else(|| LoadError::Damaged("the `app` part is missing".into()))?;
    let (app, reset) = lenient_app(&app_value)?;
    Ok(Loaded { app, cfg, reset })
}

/// Builds the settings field by field: a field with a value of the wrong type or outside its
/// range keeps its default and is named in the second result.
fn lenient_app(value: &serde_json::Value) -> Result<(AppSettings, Vec<String>), LoadError> {
    let given = value
        .as_object()
        .ok_or_else(|| LoadError::Damaged("`app` must be an object".into()))?;
    let mut merged = serde_json::to_value(AppSettings::default())
        .map_err(|e| LoadError::Damaged(e.to_string()))?;
    let mut reset = Vec::new();
    for (key, field) in given {
        let Some(slot) = merged.as_object_mut().filter(|m| m.contains_key(key)) else {
            continue;
        };
        let before = slot.insert(key.clone(), field.clone());
        let candidate = serde_json::from_value::<AppSettings>(merged.clone())
            .ok()
            .filter(|a| in_range(a, key));
        if candidate.is_none() {
            reset.push(key.clone());
            if let (Some(old), Some(map)) = (before, merged.as_object_mut()) {
                map.insert(key.clone(), old);
            }
        }
    }
    let app = serde_json::from_value(merged).map_err(|e| LoadError::Damaged(e.to_string()))?;
    Ok((app, reset))
}

/// Range rules of the settings that a type alone cannot give.
fn in_range(app: &AppSettings, key: &str) -> bool {
    match key {
        "scan_level" => app.scan_level < crate::settings::SCAN_KEYS.len(),
        _ => true,
    }
}

/// Reads a settings file of any schema and drops the report of replaced values.
pub fn parse(text: &str) -> Result<(AppSettings, Config), LoadError> {
    parse_report(text).map(|l| (l.app, l.cfg))
}

fn migrate_v1(defs: &[Def], value: serde_json::Value) -> Result<(AppSettings, Config), LoadError> {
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
    let mut cfg = Config::default();
    app.legacy = if legacy == Legacy::default() {
        None
    } else {
        convert_legacy(defs, &legacy, &mut cfg);
        Some(legacy)
    };
    Ok((app, cfg))
}

fn entry(id: &str, value: Value) -> Entry {
    Entry {
        id: id.to_string(),
        value,
    }
}

fn tcp_filters(extra: Option<Entry>) -> Vec<Entry> {
    let mut filters = vec![
        entry("p.filter_tcp", Value::Text("443".into())),
        entry("p.filter_l7", Value::List(vec!["tls".into()])),
    ];
    filters.extend(extra);
    filters
}

/// Section 4.3: the strategy fields of schema 1 become profiles. The fields stay in `legacy`
/// until `save` has copied the old file, so a failed conversion loses nothing.
pub(crate) fn convert_legacy(defs: &[Def], legacy: &Legacy, cfg: &mut Config) {
    let profile = |name: String, filters: Vec<Entry>, steps: Vec<Step>| Profile {
        name,
        skip: false,
        is_template: false,
        imports: Vec::new(),
        filters,
        steps,
    };
    let list = legacy.use_hostlist && !legacy.hosts.trim().is_empty();
    let hostlist = |file: String| Some(entry("l.hostlist", Value::Text(file)));
    for (i, extra) in legacy.tls_extra.iter().enumerate() {
        let file = format!("guide-hosts-extra{}.txt", i + 1);
        cfg.profiles.push(profile(
            format!("extra-{}", i + 1),
            tcp_filters(hostlist(file)),
            import_args_with(defs, &extra.args),
        ));
    }
    if !legacy.tls_strategy.trim().is_empty() {
        let mut steps = vec![Step::OutRange("-d10".into())];
        steps.extend(import_args_with(defs, &legacy.tls_strategy));
        let main_list = hostlist("guide-hosts.txt".into()).filter(|_| list);
        cfg.profiles
            .push(profile("main".into(), tcp_filters(main_list), steps));
    }
    if !legacy.quic_strategy.trim().is_empty() {
        let mut filters = vec![
            entry("p.filter_udp", Value::Text("443".into())),
            entry("p.filter_l7", Value::List(vec!["quic".into()])),
        ];
        filters.extend(hostlist("guide-hosts.txt".into()).filter(|_| list));
        cfg.profiles.push(profile(
            "quic".into(),
            filters,
            import_args_with(defs, &legacy.quic_strategy),
        ));
    }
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
    fs::create_dir_all(dir).map_err(io)?;
    let target = dir.join(FILE);
    let mut stored = app.clone();
    if target.exists() {
        fs::copy(&target, dir.join(BACKUP)).map_err(io)?;
        // The strategy fields were converted on load; they go only now that the old file
        // has a copy.
        stored.legacy = None;
    }
    let json = render(&stored, cfg)?;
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

/// Why an import was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    Unreadable(String),
    TooNew(u64),
    Invalid(String),
    /// A value holds a control character; the field path is given.
    ControlCharacter(String),
}

impl ImportError {
    /// The reason in plain words, for the log.
    pub fn describe(&self, en: bool) -> String {
        match self {
            ImportError::Unreadable(e) => format!(
                "{}: {e}",
                crate::i18n::tr(en, "файл не читается", "the file cannot be read")
            ),
            ImportError::TooNew(v) => format!(
                "{} {v}",
                crate::i18n::tr(
                    en,
                    "файл создан более новой версией программы, схема",
                    "the file was written by a newer program version, schema"
                )
            ),
            ImportError::Invalid(e) => format!(
                "{}: {e}",
                crate::i18n::tr(
                    en,
                    "файл настроек повреждён",
                    "the settings file is damaged"
                )
            ),
            ImportError::ControlCharacter(p) => format!(
                "{} {p}",
                crate::i18n::tr(
                    en,
                    "в файле управляющий символ в значении",
                    "the file has a control character in the value"
                )
            ),
        }
    }
}

/// The path of the first string with a control character other than a line break or a tab.
fn find_control_character(value: &serde_json::Value, path: &str) -> Option<String> {
    match value {
        serde_json::Value::String(s) => s
            .chars()
            .any(|c| (c < ' ' && !matches!(c, '\n' | '\r' | '\t')) || c == '\u{7f}')
            .then(|| path.to_string()),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(i, v)| find_control_character(v, &format!("{path}[{i}]"))),
        serde_json::Value::Object(map) => map
            .iter()
            .find_map(|(k, v)| find_control_character(v, &format!("{path}.{k}"))),
        _ => None,
    }
}

/// Checks an imported file without changing anything: a newer schema, a damaged file and a value
/// with a control character are refused.
pub fn check_import(text: &str) -> Result<Loaded, ImportError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| ImportError::Invalid(e.to_string()))?;
    if let Some(path) = find_control_character(&value, "") {
        return Err(ImportError::ControlCharacter(path));
    }
    parse_report(text).map_err(|e| match e {
        LoadError::TooNew(v) => ImportError::TooNew(v),
        LoadError::Damaged(m) | LoadError::Io(m) => ImportError::Invalid(m),
    })
}

pub fn import_from(path: &str) -> Result<Loaded, ImportError> {
    let text = fs::read_to_string(path).map_err(|e| ImportError::Unreadable(e.to_string()))?;
    check_import(&text)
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
        let Loaded { app, cfg, .. } = load(&dir).unwrap();
        assert_eq!(app, AppSettings::default());
        assert!(!dir.join(FILE).exists());
        save(&dir, &app, &cfg).unwrap();
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["schema"], 2);
        assert_eq!(load(&dir).unwrap().app, AppSettings::default());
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
        let names: Vec<&str> = cfg.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["main", "quic"]);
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
        let Loaded { app, cfg, .. } = load(&dir).unwrap();
        save(&dir, &app, &cfg).unwrap();
        let again = load(&dir).unwrap();
        assert_eq!(
            again.app,
            AppSettings {
                legacy: None,
                ..app
            }
        );
        assert_eq!(again.cfg, cfg);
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
        for text in ["", "{", "[]", r#"{"schema": 2}"#] {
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
        assert_eq!(load(&dir).unwrap().cfg, cfg);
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
        assert_eq!(load(&dir).unwrap().app.install_dir, "C:\\first");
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
        assert_eq!(import_from(&path).unwrap().app, app);
        assert!(import_from(&dir.join("missing.json").to_string_lossy()).is_err());
    }

    fn app_json(fields: &str) -> String {
        format!(r#"{{"schema": 2, "app": {{{fields}}}, "config": {{}}}}"#)
    }

    // ------------------------------------------------------------------ S5.1

    #[test]
    fn s5_1_language_and_theme_are_saved_and_read_back() {
        let dir = temp_dir("langtheme");
        let app = AppSettings {
            en: true,
            light: true,
            ..AppSettings::default()
        };
        save(&dir, &app, &Config::default()).unwrap();
        let back = load(&dir).unwrap();
        assert!(back.app.en && back.app.light && back.reset.is_empty());
    }

    #[test]
    fn s5_1_an_unknown_value_falls_back_to_the_default_and_is_reported() {
        let text = app_json(
            r#""en": "yes", "light": true, "level": "wizard", "scan_level": 99, "install_dir": "D:\\z", "tray": 5"#,
        );
        let loaded = parse_report(&text).unwrap();
        let defaults = AppSettings::default();
        assert_eq!(loaded.app.en, defaults.en);
        assert_eq!(loaded.app.level, defaults.level);
        assert_eq!(loaded.app.scan_level, defaults.scan_level);
        assert_eq!(loaded.app.tray, defaults.tray);
        assert!(
            loaded.app.light,
            "a valid value next to the broken ones is kept"
        );
        assert_eq!(loaded.app.install_dir, "D:\\z");
        let mut reset = loaded.reset.clone();
        reset.sort();
        assert_eq!(reset, ["en", "level", "scan_level", "tray"]);
    }

    #[test]
    fn s5_1_valid_values_and_unknown_field_names_report_nothing() {
        let text = app_json(
            r#""en": true, "level": "expert", "scan_level": 3, "from_the_future": [1, 2]"#,
        );
        let loaded = parse_report(&text).unwrap();
        assert!(loaded.reset.is_empty());
        assert!(loaded.app.en && loaded.app.scan_level == 3);
        assert_eq!(loaded.app.level, crate::settings::ScreenLevel::Expert);
    }

    #[test]
    fn s5_1_a_file_whose_app_part_is_missing_or_not_an_object_is_damaged() {
        for text in [
            r#"{"schema": 2}"#,
            r#"{"schema": 2, "app": 5}"#,
            r#"{"schema": 2, "app": []}"#,
        ] {
            assert!(
                matches!(parse_report(text), Err(LoadError::Damaged(_))),
                "{text}"
            );
        }
    }

    // ------------------------------------------------------------------ S5.2

    #[test]
    fn s5_2_a_newer_schema_is_refused() {
        assert_eq!(
            check_import(r#"{"schema": 3, "app": {}}"#).unwrap_err(),
            ImportError::TooNew(3)
        );
        assert_eq!(
            check_import(r#"{"schema": 99, "app": {}}"#).unwrap_err(),
            ImportError::TooNew(99)
        );
    }

    #[test]
    fn s5_2_an_invalid_file_is_refused() {
        for text in [
            "",
            "{",
            "[]",
            "null",
            "42",
            r#"{"schema": 2}"#,
            r#"{"schema": 2, "app": {}, "config": 7}"#,
        ] {
            assert!(
                matches!(check_import(text), Err(ImportError::Invalid(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn s5_2_a_control_character_in_any_value_is_refused_with_its_path() {
        for (fields, path) in [
            (r#""install_dir": "C:\\z\u0007""#, ".app.install_dir"),
            (r#""ow_host": "a\u0000b""#, ".app.ow_host"),
            (r#""cfg_path": "x\u007fy""#, ".app.cfg_path"),
            (
                r#""legacy": {"tls_extra": [{"args": "a\u001bb", "hosts": ""}]}"#,
                ".app.legacy.tls_extra[0].args",
            ),
        ] {
            assert_eq!(
                check_import(&app_json(fields)).unwrap_err(),
                ImportError::ControlCharacter(path.to_string()),
                "{fields}"
            );
        }
        let in_config = r#"{"schema": 2, "app": {}, "config": {"lua_init": ["a\u0001"]}}"#;
        assert_eq!(
            check_import(in_config).unwrap_err(),
            ImportError::ControlCharacter(".config.lua_init[0]".into())
        );
    }

    #[test]
    fn s5_2_line_breaks_and_tabs_in_lists_are_fine() {
        let text = app_json(r#""domains": "a.example\nb.example\r\n\tc.example""#);
        let loaded = check_import(&text).unwrap();
        assert_eq!(loaded.app.domains, "a.example\nb.example\r\n\tc.example");
    }

    #[test]
    fn s5_2_a_refused_import_changes_no_file() {
        let dir = temp_dir("import-refused");
        let path = dir.join("in.json");
        let bad = r#"{"schema": 9, "app": {}}"#;
        fs::write(&path, bad).unwrap();
        save(&dir, &AppSettings::default(), &Config::default()).unwrap();
        let before = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(
            import_from(&path.to_string_lossy()).unwrap_err(),
            ImportError::TooNew(9)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), before);
    }

    #[test]
    fn s5_2_a_missing_file_is_unreadable() {
        let path = temp_dir("import-missing").join("nope.json");
        assert!(matches!(
            import_from(&path.to_string_lossy()),
            Err(ImportError::Unreadable(_))
        ));
    }

    #[test]
    fn s5_2_export_then_import_gives_the_same_settings() {
        let dir = temp_dir("export-import");
        let path = dir.join("out.json").to_string_lossy().into_owned();
        let app = AppSettings {
            install_dir: "E:\\z2".into(),
            en: true,
            scan_level: 2,
            ..AppSettings::default()
        };
        export_to(&path, &app, &Config::default()).unwrap();
        let loaded = import_from(&path).unwrap();
        assert_eq!(loaded.app, app);
        assert!(loaded.reset.is_empty());
    }

    #[test]
    fn s5_2_every_refusal_has_a_text_in_both_languages() {
        let all = [
            ImportError::Unreadable("x".into()),
            ImportError::TooNew(3),
            ImportError::Invalid("x".into()),
            ImportError::ControlCharacter(".app.x".into()),
        ];
        for e in all {
            let (ru, en) = (e.describe(false), e.describe(true));
            assert_ne!(ru, en, "{e:?}");
        }
    }

    use crate::model::testkit::{defs, desync, flag, int, list, payload, text};

    const V030: &str = include_str!("../../tests/fixtures/old-settings/v0.3.0.json");

    fn migrated(text: &str) -> (AppSettings, Config) {
        let l = parse_report_with(defs(), text).unwrap();
        (l.app, l.cfg)
    }

    fn tls_filters(file: &str) -> Vec<Entry> {
        vec![
            text("p.filter_tcp", "443"),
            list("p.filter_l7", &["tls"]),
            text("l.hostlist", file),
        ]
    }

    #[test]
    fn s7_10_the_v030_fixture_becomes_extra_main_and_quic_profiles_in_that_order() {
        let (_, cfg) = migrated(V030);
        let names: Vec<&str> = cfg.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["extra-1", "main", "quic"]);
        assert!(cfg.templates.is_empty() && cfg.globals.is_empty());
        let extra = &cfg.profiles[0];
        assert_eq!(extra.filters, tls_filters("guide-hosts-extra1.txt"));
        assert_eq!(
            extra.steps,
            [
                payload(&["tls_client_hello"]),
                desync("multisplit", vec![text("f.multisplit.pos", "2")])
            ]
        );
        let main = &cfg.profiles[1];
        assert_eq!(main.filters, tls_filters("guide-hosts.txt"));
        assert_eq!(
            main.steps,
            [
                Step::OutRange("-d10".into()),
                payload(&["tls_client_hello"]),
                desync(
                    "fake",
                    vec![
                        text("f.fake.blob", "fake_default_tls"),
                        flag("s.fooling.tcp_md5"),
                        int("s.fooling.ip_ttl", 4)
                    ]
                ),
            ]
        );
        let quic = &cfg.profiles[2];
        assert_eq!(
            quic.filters,
            [
                text("p.filter_udp", "443"),
                list("p.filter_l7", &["quic"]),
                text("l.hostlist", "guide-hosts.txt")
            ]
        );
        assert_eq!(
            quic.steps,
            [desync(
                "fake",
                vec![
                    text("f.fake.blob", "fake_default_quic"),
                    int("s.rawsend.repeats", 6)
                ]
            )]
        );
    }

    #[test]
    fn s7_10_without_the_host_list_switch_the_main_and_quic_profiles_have_no_list() {
        let text = V030.replace("\"use_hostlist\": true", "\"use_hostlist\": false");
        let (_, cfg) = migrated(&text);
        assert!(cfg.profiles[1].filters.iter().all(|e| e.id != "l.hostlist"));
        assert!(cfg.profiles[2].filters.iter().all(|e| e.id != "l.hostlist"));
        assert!(cfg.profiles[0].filters.iter().any(|e| e.id == "l.hostlist"));
        let no_hosts = V030.replace("\"hosts\": \"x.example\"", "\"hosts\": \"\"");
        let (_, cfg) = migrated(&no_hosts);
        assert!(cfg.profiles[1].filters.iter().all(|e| e.id != "l.hostlist"));
    }

    #[test]
    fn s7_10_an_empty_strategy_makes_no_profile_and_extras_are_numbered_in_order() {
        let bare = V030
            .replace("\"tls_strategy\": \"--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5:ip_ttl=4\"", "\"tls_strategy\": \"\"")
            .replace("\"quic_strategy\": \"--lua-desync=fake:blob=fake_default_quic:repeats=6\"", "\"quic_strategy\": \"\"");
        let (_, cfg) = migrated(&bare);
        let names: Vec<&str> = cfg.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["extra-1"]);
        let two = V030.replace(
            "\"tls_extra\": [",
            "\"tls_extra\": [{\"args\": \"--lua-desync=fake:blob=b\", \"hosts\": \"c.example\"}, ",
        );
        let (_, cfg) = migrated(&two);
        let names: Vec<&str> = cfg.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["extra-1", "extra-2", "main", "quic"]);
        assert_eq!(
            cfg.profiles[1].filters[2],
            text("l.hostlist", "guide-hosts-extra2.txt")
        );
    }

    #[test]
    fn s7_10_unreadable_arguments_survive_as_raw_steps() {
        let (_, cfg) = parse_report(V030).map(|l| (l.app, l.cfg)).unwrap();
        let main = cfg.profiles.iter().find(|p| p.name == "main").unwrap();
        assert!(main.steps.iter().any(|s| matches!(s, Step::Raw(_))));
    }

    #[test]
    fn s7_10_legacy_stays_until_a_backup_copy_exists_and_goes_after_it() {
        let dir = temp_dir("legacy-after-backup");
        fs::write(dir.join(FILE), V030).unwrap();
        let Loaded { app, cfg, .. } = load(&dir).unwrap();
        assert!(app.legacy.is_some());
        assert!(!dir.join(BACKUP).exists());
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), V030);
        save(&dir, &app, &cfg).unwrap();
        assert_eq!(fs::read_to_string(dir.join(BACKUP)).unwrap(), V030);
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join(FILE)).unwrap()).unwrap();
        assert!(saved["app"]["legacy"].is_null());
        assert_eq!(saved["schema"], 2);
        assert_eq!(load(&dir).unwrap().cfg, cfg);
        assert!(load(&dir).unwrap().app.legacy.is_none());
    }

    #[test]
    fn s7_10_legacy_is_kept_when_there_was_no_file_to_copy() {
        let dir = temp_dir("legacy-no-file");
        let (app, cfg) = migrated(V030);
        save(&dir, &app, &cfg).unwrap();
        assert!(!dir.join(BACKUP).exists());
        assert!(load(&dir).unwrap().app.legacy.is_some());
    }

    #[test]
    fn s7_10_a_failed_backup_copy_stops_the_save_and_keeps_the_old_file_and_legacy() {
        let dir = temp_dir("legacy-copy-fails");
        fs::write(dir.join(FILE), V030).unwrap();
        fs::create_dir(dir.join(BACKUP)).unwrap();
        let Loaded { app, cfg, .. } = load(&dir).unwrap();
        assert!(save(&dir, &app, &cfg).is_err());
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), V030);
        assert!(app.legacy.is_some());
    }

    #[test]
    fn s7_10_a_file_of_schema_2_is_not_converted_again() {
        let dir = temp_dir("schema-2-stays");
        let (app, cfg) = migrated(V030);
        fs::write(dir.join(FILE), "{}").unwrap();
        save(&dir, &app, &cfg).unwrap();
        let again = load(&dir).unwrap();
        assert_eq!(again.cfg.profiles.len(), 3);
    }
}
