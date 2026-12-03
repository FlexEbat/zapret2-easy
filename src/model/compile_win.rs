//! Config to winws2 configuration lines (section 5): one argument per line, for `winws2.exe @file`.

use super::validate::{validate_config_with, ErrorCode, Issue};
use super::{Call, Config, Entry, Profile, Step, Target, Value};
use crate::catalog::{self, Def, Kind};

pub struct OutFile {
    pub name: String,
    pub content: String,
}

pub struct Compiled {
    pub lines: Vec<String>,
    pub files: Vec<OutFile>,
    pub issues: Vec<Issue>,
}

pub struct Paths {
    pub install_dir: String,
}

pub fn compile_windows(cfg: &Config, paths: &Paths) -> Compiled {
    compile_with(catalog::all(), cfg, paths)
}

/// `compile_windows` against an explicit list of definitions.
pub(crate) fn compile_with(defs: &[Def], cfg: &Config, paths: &Paths) -> Compiled {
    let mut out = Writer {
        defs,
        paths,
        lines: Vec::new(),
        issues: validate_config_with(defs, cfg, Target::Windows),
    };
    out.entries(&cfg.globals, None);
    for v in &cfg.lua_init {
        let value = match v.strip_prefix('@') {
            Some(path) => format!("@{}", expand_path(&paths.install_dir, path)),
            None => v.clone(),
        };
        out.push(format!("--lua-init={value}"), "g.lua_init", None);
    }
    for v in &cfg.blobs {
        out.push(
            format!("--blob={}", expand_blob(&paths.install_dir, v)),
            "g.blob",
            None,
        );
    }
    let blocks = cfg
        .templates
        .iter()
        .map(|p| (p, true))
        .chain(cfg.profiles.iter().map(|p| (p, false)));
    for (n, (profile, template)) in blocks.enumerate() {
        out.profile(profile, template, n == 0);
    }
    Compiled {
        lines: out.lines,
        files: Vec::new(),
        issues: out.issues,
    }
}

struct Writer<'a> {
    defs: &'a [Def],
    paths: &'a Paths,
    lines: Vec<String>,
    issues: Vec<Issue>,
}

impl Writer<'_> {
    /// Adds a line unless it would break the one-argument-per-line format.
    fn push(&mut self, line: String, id: &str, profile: Option<&str>) {
        let code = if line.chars().any(char::is_control) {
            Some(ErrorCode::ControlCharacter)
        } else if line.contains(' ') {
            Some(ErrorCode::ContainsSpace)
        } else {
            None
        };
        match code {
            Some(code) => self.issues.push(Issue {
                id: id.to_string(),
                profile: profile.map(str::to_string),
                code,
                detail: line,
            }),
            None => self.lines.push(line),
        }
    }

    /// Settings in the order of Appendix B. A setting the catalog does not know is skipped:
    /// `validate_config_with` has already reported it.
    fn entries(&mut self, entries: &[Entry], profile: Option<&str>) {
        let mut known: Vec<(usize, &Entry)> = entries
            .iter()
            .filter_map(|e| index_of(self.defs, &e.id).map(|i| (i, e)))
            .collect();
        known.sort_by_key(|(i, _)| *i);
        for (i, e) in known {
            if let Some(line) = entry_line(&self.defs[i], &e.value, &self.paths.install_dir) {
                self.push(line, &e.id, profile);
            }
        }
    }

    fn profile(&mut self, p: &Profile, template: bool, first: bool) {
        let name = Some(p.name.as_str());
        if !first {
            self.lines.push("--new".to_string());
        }
        if template {
            self.push(format!("--template={}", p.name), "p.template", name);
        } else if !p.name.is_empty() {
            self.push(format!("--name={}", p.name), "p.name", name);
        }
        if p.skip {
            self.lines.push("--skip".to_string());
        }
        for import in &p.imports {
            self.push(format!("--import={import}"), "p.import", name);
        }
        self.entries(&p.filters, name);
        for step in &p.steps {
            let line = match step {
                Step::Payload(kinds) => format!("--payload={}", kinds.join(",")),
                Step::OutRange(r) => format!("--out-range={r}"),
                Step::InRange(r) => format!("--in-range={r}"),
                Step::Desync(call) => call_text(call),
                Step::Raw(raw) => {
                    self.lines.push(raw.clone());
                    continue;
                }
            };
            self.push(line, "f.desync", name);
        }
    }
}

fn index_of(defs: &[Def], id: &str) -> Option<usize> {
    defs.iter().position(|d| d.id == id)
}

/// The text of a value as the engine reads it.
pub(crate) fn value_text(v: &Value) -> String {
    match v {
        Value::Flag(_) => String::new(),
        Value::Int(n) => n.to_string(),
        Value::Text(t) => t.clone(),
        Value::List(items) => items.join(","),
    }
}

/// `--flag`, `--flag=value` or, for the option written as `--name=@`, `--name=@value`.
fn entry_line(def: &Def, value: &Value, install_dir: &str) -> Option<String> {
    let flag = def.flag?;
    let mut text = value_text(value);
    match def.kind {
        Kind::Action => None,
        Kind::Flag => Some(flag.to_string()),
        _ => {
            if matches!(def.kind, Kind::Path { .. }) {
                text = expand_path(install_dir, &text);
            }
            Some(match flag.strip_suffix("=@") {
                Some(_) => format!("{flag}{text}"),
                None => format!("{flag}={text}"),
            })
        }
    }
}

fn is_absolute(path: &str) -> bool {
    path.starts_with(['\\', '/']) || path.as_bytes().get(1) == Some(&b':')
}

/// A relative path gets the install folder in front; an absolute path stays as it is.
pub(crate) fn expand_path(install_dir: &str, path: &str) -> String {
    if path.is_empty() || is_absolute(path) {
        return path.to_string();
    }
    let base = install_dir.trim_end_matches(['\\', '/']);
    format!("{base}\\{}", path.replace('/', "\\"))
}

/// `name:0xHEX` stays; `name:@file` and `name:+N@file` get the install folder in front of a
/// relative file.
fn expand_blob(install_dir: &str, spec: &str) -> String {
    let Some((name, source)) = spec.split_once(':') else {
        return spec.to_string();
    };
    match source.split_once('@') {
        Some((offset, path)) => format!("{name}:{offset}@{}", expand_path(install_dir, path)),
        None => spec.to_string(),
    }
}

/// `%` and `#` at the start of a value and `:` inside it are escaped with a backslash.
pub(crate) fn escape_arg(v: &str) -> String {
    let mut out = String::new();
    for (i, c) in v.chars().enumerate() {
        if c == ':' || (i == 0 && (c == '%' || c == '#')) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The argument name of a function argument id: `f.fake.blob` gives `blob`.
pub(crate) fn arg_name(id: &str) -> &str {
    id.splitn(3, '.').nth(2).unwrap_or(id)
}

fn call_text(call: &Call) -> String {
    let mut s = format!("--lua-desync={}", call.func);
    for a in &call.args {
        let name = arg_name(&a.id);
        match &a.value {
            Value::Flag(_) => s.push_str(&format!(":{name}")),
            v => s.push_str(&format!(":{name}={}", escape_arg(&value_text(v)))),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_compile_windows_returns_empty_results_until_slice_7() {
        let out = compile_windows(
            &Config::default(),
            &Paths {
                install_dir: "C:\\zapret2".into(),
            },
        );
        assert!(out.lines.is_empty() && out.files.is_empty() && out.issues.is_empty());
    }

    use crate::model::testkit::{
        self, defs, desync, file_text, flag, int, list, paths, profile, text,
    };

    fn lines_of(cfg: &Config) -> Vec<String> {
        compile_with(defs(), cfg, &paths()).lines
    }

    #[test]
    fn s7_1_output_order_is_globals_then_lua_init_then_blobs_then_profiles() {
        let cfg = Config {
            globals: vec![text("w.wf_tcp_out", "443"), text("g.debug", "console")],
            lua_init: vec!["@C:\\a.lua".into(), "@C:\\b.lua".into()],
            blobs: vec!["x:0x00".into()],
            profiles: vec![profile("p1", vec![], vec![])],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg),
            [
                "--debug=console",
                "--wf-tcp-out=443",
                "--lua-init=@C:\\a.lua",
                "--lua-init=@C:\\b.lua",
                "--blob=x:0x00",
                "--name=p1"
            ]
        );
    }

    #[test]
    fn s7_1_globals_follow_the_order_of_appendix_b_not_the_order_in_the_configuration() {
        let a = Config {
            globals: vec![
                text("w.wf_udp_out", "443"),
                text("w.wf_tcp_out", "80"),
                text("g.debug", "file"),
            ],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&a),
            ["--debug=file", "--wf-tcp-out=80", "--wf-udp-out=443"]
        );
    }

    #[test]
    fn s7_2_a_profile_is_written_with_name_skip_imports_filters_and_steps() {
        let mut p = profile(
            "web",
            vec![text("l.hostlist", "C:\\h.txt"), text("p.filter_tcp", "443")],
            vec![
                testkit::payload(&["tls_client_hello"]),
                Step::OutRange("-d10".into()),
                Step::InRange("x".into()),
            ],
        );
        p.skip = true;
        p.imports = vec!["t1".into(), "t2".into()];
        let mut t = profile("t1", vec![], vec![]);
        t.is_template = true;
        let cfg = Config {
            templates: vec![t],
            profiles: vec![profile("first", vec![], vec![]), p],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg),
            [
                "--template=t1",
                "--new",
                "--name=first",
                "--new",
                "--name=web",
                "--skip",
                "--import=t1",
                "--import=t2",
                "--filter-tcp=443",
                "--hostlist=C:\\h.txt",
                "--payload=tls_client_hello",
                "--out-range=-d10",
                "--in-range=x"
            ]
        );
    }

    #[test]
    fn s7_2_the_first_profile_has_no_separator_and_an_unnamed_profile_has_no_name_line() {
        let cfg = Config {
            profiles: vec![
                profile("", vec![text("p.filter_udp", "443")], vec![]),
                profile("", vec![], vec![]),
            ],
            ..Config::default()
        };
        assert_eq!(lines_of(&cfg), ["--filter-udp=443", "--new"]);
    }

    #[test]
    fn s7_3_values_are_written_in_their_forms_one_argument_per_line() {
        let cfg = Config {
            globals: vec![
                int("g.intercept", 0),
                int("g.ctrack_disable", 1),
                text("g.ctrack_timeouts", "1:2:3"),
            ],
            profiles: vec![profile(
                "p",
                vec![
                    list("p.filter_l7", &["http", "tls"]),
                    text("p.filter_tcp", "80,443"),
                    text("p.cookie", "abc"),
                ],
                vec![],
            )],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg),
            [
                "--intercept=0",
                "--ctrack-timeouts=1:2:3",
                "--ctrack-disable=1",
                "--name=p",
                "--cookie=abc",
                "--filter-tcp=80,443",
                "--filter-l7=http,tls"
            ]
        );
    }

    #[test]
    fn s7_3_a_flag_entry_is_written_without_a_value_and_an_action_not_at_all() {
        let action = Config {
            globals: vec![flag("g.dry_run")],
            ..Config::default()
        };
        assert!(lines_of(&action).is_empty());
        let id = defs()
            .iter()
            .find(|d| matches!(d.kind, Kind::Flag) && d.flag.is_some())
            .map(|d| d.id)
            .unwrap();
        let cfg = Config {
            globals: vec![flag(id)],
            ..Config::default()
        };
        let lines = lines_of(&cfg);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("--") && !lines[0].contains('='));
    }

    #[test]
    fn s7_3_the_option_written_with_an_at_sign_gets_its_value_glued_on() {
        let cfg = Config {
            globals: vec![text("g.debug_file", "C:\\log.txt")],
            ..Config::default()
        };
        assert_eq!(lines_of(&cfg), ["--debug=@C:\\log.txt"]);
    }

    #[test]
    fn s7_3_a_value_with_a_space_or_a_control_character_is_not_written_and_is_reported() {
        let cfg = Config {
            globals: vec![
                text("g.debug_file", "C:\\my log.txt"),
                text("g.debug", "con\u{1}sole"),
            ],
            ..Config::default()
        };
        let out = compile_with(defs(), &cfg, &paths());
        assert!(out.lines.is_empty());
        let codes: Vec<ErrorCode> = out.issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&ErrorCode::ContainsSpace));
        assert!(codes.contains(&ErrorCode::ControlCharacter));
    }

    #[test]
    fn s7_3_a_setting_the_catalog_does_not_know_is_skipped_and_reported() {
        let cfg = Config {
            globals: vec![text("g.no_such_thing", "1")],
            ..Config::default()
        };
        let out = compile_with(defs(), &cfg, &paths());
        assert!(out.lines.is_empty());
        assert_eq!(out.issues.len(), 1);
        assert_eq!(out.issues[0].code, ErrorCode::UnknownId);
    }

    #[test]
    fn s7_4_a_desync_step_keeps_the_arguments_in_the_order_given() {
        let step = desync(
            "fake",
            vec![
                text("f.fake.blob", "b"),
                flag("s.fooling.tcp_md5"),
                int("s.rawsend.repeats", 6),
            ],
        );
        let cfg = Config {
            profiles: vec![profile("p", vec![], vec![step])],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg)[1],
            "--lua-desync=fake:blob=b:tcp_md5:repeats=6"
        );
        let reversed = desync(
            "fake",
            vec![
                int("s.rawsend.repeats", 6),
                flag("s.fooling.tcp_md5"),
                text("f.fake.blob", "b"),
            ],
        );
        let cfg = Config {
            profiles: vec![profile("p", vec![], vec![reversed])],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg)[1],
            "--lua-desync=fake:repeats=6:tcp_md5:blob=b"
        );
    }

    #[test]
    fn s7_4_percent_and_hash_at_the_start_of_a_value_and_colons_inside_are_escaped() {
        assert_eq!(escape_arg("%x"), "\\%x");
        assert_eq!(escape_arg("#x"), "\\#x");
        assert_eq!(escape_arg("a%b#c"), "a%b#c");
        assert_eq!(escape_arg("C:\\x"), "C\\:\\x");
        assert_eq!(escape_arg("a:b:c"), "a\\:b\\:c");
        let step = desync("hostfakesplit", vec![text("f.hostfakesplit.host", "a:b")]);
        let cfg = Config {
            profiles: vec![profile("p", vec![], vec![step])],
            ..Config::default()
        };
        assert_eq!(lines_of(&cfg)[1], "--lua-desync=hostfakesplit:host=a\\:b");
    }

    #[test]
    fn s7_4_a_raw_step_is_written_unchanged() {
        let cfg = Config {
            profiles: vec![profile(
                "p",
                vec![],
                vec![Step::Raw("--future-option=1".into())],
            )],
            ..Config::default()
        };
        assert_eq!(lines_of(&cfg)[1], "--future-option=1");
    }

    #[test]
    fn s7_5_golden_scenarios_compile_to_the_stored_files_byte_for_byte() {
        for (name, stored, cfg) in testkit::scenarios() {
            let out = compile_with(defs(), &cfg, &paths());
            assert!(out.issues.is_empty(), "{name}: {:?}", out.issues);
            assert_eq!(file_text(&out.lines), stored, "{name}");
            assert!(out.files.is_empty(), "{name}");
        }
    }

    #[test]
    fn s7_5_the_empty_configuration_compiles_to_an_empty_file() {
        let out = compile_with(defs(), &Config::default(), &paths());
        assert!(out.lines.is_empty());
        assert_eq!(file_text(&out.lines), "");
    }

    #[test]
    fn s7_5_relative_paths_get_the_install_folder_and_absolute_ones_stay() {
        assert_eq!(expand_path("C:\\z", "lists/a.txt"), "C:\\z\\lists\\a.txt");
        assert_eq!(expand_path("C:\\z\\", "a.txt"), "C:\\z\\a.txt");
        assert_eq!(expand_path("C:\\z", "D:\\a.txt"), "D:\\a.txt");
        assert_eq!(expand_path("C:\\z", "\\\\srv\\a.txt"), "\\\\srv\\a.txt");
        assert_eq!(expand_path("C:\\z", "/etc/a.txt"), "/etc/a.txt");
        assert_eq!(expand_path("C:\\z", ""), "");
        let cfg = Config {
            lua_init: vec!["@lua/lib.lua".into(), "@D:\\x.lua".into(), "text".into()],
            blobs: vec![
                "a:@f.bin".into(),
                "b:+4@f.bin".into(),
                "c:0x00".into(),
                "d:@E:\\f.bin".into(),
                "novalue".into(),
            ],
            profiles: vec![profile(
                "p",
                vec![text("l.hostlist", "lists\\h.txt")],
                vec![],
            )],
            ..Config::default()
        };
        assert_eq!(
            lines_of(&cfg),
            [
                "--lua-init=@C:\\zapret2\\lua\\lib.lua",
                "--lua-init=@D:\\x.lua",
                "--lua-init=text",
                "--blob=a:@C:\\zapret2\\f.bin",
                "--blob=b:+4@C:\\zapret2\\f.bin",
                "--blob=c:0x00",
                "--blob=d:@E:\\f.bin",
                "--blob=novalue",
                "--name=p",
                "--hostlist=C:\\zapret2\\lists\\h.txt"
            ]
        );
    }

    #[test]
    fn s7_5_compile_reports_the_issues_of_validate_config() {
        let cfg = Config {
            profiles: vec![profile("bad name", vec![], vec![])],
            ..Config::default()
        };
        let out = compile_with(defs(), &cfg, &paths());
        assert!(out.issues.iter().any(|i| i.code == ErrorCode::BadName));
    }

    #[test]
    fn s7_5_the_public_function_uses_the_real_catalog() {
        let out = compile_windows(&Config::default(), &paths());
        assert!(out.lines.is_empty() && out.files.is_empty() && out.issues.is_empty());
    }
}
