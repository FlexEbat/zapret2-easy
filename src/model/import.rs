//! winws2 configuration text to Config (section 5), the inverse of `compile_windows`.

use super::compile_win::arg_name;
use super::validate::{validate, ErrorCode, Issue};
use super::{grammar, Call, Config, Entry, Profile, Step, Value};
use crate::catalog::{self, Def, Kind};

pub struct Imported {
    pub cfg: Config,
    pub issues: Vec<Issue>,
}

pub fn import_conf(text: &str) -> Imported {
    import_with(catalog::all(), text)
}

/// Reads a strategy string such as `--payload=tls_client_hello --lua-desync=fake:...`.
pub fn import_args(args: &str) -> Vec<Step> {
    import_args_with(catalog::all(), args)
}

pub(crate) fn import_args_with(defs: &[Def], args: &str) -> Vec<Step> {
    let tokens: Vec<&str> = args.split_whitespace().collect();
    let mut steps = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let mut line = tokens[i].to_string();
        let takes_value =
            ["--payload", "--out-range", "--in-range", "--lua-desync"].contains(&line.as_str());
        if takes_value && i + 1 < tokens.len() && !tokens[i + 1].starts_with("--") {
            line = format!("{line}={}", tokens[i + 1]);
            i += 1;
        }
        steps.push(parse_step(defs, &line).unwrap_or(Step::Raw(line)));
        i += 1;
    }
    steps
}

pub(crate) fn import_with(defs: &[Def], text: &str) -> Imported {
    let mut run = Run {
        defs,
        cfg: Config::default(),
        issues: Vec::new(),
        current: None,
        template: false,
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('@') {
            // The engine would read another file here; the program keeps the line and says so.
            run.reject("", ErrorCode::UnknownId, line);
            continue;
        }
        run.line(line);
    }
    run.finish();
    Imported {
        cfg: run.cfg,
        issues: run.issues,
    }
}

struct Run<'a> {
    defs: &'a [Def],
    cfg: Config,
    issues: Vec<Issue>,
    current: Option<Profile>,
    template: bool,
}

fn blank() -> Profile {
    Profile {
        name: String::new(),
        skip: false,
        is_template: false,
        imports: Vec::new(),
        filters: Vec::new(),
        steps: Vec::new(),
    }
}

/// Splits `--name=value` and, as a courtesy, `--name value`.
fn split_option(line: &str) -> (&str, Option<&str>) {
    let eq = line.find('=');
    let sp = line.find(' ');
    match (eq, sp) {
        (Some(e), Some(s)) if e < s => (&line[..e], Some(&line[e + 1..])),
        (_, Some(s)) => (&line[..s], Some(line[s + 1..].trim())),
        (Some(e), None) => (&line[..e], Some(&line[e + 1..])),
        (None, None) => (line, None),
    }
}

impl Run<'_> {
    fn issue(&mut self, id: &str, code: ErrorCode, detail: &str) {
        let profile = self.current.as_ref().map(|p| p.name.clone());
        self.issues.push(Issue {
            id: id.to_string(),
            profile,
            code,
            detail: detail.to_string(),
        });
    }

    fn profile(&mut self) -> &mut Profile {
        self.current.get_or_insert_with(blank)
    }

    fn close(&mut self) {
        if let Some(mut p) = self.current.take() {
            p.is_template = self.template;
            if self.template {
                self.cfg.templates.push(p);
            } else {
                self.cfg.profiles.push(p);
            }
        }
        self.template = false;
    }

    fn finish(&mut self) {
        self.close();
    }

    /// A line the program does not understand stays where it was.
    fn keep(&mut self, line: &str) {
        match self.current.as_mut() {
            Some(p) => p.steps.push(Step::Raw(line.to_string())),
            None => self.cfg.unknown.push(line.to_string()),
        }
    }

    fn reject(&mut self, id: &str, code: ErrorCode, line: &str) {
        self.issue(id, code, line);
        self.keep(line);
    }

    fn line(&mut self, line: &str) {
        let (key, value) = split_option(line);
        match (key, value) {
            ("--new", name) => {
                self.close();
                let mut p = blank();
                p.name = name.unwrap_or("").to_string();
                self.current = Some(p);
            }
            ("--name", Some(v)) => self.profile().name = v.to_string(),
            ("--template", v) => {
                self.template = true;
                if let Some(v) = v {
                    self.profile().name = v.to_string();
                } else {
                    self.profile();
                }
            }
            ("--skip", None) => self.profile().skip = true,
            ("--import", Some(v)) => self.profile().imports.push(v.to_string()),
            ("--lua-init", Some(v)) => self.cfg.lua_init.push(v.to_string()),
            ("--blob", Some(v)) => self.cfg.blobs.push(v.to_string()),
            _ => match parse_step(self.defs, &format!("{key}={}", value.unwrap_or(""))) {
                Some(step) if value.is_some() => self.profile().steps.push(step),
                _ => self.entry(line, key, value),
            },
        }
    }

    fn entry(&mut self, line: &str, key: &str, value: Option<&str>) {
        let at = self.defs.iter().find(|d| {
            d.flag
                .is_some_and(|f| f.ends_with("=@") && line.starts_with(f))
        });
        let (def, value) = match at {
            Some(d) => (Some(d), Some(&line[d.flag.map_or(0, str::len)..])),
            None => (self.defs.iter().find(|d| d.flag == Some(key)), value),
        };
        let Some(def) = def else {
            return self.reject("", ErrorCode::UnknownId, line);
        };
        let parsed = match (def.kind, value) {
            (Kind::Action, _) => Err(ErrorCode::NotForTarget),
            (Kind::Flag, None) => Ok(Value::Flag(true)),
            (Kind::Flag, Some(_)) | (_, None) => Err(ErrorCode::BadChoice),
            (_, Some(v)) => validate(def, v),
        };
        let value = match parsed {
            Ok(v) => v,
            Err(code) => return self.reject(def.id, code, line),
        };
        let entry = Entry {
            id: def.id.to_string(),
            value,
        };
        match def.id.split('.').next() {
            Some("g" | "w") => self.cfg.globals.push(entry),
            Some("p" | "l") => self.profile().filters.push(entry),
            _ => self.reject(def.id, ErrorCode::UnknownId, line),
        }
    }
}

/// `--payload`, `--out-range`, `--in-range` and `--lua-desync` lines as steps.
fn parse_step(defs: &[Def], line: &str) -> Option<Step> {
    let (key, value) = line.split_once('=')?;
    match key {
        "--payload" => {
            let kinds: Vec<String> = value.split(',').map(|k| k.trim().to_string()).collect();
            let def = defs.iter().find(|d| d.id == "r.payload");
            let valid = !value.is_empty()
                && def.map_or(true, |d| matches!(validate(d, value), Ok(Value::List(_))));
            valid.then_some(Step::Payload(kinds))
        }
        "--out-range" => grammar::parse_counter(value)
            .ok()
            .map(|_| Step::OutRange(value.to_string())),
        "--in-range" => grammar::parse_counter(value)
            .ok()
            .map(|_| Step::InRange(value.to_string())),
        "--lua-desync" => parse_call(defs, value).map(Step::Desync),
        _ => None,
    }
}

/// Splits at colons that are not escaped.
fn split_unescaped(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&':') {
            part.push_str("\\:");
            chars.next();
        } else if c == ':' {
            parts.push(std::mem::take(&mut part));
        } else {
            part.push(c);
        }
    }
    parts.push(part);
    parts
}

/// The inverse of `escape_arg`.
fn unescape_arg(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars().peekable();
    let mut first = true;
    while let Some(c) = chars.next() {
        let next = chars.peek().copied();
        let escaped =
            c == '\\' && (next == Some(':') || (first && matches!(next, Some('%' | '#'))));
        if escaped {
            out.extend(chars.next());
        } else {
            out.push(c);
        }
        first = false;
    }
    out
}

pub(crate) fn find_arg<'a>(defs: &'a [Def], func: &str, name: &str) -> Option<&'a Def> {
    let own = format!("f.{func}.{name}");
    let shared = |prefix: &str| {
        defs.iter()
            .find(|d| d.id.starts_with(prefix) && arg_name(d.id) == name)
    };
    defs.iter()
        .find(|d| d.id == own)
        .or_else(|| shared("s."))
        .or_else(|| shared("f.inst."))
}

fn parse_call(defs: &[Def], text: &str) -> Option<Call> {
    let parts = split_unescaped(text);
    let func = parts.first()?.as_str();
    if func.is_empty() || !defs.iter().any(|d| d.id == format!("f.{func}")) {
        return None;
    }
    let mut args = Vec::new();
    for part in &parts[1..] {
        let (name, value) = match part.split_once('=') {
            Some((n, v)) => (n, Some(unescape_arg(v))),
            None => (part.as_str(), None),
        };
        let def = find_arg(defs, func, name)?;
        let parsed = match (def.kind, value) {
            // An argument written without a value, such as `tcp_md5`, uses the engine's default.
            (_, None) => Value::Flag(true),
            (Kind::Flag, Some(_)) => return None,
            (_, Some(v)) => validate(def, &v).ok()?,
        };
        args.push(Entry {
            id: def.id.to_string(),
            value: parsed,
        });
    }
    Some(Call {
        func: func.to_string(),
        args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_importing_nothing_gives_an_empty_configuration() {
        let imported = import_conf("");
        assert_eq!(imported.cfg, Config::default());
        assert!(imported.issues.is_empty());
        assert!(import_args("").is_empty());
    }

    use crate::model::compile_win::compile_with;
    use crate::model::testkit::{self, defs, desync, file_text, flag, paths, profile, text};

    fn read(text: &str) -> Imported {
        import_with(defs(), text)
    }

    #[test]
    fn s7_6_every_golden_file_reads_back_to_an_equal_configuration() {
        for (name, stored, cfg) in testkit::scenarios() {
            let imported = read(stored);
            assert!(imported.issues.is_empty(), "{name}: {:?}", imported.issues);
            assert_eq!(imported.cfg, cfg, "{name}");
        }
    }

    #[test]
    fn s7_6_compiling_what_was_imported_gives_the_normalised_input_back() {
        for (name, stored, _) in testkit::scenarios() {
            let imported = read(stored);
            let out = compile_with(defs(), &imported.cfg, &paths());
            assert_eq!(file_text(&out.lines), stored, "{name}");
        }
    }

    #[test]
    fn s7_6_an_unknown_line_inside_a_profile_becomes_a_raw_step_and_is_written_back() {
        let input = "--filter-tcp=443\n--future-option=1\n--payload=tls_client_hello\n";
        let imported = read(input);
        let steps = &imported.cfg.profiles[0].steps;
        assert_eq!(steps[0], Step::Raw("--future-option=1".into()));
        assert_eq!(imported.issues.len(), 1);
        let out = compile_with(defs(), &imported.cfg, &paths());
        assert_eq!(file_text(&out.lines), input);
    }

    #[test]
    fn s7_6_an_unknown_line_before_the_first_profile_goes_to_unknown_and_is_written_back() {
        let imported = read("--future-global\n--name=a\n");
        assert_eq!(imported.cfg.unknown, ["--future-global"]);
        assert_eq!(imported.cfg.profiles.len(), 1);
    }

    #[test]
    fn s7_6_blank_lines_and_comments_are_ignored() {
        let imported = read("\n  \n# a comment\n--name=a\n\n# more\n--filter-udp=443\n");
        assert!(imported.issues.is_empty());
        assert_eq!(imported.cfg.profiles[0].filters.len(), 1);
    }

    #[test]
    fn s7_6_a_leading_at_file_line_is_an_issue() {
        let imported = read("@config.txt\n--name=a\n");
        assert_eq!(imported.issues.len(), 1);
        assert_eq!(imported.issues[0].detail, "@config.txt");
        let later = read("--name=a\n@config.txt\n");
        assert_eq!(later.issues.len(), 1);
        assert!(read("--name=a\n").issues.is_empty());
    }

    #[test]
    fn s7_6_a_name_and_a_value_separated_by_a_space_is_read_as_name_equals_value() {
        let spaced = read("--filter-tcp 443\n--name a\n");
        let tight = read("--filter-tcp=443\n--name=a\n");
        assert_eq!(spaced.cfg, tight.cfg);
        assert!(spaced.issues.is_empty());
    }

    #[test]
    fn s7_6_a_value_that_fails_its_grammar_is_kept_as_a_raw_line_with_an_issue() {
        let imported = read("--filter-tcp=99999\n--name=a\n");
        assert_eq!(imported.issues.len(), 1);
        assert_eq!(imported.issues[0].code, ErrorCode::BadPort);
        assert_eq!(imported.issues[0].id, "p.filter_tcp");
        assert_eq!(imported.cfg.unknown, ["--filter-tcp=99999"]);
        let wrong_flag = read("--name=a\n--skip=1\n--daemon\n");
        assert_eq!(wrong_flag.issues.len(), 2);
    }

    #[test]
    fn s7_6_flags_actions_and_missing_values_are_refused_without_losing_the_line() {
        let imported = read("--name=a\n--dry-run\n--filter-tcp\n--debug=console\n");
        let steps = &imported.cfg.profiles[0].steps;
        assert_eq!(
            steps,
            &[
                Step::Raw("--dry-run".into()),
                Step::Raw("--filter-tcp".into())
            ]
        );
        assert_eq!(imported.cfg.globals, [text("g.debug", "console")]);
    }

    #[test]
    fn s7_6_templates_imports_names_and_skip_are_read_into_their_fields() {
        let imported = read("--template=t\n--new=n\n--import=t\n--skip\n");
        assert_eq!(imported.cfg.templates.len(), 1);
        assert!(imported.cfg.templates[0].is_template);
        let p = &imported.cfg.profiles[0];
        assert_eq!(
            (p.name.as_str(), p.skip, p.imports.as_slice()),
            ("n", true, &["t".to_string()][..])
        );
        let bare = read("--template\n--name=t\n");
        assert_eq!(bare.cfg.templates[0].name, "t");
    }

    #[test]
    fn s7_6_global_settings_after_a_profile_started_stay_global() {
        let imported = read("--name=a\n--debug=console\n--filter-udp=443\n");
        assert_eq!(imported.cfg.globals, [text("g.debug", "console")]);
        assert_eq!(imported.cfg.profiles[0].filters.len(), 1);
    }

    #[test]
    fn s7_6_the_option_with_an_at_sign_is_found_before_the_plain_option() {
        let imported = read("--debug=@C:\\log.txt\n--debug=file\n");
        assert_eq!(
            imported.cfg.globals,
            [text("g.debug_file", "C:\\log.txt"), text("g.debug", "file")]
        );
    }

    #[test]
    fn s7_6_lua_init_and_blob_lines_fill_their_lists() {
        let imported = read("--lua-init=@C:\\a.lua\n--blob=x:0x00\n--lua-init=@C:\\b.lua\n");
        assert_eq!(imported.cfg.lua_init, ["@C:\\a.lua", "@C:\\b.lua"]);
        assert_eq!(imported.cfg.blobs, ["x:0x00"]);
    }

    #[test]
    fn s7_6_a_desync_with_an_unknown_function_or_argument_stays_raw() {
        let imported = read("--name=a\n--lua-desync=nosuchfunc:x=1\n--lua-desync=fake:blob=b:nosucharg\n--lua-desync=fake:badsum=1\n");
        let steps = &imported.cfg.profiles[0].steps;
        assert!(steps.iter().all(|s| matches!(s, Step::Raw(_))), "{steps:?}");
        assert_eq!(steps.len(), 3);
    }

    #[test]
    fn s7_6_an_out_range_that_fails_its_grammar_stays_raw() {
        let imported = read("--name=a\n--out-range=zzz\n--in-range=d10-d1\n--payload=\n");
        assert_eq!(imported.cfg.profiles[0].steps.len(), 3);
        assert!(imported.cfg.profiles[0]
            .steps
            .iter()
            .all(|s| matches!(s, Step::Raw(_))));
    }

    #[test]
    fn s7_6_escaped_colons_and_leading_marks_are_read_back() {
        assert_eq!(split_unescaped("a:b\\:c:d"), ["a", "b\\:c", "d"]);
        assert_eq!(unescape_arg("b\\:c"), "b:c");
        assert_eq!(unescape_arg("\\%x"), "%x");
        assert_eq!(unescape_arg("\\#x"), "#x");
        assert_eq!(unescape_arg("a\\%x"), "a\\%x");
        assert_eq!(unescape_arg("C\\:\\x"), "C:\\x");
        let imported = read("--name=a\n--lua-desync=hostfakesplit:host=a\\:b\n");
        let want = desync("hostfakesplit", vec![text("f.hostfakesplit.host", "a:b")]);
        assert_eq!(imported.cfg.profiles[0].steps, [want]);
    }

    #[test]
    fn s7_6_an_argument_without_a_value_is_a_present_argument() {
        let imported = read("--name=a\n--lua-desync=fake:blob=x:tcp_md5\n");
        let want = desync(
            "fake",
            vec![text("f.fake.blob", "x"), flag("s.fooling.tcp_md5")],
        );
        assert_eq!(imported.cfg.profiles[0].steps, [want]);
    }

    #[test]
    fn s7_7_strategy_strings_of_v030_become_steps() {
        let steps = import_args_with(
            defs(),
            "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld",
        );
        assert_eq!(
            steps,
            [
                testkit::payload(&["tls_client_hello"]),
                desync(
                    "fake",
                    vec![
                        text("f.fake.blob", "fake_default_tls"),
                        flag("s.fooling.tcp_md5")
                    ]
                ),
                desync(
                    "multidisorder",
                    vec![text("f.multidisorder.pos", "1,midsld")]
                ),
            ]
        );
        let example = import_args_with(
            defs(),
            "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld",
        );
        assert_eq!(example.len(), 3);
    }

    #[test]
    fn s7_7_a_strategy_string_accepts_ranges_and_separate_values_and_keeps_the_unknown() {
        let steps = import_args_with(defs(), "--out-range -d10 --in-range=x --payload tls_client_hello --weird --lua-desync fake:blob=b");
        assert_eq!(steps[0], Step::OutRange("-d10".into()));
        assert_eq!(steps[1], Step::InRange("x".into()));
        assert_eq!(steps[2], testkit::payload(&["tls_client_hello"]));
        assert_eq!(steps[3], Step::Raw("--weird".into()));
        assert_eq!(steps[4], desync("fake", vec![text("f.fake.blob", "b")]));
        assert_eq!(steps.len(), 5);
    }

    #[test]
    fn s7_7_the_strategy_of_the_v030_fixture_reads_with_its_numeric_argument() {
        let steps = import_args_with(
            defs(),
            "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5:ip_ttl=4",
        );
        assert_eq!(
            steps[1],
            desync(
                "fake",
                vec![
                    text("f.fake.blob", "fake_default_tls"),
                    flag("s.fooling.tcp_md5"),
                    testkit::int("s.fooling.ip_ttl", 4)
                ]
            )
        );
        let _ = profile("x", vec![], vec![]);
    }

    #[test]
    fn s7_6_the_public_functions_use_the_real_catalog_and_keep_what_they_cannot_read() {
        let imported = import_conf("--lua-desync=fake:blob=b\n");
        assert_eq!(imported.cfg.profiles.len() + imported.cfg.unknown.len(), 1);
        assert_eq!(
            import_args("--lua-desync=fake:blob=b"),
            [Step::Raw("--lua-desync=fake:blob=b".into())]
        );
    }
}
