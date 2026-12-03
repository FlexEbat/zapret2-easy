//! Validation of values and configurations (section 8). Pure functions.

use super::{compile_win, grammar, Call, Config, Entry, Profile, Step, Target, Value};
use crate::catalog::{self, Def, Kind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorCode {
    Required,
    TooLong,
    NotInteger,
    OutOfRange,
    BadPort,
    BadIcmp,
    BadIpProto,
    BadCounter,
    BadMarker,
    BadHex,
    BadIdent,
    BadBlob,
    BadDomain,
    BadAddress,
    BadPath,
    BadChoice,
    BadTimeouts,
    BadAutoTtl,
    BadName,
    DuplicateName,
    UnknownId,
    UnknownTemplate,
    TemplateCycle,
    MissingRequired,
    Conflict,
    NotForTarget,
    ControlCharacter,
    ContainsSpace,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Issue {
    pub id: String,
    pub profile: Option<String>,
    pub code: ErrorCode,
    pub detail: String,
}

/// Checks one raw value against the catalog entry, in the fixed order of section 8:
/// control characters, spaces, required, length, then the grammar of the kind.
pub fn validate(def: &Def, raw: &str) -> Result<Value, ErrorCode> {
    check_text(raw)?;
    let s = raw.trim();
    if matches!(def.kind, Kind::Flag | Kind::Action) {
        return Ok(Value::Flag(true));
    }
    if s.is_empty() {
        return Err(ErrorCode::Required);
    }
    if s.chars().count() > char_limit(&def.kind) {
        return Err(ErrorCode::TooLong);
    }
    let text = |v: String| Ok(Value::Text(v));
    match def.kind {
        Kind::Flag | Kind::Action => Ok(Value::Flag(true)),
        Kind::Bool01 => match s {
            "0" => Ok(Value::Int(0)),
            "1" => Ok(Value::Int(1)),
            _ => Err(ErrorCode::BadChoice),
        },
        Kind::Int { min, max } => Ok(Value::Int(grammar::parse_int(s, min, max)?)),
        Kind::Text { .. } | Kind::Raw => text(s.to_string()),
        Kind::Path { .. } => {
            grammar::check_path(s)?;
            text(s.to_string())
        }
        Kind::Choice(choices) => {
            if choices.contains(&s) {
                text(s.to_string())
            } else {
                Err(ErrorCode::BadChoice)
            }
        }
        Kind::ChoiceList(choices) => {
            let items = split_list(s)?;
            let mut seen: Vec<&str> = Vec::new();
            for item in &items {
                if !choices.contains(&item.as_str()) || seen.contains(&item.as_str()) {
                    return Err(ErrorCode::BadChoice);
                }
                seen.push(item);
            }
            Ok(Value::List(items))
        }
        Kind::PortList => text(grammar::format_ports(&grammar::parse_ports(s)?)),
        Kind::IcmpList => {
            grammar::check_icmp(s)?;
            text(s.to_string())
        }
        Kind::IpProtoList => {
            grammar::check_ipproto(s)?;
            text(s.to_string())
        }
        Kind::Counter => text(grammar::format_counter(&grammar::parse_counter(s)?)),
        Kind::Marker => text(grammar::format_marker(&grammar::parse_marker(s)?)),
        Kind::Markers => text(grammar::format_markers(&grammar::parse_markers(s)?)),
        Kind::Hex => {
            grammar::check_hex(s)?;
            text(s.to_string())
        }
        Kind::Ident => {
            grammar::check_ident(s)?;
            text(s.to_string())
        }
        Kind::DomainList => {
            let items = grammar::parse_domains(s)?;
            if items.is_empty() {
                return Err(ErrorCode::Required);
            }
            list_within(items, MAX_DOMAINS)
        }
        Kind::IpList => list_within(grammar::parse_ips(s)?, MAX_ITEMS),
        Kind::BlobSpec => {
            grammar::check_blob(s)?;
            text(s.to_string())
        }
        Kind::Timeouts => {
            grammar::check_timeouts(s)?;
            text(s.to_string())
        }
        Kind::AutoTtl => {
            grammar::check_autottl(s)?;
            text(s.to_string())
        }
        Kind::IfIndex => {
            grammar::check_ifindex(s)?;
            text(s.to_string())
        }
    }
}

const MAX_ITEMS: usize = 1000;
const MAX_DOMAINS: usize = 5000;

/// The longest value of a kind in code points (rule 4 of section 8). Grammars with a limit of
/// their own (identifiers, domains, hex) get room above it, so that they report their own error.
fn char_limit(kind: &Kind) -> usize {
    match *kind {
        Kind::Text { max } => max,
        Kind::Raw | Kind::Path { .. } => 1024,
        Kind::Hex => 8192,
        Kind::DomainList => MAX_DOMAINS * 254,
        Kind::BlobSpec => 1200,
        Kind::ChoiceList(_)
        | Kind::PortList
        | Kind::IcmpList
        | Kind::IpProtoList
        | Kind::Markers
        | Kind::IpList => 65536,
        _ => 256,
    }
}

fn list_within(items: Vec<String>, max: usize) -> Result<Value, ErrorCode> {
    if items.len() > max {
        Err(ErrorCode::TooLong)
    } else {
        Ok(Value::List(items))
    }
}

/// Splits a comma list into trimmed items, at most 1000.
fn split_list(s: &str) -> Result<Vec<String>, ErrorCode> {
    let items: Vec<String> = s.split(',').map(|i| i.trim().to_string()).collect();
    if items.len() > MAX_ITEMS {
        return Err(ErrorCode::TooLong);
    }
    Ok(items)
}

/// Rules 1 and 2 of section 8, shared by every kind and by the install folder check.
pub fn check_text(raw: &str) -> Result<(), ErrorCode> {
    if raw
        .chars()
        .any(|c| (c < '\u{20}' && c != '\t') || c == '\u{7f}')
    {
        return Err(ErrorCode::ControlCharacter);
    }
    if raw.trim().contains(' ') {
        return Err(ErrorCode::ContainsSpace);
    }
    Ok(())
}

/// Install folder rule of slice 0A: no spaces, no control characters, not empty.
pub fn check_install_dir(raw: &str) -> Result<(), ErrorCode> {
    check_text(raw)?;
    if raw.trim().is_empty() {
        return Err(ErrorCode::Required);
    }
    Ok(())
}

pub fn validate_config(cfg: &Config, target: Target) -> Vec<Issue> {
    validate_config_with(catalog::all(), cfg, target)
}

const MAX_PROFILES: usize = 100;
const MAX_TEMPLATES: usize = 50;
const MAX_STEPS: usize = 200;

/// `validate_config` against an explicit list of definitions.
pub(crate) fn validate_config_with(defs: &[Def], cfg: &Config, target: Target) -> Vec<Issue> {
    let mut found = Found {
        defs,
        target,
        issues: Vec::new(),
    };
    found.entries(&cfg.globals, None, true);
    found.entries(&cfg.router, None, false);
    found.entries(&cfg.blockcheck, None, false);
    if cfg.profiles.len() > MAX_PROFILES {
        found.add("p.new", None, ErrorCode::TooLong, "profiles");
    }
    if cfg.templates.len() > MAX_TEMPLATES {
        found.add("p.template", None, ErrorCode::TooLong, "templates");
    }
    for p in cfg.templates.iter().chain(&cfg.profiles) {
        found.profile(p);
    }
    found.names(cfg);
    found.templates(cfg);
    found.issues
}

struct Found<'a> {
    defs: &'a [Def],
    target: Target,
    issues: Vec<Issue>,
}

impl Found<'_> {
    fn add(&mut self, id: &str, profile: Option<&str>, code: ErrorCode, detail: &str) {
        self.issues.push(Issue {
            id: id.to_string(),
            profile: profile.map(str::to_string),
            code,
            detail: detail.to_string(),
        });
    }

    /// Checks a group of settings that live side by side: the ids, the target, the values and
    /// the `requires` and `conflicts` between them.
    fn entries(&mut self, entries: &[Entry], profile: Option<&str>, per_target: bool) {
        for e in entries {
            let Some(def) = self.defs.iter().find(|d| d.id == e.id) else {
                self.add(&e.id, profile, ErrorCode::UnknownId, &e.id);
                continue;
            };
            let missing_here = match self.target {
                Target::Windows => !def.on.windows,
                Target::Router => !def.on.router,
            };
            if per_target && missing_here {
                self.add(&e.id, profile, ErrorCode::NotForTarget, &e.id);
            }
            if let Err(code) = check_value(def, &e.value) {
                self.add(&e.id, profile, code, &compile_win::value_text(&e.value));
            }
            for need in def.requires {
                if !entries.iter().any(|o| o.id == *need) {
                    self.add(&e.id, profile, ErrorCode::MissingRequired, need);
                }
            }
            for other in def.conflicts {
                let both = entries.iter().any(|o| o.id == *other);
                // A conflict declared on both sides is reported once.
                let declared_back = self
                    .defs
                    .iter()
                    .any(|d| d.id == *other && d.conflicts.contains(&def.id));
                if both && !(declared_back && *other < def.id) {
                    self.add(&e.id, profile, ErrorCode::Conflict, other);
                }
            }
        }
    }

    fn profile(&mut self, p: &Profile) {
        let name = Some(p.name.as_str());
        self.entries(&p.filters, name, true);
        if p.steps.len() > MAX_STEPS {
            self.add("f.desync", name, ErrorCode::TooLong, "steps");
        }
        for step in &p.steps {
            if let Step::Desync(call) = step {
                self.call(call, name);
            }
        }
    }

    fn call(&mut self, call: &Call, profile: Option<&str>) {
        let method = format!("f.{}", call.func);
        if !self.defs.iter().any(|d| d.id == method) {
            self.add(&method, profile, ErrorCode::UnknownId, &call.func);
        }
        let own = format!("{method}.");
        let fits =
            |id: &str| id.starts_with(&own) || id.starts_with("s.") || id.starts_with("f.inst.");
        for a in &call.args {
            if !fits(&a.id) {
                self.add(&a.id, profile, ErrorCode::UnknownId, &call.func);
            }
        }
        // The method itself counts as set, because its arguments require it.
        let mut args = Vec::new();
        if self.defs.iter().any(|d| d.id == method) {
            args.push(Entry {
                id: method,
                value: Value::Flag(true),
            });
        }
        args.extend(call.args.iter().filter(|a| fits(&a.id)).cloned());
        self.entries(&args, profile, true);
    }

    fn names(&mut self, cfg: &Config) {
        let mut seen: Vec<&str> = Vec::new();
        for (p, template) in cfg
            .templates
            .iter()
            .map(|p| (p, true))
            .chain(cfg.profiles.iter().map(|p| (p, false)))
        {
            let n = p.name.as_str();
            let well_formed = n.chars().count() <= 40
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && !(template && n.is_empty());
            if !well_formed {
                self.add("p.name", Some(n), ErrorCode::BadName, n);
            } else if !n.is_empty() && seen.contains(&n) {
                self.add("p.name", Some(n), ErrorCode::DuplicateName, n);
            }
            seen.push(n);
        }
    }

    fn templates(&mut self, cfg: &Config) {
        let find = |name: &str| cfg.templates.iter().find(|t| t.name == name);
        for p in cfg.templates.iter().chain(&cfg.profiles) {
            for import in &p.imports {
                if find(import).is_none() {
                    self.add(
                        "p.import",
                        Some(&p.name),
                        ErrorCode::UnknownTemplate,
                        import,
                    );
                }
            }
        }
        for t in &cfg.templates {
            if reaches(cfg, &t.imports, &t.name) {
                self.add("p.import", Some(&t.name), ErrorCode::TemplateCycle, &t.name);
            }
        }
        for p in cfg.templates.iter().chain(&cfg.profiles) {
            if !has_auto(p) {
                continue;
            }
            let conflicting = reachable(cfg, &p.imports)
                .into_iter()
                .find(|t| has_auto(t) && t.name != p.name);
            if let Some(t) = conflicting {
                self.add(
                    "l.hostlist_auto",
                    Some(&p.name),
                    ErrorCode::Conflict,
                    &t.name,
                );
            }
        }
    }
}

fn has_auto(p: &Profile) -> bool {
    p.filters.iter().any(|e| e.id == "l.hostlist_auto")
}

/// The templates reached from `names` through imports, each once.
fn reachable<'a>(cfg: &'a Config, names: &[String]) -> Vec<&'a Profile> {
    let mut out: Vec<&Profile> = Vec::new();
    let mut todo: Vec<&str> = names.iter().map(String::as_str).collect();
    while let Some(name) = todo.pop() {
        let Some(t) = cfg.templates.iter().find(|t| t.name == name) else {
            continue;
        };
        if out.iter().any(|o| std::ptr::eq(*o, t)) {
            continue;
        }
        out.push(t);
        todo.extend(t.imports.iter().map(String::as_str));
    }
    out
}

/// Whether the template `target` can be reached from `names`.
fn reaches(cfg: &Config, names: &[String], target: &str) -> bool {
    reachable(cfg, names).iter().any(|t| t.name == target)
}

/// Checks a stored value against its entry as if it had been typed.
fn check_value(def: &Def, value: &Value) -> Result<(), ErrorCode> {
    match (def.kind, value) {
        (Kind::Flag, Value::Flag(true)) => Ok(()),
        // A function argument may be written without its value.
        (_, Value::Flag(true)) if def.flag.is_none() && def.var.is_none() => Ok(()),
        (Kind::Flag, _) | (_, Value::Flag(_)) => Err(ErrorCode::BadChoice),
        (Kind::Action, _) => Ok(()),
        _ => validate(def, &compile_win::value_text(value)).map(|_| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_11_install_folder_with_a_space_is_rejected() {
        assert_eq!(
            check_install_dir("C:\\Program Files\\zapret2"),
            Err(ErrorCode::ContainsSpace)
        );
        assert_eq!(
            check_install_dir("C:\\my zapret"),
            Err(ErrorCode::ContainsSpace)
        );
    }

    #[test]
    fn s0a_11_install_folder_without_a_space_is_accepted() {
        assert_eq!(check_install_dir("C:\\zapret2"), Ok(()));
        assert_eq!(check_install_dir("D:\\tools\\z2"), Ok(()));
    }

    #[test]
    fn s0a_11_install_folder_rejects_empty_and_control_characters() {
        assert_eq!(check_install_dir(""), Err(ErrorCode::Required));
        assert_eq!(
            check_install_dir("C:\\z\u{7}2"),
            Err(ErrorCode::ControlCharacter)
        );
        assert_eq!(
            check_install_dir("C:\\z\n2"),
            Err(ErrorCode::ControlCharacter)
        );
        assert_eq!(
            check_install_dir("C:\\z\u{7f}"),
            Err(ErrorCode::ControlCharacter)
        );
    }

    #[test]
    fn s0a_11_a_tab_is_not_a_control_character_but_a_space_is_checked_after_it() {
        assert_eq!(check_text("a\tb"), Ok(()));
        assert_eq!(check_text("a b"), Err(ErrorCode::ContainsSpace));
    }

    #[test]
    fn s0a_11_validate_applies_the_shared_text_rules_and_trims() {
        let d = of(Kind::Text { max: 20 });
        assert_eq!(validate(&d, "  value "), Ok(Value::Text("value".into())));
        assert_eq!(validate(&d, "a b"), Err(ErrorCode::ContainsSpace));
        assert_eq!(validate(&d, "a\u{1}b"), Err(ErrorCode::ControlCharacter));
    }

    use crate::catalog::{def, Kind, Level, Text};

    fn of(kind: Kind) -> Def {
        let title = Text { ru: "Р", en: "T" };
        Def {
            kind,
            ..def("x.y", None, None, Level::Basic, title)
        }
    }

    const CHOICES: &[&str] = &["off", "console", "file"];

    fn all_kinds() -> Vec<Kind> {
        vec![
            Kind::Bool01,
            Kind::Int { min: -5, max: 100 },
            Kind::Text { max: 10 },
            Kind::Path { must_exist: false },
            Kind::Choice(CHOICES),
            Kind::ChoiceList(CHOICES),
            Kind::PortList,
            Kind::IcmpList,
            Kind::IpProtoList,
            Kind::Counter,
            Kind::Markers,
            Kind::Marker,
            Kind::Hex,
            Kind::Ident,
            Kind::DomainList,
            Kind::IpList,
            Kind::BlobSpec,
            Kind::Timeouts,
            Kind::AutoTtl,
            Kind::IfIndex,
            Kind::Raw,
        ]
    }

    /// (kind, accepted inputs, rejected inputs with the error code)
    type Case = (Kind, Vec<&'static str>, Vec<(&'static str, ErrorCode)>);

    fn cases() -> Vec<Case> {
        use ErrorCode::*;
        vec![
            (
                Kind::Bool01,
                vec!["0", "1"],
                vec![("2", BadChoice), ("01", BadChoice), ("on", BadChoice)],
            ),
            (
                Kind::Int { min: -5, max: 100 },
                vec!["0", "100", "-5", "7"],
                vec![
                    ("-0", NotInteger),
                    ("007", NotInteger),
                    ("+3", NotInteger),
                    ("1.5", NotInteger),
                    ("٣", NotInteger),
                    ("101", OutOfRange),
                    ("-6", OutOfRange),
                    ("99999999999999999999", OutOfRange),
                    ("abc", NotInteger),
                ],
            ),
            (
                Kind::Int { min: 0, max: 65535 },
                vec!["0", "65535"],
                vec![("65536", OutOfRange), ("-1", NotInteger)],
            ),
            (
                Kind::Text { max: 10 },
                vec!["a", "ab,cd"],
                vec![("12345678901", TooLong)],
            ),
            (
                Kind::Path { must_exist: true },
                vec!["C:\\z\\a.txt", "lists/a.txt"],
                vec![("a\"b", BadPath), ("a|b", BadPath)],
            ),
            (
                Kind::Choice(CHOICES),
                vec!["off", "file"],
                vec![("Off", BadChoice), ("syslog", BadChoice)],
            ),
            (
                Kind::ChoiceList(CHOICES),
                vec!["off", "off,file", "console,off"],
                vec![
                    ("off,off", BadChoice),
                    ("off,x", BadChoice),
                    ("off,", BadChoice),
                ],
            ),
            (
                Kind::PortList,
                vec!["80", "80,443", "1-65535", "~80", "*", "443,500-1000"],
                vec![
                    ("0", BadPort),
                    ("65536", BadPort),
                    ("90-80", BadPort),
                    ("a", BadPort),
                    ("80,", BadPort),
                ],
            ),
            (
                Kind::IcmpList,
                vec!["*", "3", "3:4", "0:255"],
                vec![("256", BadIcmp), ("3:", BadIcmp), ("a", BadIcmp)],
            ),
            (
                Kind::IpProtoList,
                vec!["*", "6", "6,17"],
                vec![("256", BadIpProto), ("tcp", BadIpProto)],
            ),
            (
                Kind::Counter,
                vec!["a", "x", "n3", "d1-d10", "-d10", "s1<d3", "n5-"],
                vec![
                    ("d10-d1", BadCounter),
                    ("q1", BadCounter),
                    ("-", BadCounter),
                ],
            ),
            (
                Kind::Marker,
                vec!["1", "-1", "host", "midsld+2", "sld-1"],
                vec![
                    ("hostx", BadMarker),
                    ("host+", BadMarker),
                    ("+1", BadMarker),
                ],
            ),
            (
                Kind::Markers,
                vec!["1,host", "2,2"],
                vec![("1,,2", BadMarker), ("1,zz", BadMarker)],
            ),
            (
                Kind::Hex,
                vec!["0x00", "0xdeadBEEF"],
                vec![
                    ("0x", BadHex),
                    ("0x0", BadHex),
                    ("0xzz", BadHex),
                    ("00", BadHex),
                ],
            ),
            (
                Kind::Ident,
                vec!["a", "_x1", "my_blob"],
                vec![
                    ("1a", BadIdent),
                    ("a-b", BadIdent),
                    ("end", BadIdent),
                    ("nil", BadIdent),
                    ("é", BadIdent),
                ],
            ),
            (
                Kind::DomainList,
                vec![
                    "example.com",
                    "^a.b.ru,!c.org",
                    "Example.COM",
                    ".com",
                    "a.com#note",
                ],
                vec![
                    ("-a.com", BadDomain),
                    ("a-.com", BadDomain),
                    ("localhost", BadDomain),
                    ("a_b.com", BadDomain),
                    ("\u{43f}\u{440}.\u{440}\u{444}", BadDomain),
                ],
            ),
            (
                Kind::IpList,
                vec![
                    "1.2.3.4",
                    "10.0.0.0/8",
                    "::1",
                    "2001:db8::/32",
                    "1.1.1.1,8.8.8.8",
                ],
                vec![
                    ("1.2.3", BadAddress),
                    ("1.2.3.4/33", BadAddress),
                    ("::1/129", BadAddress),
                    ("1.2.3.4/", BadAddress),
                    ("1.2.3.4/08", BadAddress),
                    ("x", BadAddress),
                ],
            ),
            (
                Kind::BlobSpec,
                vec!["a:0x00", "a:@f.bin", "a:+4@f.bin"],
                vec![
                    ("a", BadBlob),
                    ("1:0x00", BadBlob),
                    ("a:0x0", BadBlob),
                    ("a:+x@f", BadBlob),
                    ("a:+4", BadBlob),
                    ("a:@", BadBlob),
                ],
            ),
            (
                Kind::Timeouts,
                vec!["1:2:3", "0:0:0:86400"],
                vec![
                    ("1:2", BadTimeouts),
                    ("1:2:3:4:5", BadTimeouts),
                    ("1:2:86401", BadTimeouts),
                    ("a:b:c", BadTimeouts),
                ],
            ),
            (
                Kind::AutoTtl,
                vec!["-1,3-20", "0,1-1", "255,1-255"],
                vec![
                    ("1,3", BadAutoTtl),
                    ("256,1-2", BadAutoTtl),
                    ("1,0-5", BadAutoTtl),
                    ("1,9-3", BadAutoTtl),
                ],
            ),
            (
                Kind::IfIndex,
                vec!["1", "12.3", "123456"],
                vec![
                    ("1234567", NotInteger),
                    ("1.2.3", NotInteger),
                    ("a", NotInteger),
                    (".1", NotInteger),
                ],
            ),
            (Kind::Raw, vec!["anything,goes"], vec![]),
        ]
    }

    #[test]
    fn s6_1_every_kind_accepts_and_rejects_its_examples() {
        for (kind, good, bad) in cases() {
            let d = of(kind);
            for g in good {
                assert!(validate(&d, g).is_ok(), "{kind:?} should accept {g:?}");
            }
            for (b, code) in bad {
                assert_eq!(validate(&d, b), Err(code), "{kind:?} input {b:?}");
            }
        }
    }

    #[test]
    fn s6_1_flag_and_action_take_no_value() {
        assert_eq!(validate(&of(Kind::Flag), ""), Ok(Value::Flag(true)));
        assert_eq!(validate(&of(Kind::Action), ""), Ok(Value::Flag(true)));
    }

    #[test]
    fn s6_1_values_come_back_in_their_stored_form() {
        assert_eq!(validate(&of(Kind::Bool01), "0"), Ok(Value::Int(0)));
        assert_eq!(
            validate(&of(Kind::Int { min: 0, max: 9 }), " 7 "),
            Ok(Value::Int(7))
        );
        assert_eq!(
            validate(&of(Kind::Choice(CHOICES)), "off"),
            Ok(Value::Text("off".into()))
        );
        assert_eq!(
            validate(&of(Kind::ChoiceList(CHOICES)), "off,file"),
            Ok(Value::List(vec!["off".into(), "file".into()]))
        );
        assert_eq!(
            validate(&of(Kind::Markers), "2,host,2"),
            Ok(Value::Text("2,host".into()))
        );
        assert_eq!(
            validate(&of(Kind::DomainList), "^A.com,b.org#x,,"),
            Ok(Value::List(vec!["^a.com".into(), "b.org".into()]))
        );
        assert_eq!(
            validate(&of(Kind::PortList), "80,~1-5"),
            Ok(Value::Text("80,~1-5".into()))
        );
        assert_eq!(
            validate(&of(Kind::Counter), "d1-d10"),
            Ok(Value::Text("d1-d10".into()))
        );
        assert_eq!(
            validate(&of(Kind::Marker), "host+2"),
            Ok(Value::Text("host+2".into()))
        );
        assert_eq!(
            validate(&of(Kind::Text { max: 5 }), " ab "),
            Ok(Value::Text("ab".into()))
        );
        assert_eq!(
            validate(&of(Kind::IpList), "1.2.3.4/8"),
            Ok(Value::List(vec!["1.2.3.4/8".into()]))
        );
    }

    #[test]
    fn s6_1_a_valid_result_validates_again_to_the_same_value() {
        for (kind, good, _) in cases() {
            let d = of(kind);
            for g in good {
                let first = validate(&d, g).unwrap();
                let again = match &first {
                    Value::List(items) => items.join(","),
                    Value::Text(t) => t.clone(),
                    Value::Int(n) => n.to_string(),
                    Value::Flag(_) => String::new(),
                };
                assert_eq!(validate(&d, &again), Ok(first), "{kind:?} {g:?}");
            }
        }
    }

    #[test]
    fn s6_1_domain_and_list_limits() {
        let long_label = format!("{}.com", "a".repeat(64));
        assert_eq!(
            validate(&of(Kind::DomainList), &long_label),
            Err(ErrorCode::BadDomain)
        );
        let ok_label = format!("{}.com", "a".repeat(63));
        assert!(validate(&of(Kind::DomainList), &ok_label).is_ok());
        let too_long_name = format!("{0}.{0}.{0}.{0}.com", "a".repeat(63));
        assert_eq!(
            validate(&of(Kind::DomainList), &too_long_name),
            Err(ErrorCode::BadDomain)
        );
        assert_eq!(
            validate(&of(Kind::DomainList), "^^a.com"),
            Err(ErrorCode::BadDomain)
        );
        assert_eq!(
            validate(&of(Kind::DomainList), "^!!a.com"),
            Err(ErrorCode::BadDomain)
        );
        assert_eq!(
            validate(&of(Kind::DomainList), "#only,a comment"),
            Err(ErrorCode::ContainsSpace)
        );
        assert_eq!(
            validate(&of(Kind::DomainList), "#only"),
            Err(ErrorCode::Required)
        );
        let many: Vec<String> = (0..5001).map(|i| format!("a{i}.com")).collect();
        assert_eq!(
            validate(&of(Kind::DomainList), &many.join(",")),
            Err(ErrorCode::TooLong)
        );
        let five_thousand: Vec<String> = (0..5000).map(|i| format!("a{i}.com")).collect();
        assert!(validate(&of(Kind::DomainList), &five_thousand.join(",")).is_ok());
        let ips: Vec<String> = (0..1001)
            .map(|i| format!("10.0.{}.{}", i / 250, i % 250))
            .collect();
        assert_eq!(
            validate(&of(Kind::IpList), &ips.join(",")),
            Err(ErrorCode::TooLong)
        );
        let choices: Vec<&str> = vec!["off"; 1001];
        assert_eq!(
            validate(&of(Kind::ChoiceList(CHOICES)), &choices.join(",")),
            Err(ErrorCode::TooLong)
        );
    }

    #[test]
    fn s6_1_identifier_and_hex_length_limits() {
        assert!(validate(&of(Kind::Ident), &"a".repeat(64)).is_ok());
        assert_eq!(
            validate(&of(Kind::Ident), &"a".repeat(65)),
            Err(ErrorCode::BadIdent)
        );
        let hex = |n: usize| format!("0x{}", "ab".repeat(n));
        assert!(validate(&of(Kind::Hex), &hex(2048)).is_ok());
        assert_eq!(validate(&of(Kind::Hex), &hex(2049)), Err(ErrorCode::BadHex));
    }

    #[test]
    fn s6_1_every_lua_reserved_word_is_rejected_as_an_identifier() {
        let words = "and break do else elseif end false for function goto if in local nil not or repeat return then true until while";
        for w in words.split(' ') {
            assert_eq!(
                validate(&of(Kind::Ident), w),
                Err(ErrorCode::BadIdent),
                "{w}"
            );
            assert!(validate(&of(Kind::Ident), &format!("{w}_")).is_ok());
        }
    }

    #[test]
    fn s6_1_numbers_use_ascii_digits_only() {
        let port = of(Kind::PortList);
        assert_eq!(validate(&port, "８０"), Err(ErrorCode::BadPort));
        assert_eq!(
            validate(&of(Kind::IfIndex), "１"),
            Err(ErrorCode::NotInteger)
        );
        assert_eq!(
            validate(&of(Kind::Timeouts), "１:2:3"),
            Err(ErrorCode::BadTimeouts)
        );
    }

    #[test]
    fn s6_2_the_first_failing_rule_decides() {
        // control character beats a space, a space beats an empty or grammar error
        let d = of(Kind::Int { min: 0, max: 5 });
        assert_eq!(validate(&d, "a b\u{1}"), Err(ErrorCode::ControlCharacter));
        assert_eq!(validate(&d, "a b"), Err(ErrorCode::ContainsSpace));
        assert_eq!(validate(&d, "   "), Err(ErrorCode::Required));
        assert_eq!(validate(&d, ""), Err(ErrorCode::Required));
        // too long beats the grammar
        let t = of(Kind::Text { max: 3 });
        assert_eq!(validate(&t, "abcd"), Err(ErrorCode::TooLong));
        let long_int = "9".repeat(300);
        assert_eq!(validate(&d, &long_int), Err(ErrorCode::TooLong));
        assert_eq!(validate(&d, "9"), Err(ErrorCode::OutOfRange));
        // an unknown choice that also contains a space is a space error first
        assert_eq!(
            validate(&of(Kind::Choice(CHOICES)), "of f"),
            Err(ErrorCode::ContainsSpace)
        );
    }

    #[test]
    fn s6_3_length_counts_code_points_not_bytes() {
        let name = of(Kind::Text { max: 40 });
        let emoji = |n: usize| "😀".repeat(n);
        assert!(validate(&name, &emoji(40)).is_ok());
        assert_eq!(validate(&name, &emoji(41)), Err(ErrorCode::TooLong));
        let raw = of(Kind::Raw);
        assert!(validate(&raw, &emoji(1024)).is_ok());
        assert_eq!(validate(&raw, &emoji(1025)), Err(ErrorCode::TooLong));
        let path = of(Kind::Path { must_exist: false });
        assert!(validate(&path, &"é".repeat(1024)).is_ok());
        assert_eq!(validate(&path, &"é".repeat(1025)), Err(ErrorCode::TooLong));
    }

    #[test]
    fn s6_8_control_characters_and_spaces_are_rejected_for_every_kind() {
        let mut kinds = all_kinds();
        kinds.push(Kind::Flag);
        kinds.push(Kind::Action);
        for kind in kinds {
            let d = of(kind);
            for c in ['\u{0}', '\u{1}', '\n', '\r', '\u{1f}', '\u{7f}'] {
                assert_eq!(
                    validate(&d, &format!("1{c}1")),
                    Err(ErrorCode::ControlCharacter),
                    "{kind:?} {c:?}"
                );
            }
            assert_eq!(
                validate(&d, "1 1"),
                Err(ErrorCode::ContainsSpace),
                "{kind:?}"
            );
        }
        // a tab is allowed by the first rule and then fails the grammar of a strict kind
        assert_eq!(
            validate(&of(Kind::Int { min: 0, max: 9 }), "1\t1"),
            Err(ErrorCode::NotInteger)
        );
    }

    #[test]
    fn s6_8_edge_spaces_are_trimmed_before_the_grammar() {
        assert_eq!(
            validate(&of(Kind::Int { min: 0, max: 9 }), "  5  "),
            Ok(Value::Int(5))
        );
    }

    #[test]
    fn s6_6_validate_never_panics_on_odd_input() {
        let odd = [
            "",
            "\u{0}",
            "~",
            "-",
            ",",
            ",,",
            "::",
            "0x",
            ":",
            "@",
            "+",
            "a:",
            "/",
            "1/1",
            "..",
            "é",
            "😀,😀",
            "-9223372036854775808",
        ];
        for kind in all_kinds() {
            let d = of(kind);
            for s in odd {
                let _ = validate(&d, s);
            }
        }
    }

    #[test]
    fn s0a_7_validate_config_reports_nothing_until_slice_6() {
        assert!(validate_config(&Config::default(), Target::Windows).is_empty());
        assert!(validate_config(&Config::default(), Target::Router).is_empty());
    }

    use crate::model::testkit::{defs, desync, flag, int, payload, profile, template, text};

    fn check(cfg: &Config, target: Target) -> Vec<(String, ErrorCode)> {
        validate_config_with(defs(), cfg, target)
            .into_iter()
            .map(|i| (i.id, i.code))
            .collect()
    }

    fn with_globals(globals: Vec<Entry>) -> Config {
        Config {
            globals,
            ..Config::default()
        }
    }

    fn with_profiles(profiles: Vec<Profile>) -> Config {
        Config {
            profiles,
            ..Config::default()
        }
    }

    #[test]
    fn s7_9_a_setting_without_what_it_requires_is_reported_with_both_names() {
        let p = profile("p", vec![text("l.hostlist_auto_fail_time", "60")], vec![]);
        let found = validate_config_with(defs(), &with_profiles(vec![p]), Target::Windows);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, ErrorCode::MissingRequired);
        assert_eq!(found[0].id, "l.hostlist_auto_fail_time");
        assert_eq!(found[0].detail, "l.hostlist_auto");
        assert_eq!(found[0].profile.as_deref(), Some("p"));
    }

    #[test]
    fn s7_9_a_required_setting_that_is_present_clears_the_report() {
        let filters = vec![
            text("l.hostlist_auto", "C:\\a.txt"),
            int("l.hostlist_auto_fail_time", 60),
        ];
        let p = profile("p", filters, vec![]);
        assert!(check(&with_profiles(vec![p]), Target::Windows).is_empty());
    }

    #[test]
    fn s7_9_global_settings_are_checked_against_each_other_too() {
        let cfg = with_globals(vec![text("w.wf_raw", "outbound")]);
        assert!(check(&cfg, Target::Windows).is_empty());
        let found = check(
            &with_globals(vec![
                text("w.wf_raw", "outbound"),
                text("w.wf_tcp_out", "80"),
            ]),
            Target::Windows,
        );
        assert_eq!(found, [("w.wf_raw".to_string(), ErrorCode::Conflict)]);
    }

    #[test]
    fn s7_9_a_conflict_declared_on_both_sides_is_reported_once() {
        let both = [
            Def {
                conflicts: &["b"],
                ..crate::catalog::def(
                    "a",
                    Some("--a"),
                    None,
                    crate::catalog::Level::Basic,
                    crate::catalog::Text { ru: "r", en: "e" },
                )
            },
            Def {
                conflicts: &["a"],
                ..crate::catalog::def(
                    "b",
                    Some("--b"),
                    None,
                    crate::catalog::Level::Basic,
                    crate::catalog::Text { ru: "r", en: "e" },
                )
            },
        ];
        let cfg = with_globals(vec![flag("a"), flag("b")]);
        let found = validate_config_with(&both, &cfg, Target::Windows);
        assert_eq!(
            found
                .iter()
                .filter(|i| i.code == ErrorCode::Conflict)
                .count(),
            1
        );
    }

    #[test]
    fn s7_9_a_setting_that_does_not_exist_for_the_target_is_reported() {
        let cfg = with_globals(vec![text("w.wf_tcp_out", "80")]);
        assert_eq!(
            check(&cfg, Target::Router),
            [("w.wf_tcp_out".to_string(), ErrorCode::NotForTarget)]
        );
        assert!(check(&cfg, Target::Windows).is_empty());
        let router_only =
            with_profiles(vec![profile("p", vec![text("p.filter_mark", "1")], vec![])]);
        assert_eq!(
            check(&router_only, Target::Windows),
            [("p.filter_mark".to_string(), ErrorCode::NotForTarget)]
        );
        assert!(check(&router_only, Target::Router).is_empty());
    }

    #[test]
    fn s7_9_importing_a_missing_template_is_reported() {
        let mut p = profile("p", vec![], vec![]);
        p.imports = vec!["ghost".into()];
        let found = validate_config_with(defs(), &with_profiles(vec![p]), Target::Windows);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].code, found[0].detail.as_str()),
            (ErrorCode::UnknownTemplate, "ghost")
        );
    }

    #[test]
    fn s7_9_a_template_that_imports_itself_directly_or_through_others_is_reported() {
        let direct = Config {
            templates: vec![template("a", &["a"], vec![], vec![])],
            ..Config::default()
        };
        assert_eq!(
            check(&direct, Target::Windows),
            [("p.import".to_string(), ErrorCode::TemplateCycle)]
        );
        let ring = Config {
            templates: vec![
                template("a", &["b"], vec![], vec![]),
                template("b", &["c"], vec![], vec![]),
                template("c", &["a"], vec![], vec![]),
                template("d", &["a"], vec![], vec![]),
            ],
            ..Config::default()
        };
        let cycles = check(&ring, Target::Windows);
        assert_eq!(cycles.len(), 3);
        assert!(cycles.iter().all(|(_, c)| *c == ErrorCode::TemplateCycle));
        let chain = Config {
            templates: vec![
                template("a", &["b"], vec![], vec![]),
                template("b", &[], vec![], vec![]),
            ],
            ..Config::default()
        };
        assert!(check(&chain, Target::Windows).is_empty());
    }

    #[test]
    fn s7_9_an_automatic_list_on_a_template_and_on_a_profile_that_imports_it_conflicts() {
        let auto = |f: &str| vec![text("l.hostlist_auto", f)];
        let mut p = profile("p", auto("C:\\p.txt"), vec![]);
        p.imports = vec!["t".into()];
        let t = template("t", &[], auto("C:\\t.txt"), vec![]);
        let cfg = Config {
            templates: vec![t],
            profiles: vec![p.clone()],
            ..Config::default()
        };
        assert_eq!(
            check(&cfg, Target::Windows),
            [("l.hostlist_auto".to_string(), ErrorCode::Conflict)]
        );
        p.filters.clear();
        let fine = Config {
            templates: vec![template("t", &[], auto("C:\\t.txt"), vec![])],
            profiles: vec![p],
            ..Config::default()
        };
        assert!(check(&fine, Target::Windows).is_empty());
        let via_other = Config {
            templates: vec![
                template("t", &[], auto("C:\\t.txt"), vec![]),
                template("u", &["t"], auto("C:\\u.txt"), vec![]),
            ],
            ..Config::default()
        };
        assert_eq!(check(&via_other, Target::Windows).len(), 1);
    }

    #[test]
    fn s7_9_an_argument_of_the_wrong_function_is_an_unknown_id() {
        let wrong = desync("multisplit", vec![text("f.fake.blob", "x")]);
        let found = check(
            &with_profiles(vec![profile("p", vec![], vec![wrong])]),
            Target::Windows,
        );
        assert_eq!(found, [("f.fake.blob".to_string(), ErrorCode::UnknownId)]);
        let right = desync(
            "fake",
            vec![
                text("f.fake.blob", "x"),
                flag("s.fooling.tcp_md5"),
                int("f.inst.strategy", 1),
            ],
        );
        assert!(check(
            &with_profiles(vec![profile("p", vec![], vec![right])]),
            Target::Windows
        )
        .is_empty());
    }

    #[test]
    fn s7_9_an_unknown_function_and_an_unknown_setting_are_unknown_ids() {
        let step = desync("nosuchfunc", vec![]);
        let found = check(
            &with_profiles(vec![profile("p", vec![], vec![step])]),
            Target::Windows,
        );
        assert_eq!(found, [("f.nosuchfunc".to_string(), ErrorCode::UnknownId)]);
        let unknown = with_globals(vec![text("g.no_such", "1")]);
        assert_eq!(
            check(&unknown, Target::Windows),
            [("g.no_such".to_string(), ErrorCode::UnknownId)]
        );
        let router = Config {
            router: vec![text("o.no_such", "1")],
            ..Config::default()
        };
        assert_eq!(
            check(&router, Target::Router),
            [("o.no_such".to_string(), ErrorCode::UnknownId)]
        );
    }

    #[test]
    fn s7_9_a_stored_value_is_checked_like_a_typed_one() {
        let bad = with_globals(vec![text("g.debug", "nowhere")]);
        assert_eq!(
            check(&bad, Target::Windows),
            [("g.debug".to_string(), ErrorCode::BadChoice)]
        );
        let flag_id = defs()
            .iter()
            .find(|d| matches!(d.kind, Kind::Flag) && d.flag.is_some())
            .map(|d| d.id)
            .unwrap();
        let flag_off = with_globals(vec![Entry {
            id: flag_id.into(),
            value: Value::Flag(false),
        }]);
        assert_eq!(
            check(&flag_off, Target::Windows),
            [(flag_id.to_string(), ErrorCode::BadChoice)]
        );
        assert!(check(&with_globals(vec![flag(flag_id)]), Target::Windows).is_empty());
        let off = with_profiles(vec![profile(
            "p",
            vec![Entry {
                id: "p.filter_tcp".into(),
                value: Value::Flag(true),
            }],
            vec![],
        )]);
        assert_eq!(
            check(&off, Target::Windows),
            [("p.filter_tcp".to_string(), ErrorCode::BadChoice)]
        );
    }

    #[test]
    fn s7_9_profile_names_are_checked() {
        let names = |n: &[&str]| {
            check(
                &with_profiles(n.iter().map(|n| profile(n, vec![], vec![])).collect()),
                Target::Windows,
            )
        };
        assert!(names(&["a", "B_2", "c-3", ""]).is_empty());
        assert_eq!(
            names(&["a b"]),
            [("p.name".to_string(), ErrorCode::BadName)]
        );
        assert_eq!(names(&["é"]), [("p.name".to_string(), ErrorCode::BadName)]);
        assert!(names(&[&"a".repeat(40)]).is_empty());
        assert_eq!(
            names(&[&"a".repeat(41)]),
            [("p.name".to_string(), ErrorCode::BadName)]
        );
        assert_eq!(
            names(&["a", "a"]),
            [("p.name".to_string(), ErrorCode::DuplicateName)]
        );
        let t = Config {
            templates: vec![template("a", &[], vec![], vec![])],
            profiles: vec![profile("a", vec![], vec![])],
            ..Config::default()
        };
        assert_eq!(
            check(&t, Target::Windows),
            [("p.name".to_string(), ErrorCode::DuplicateName)]
        );
        let unnamed_template = Config {
            templates: vec![template("", &[], vec![], vec![])],
            ..Config::default()
        };
        assert_eq!(
            check(&unnamed_template, Target::Windows),
            [("p.name".to_string(), ErrorCode::BadName)]
        );
    }

    #[test]
    fn s7_9_the_limits_of_a_configuration_are_enforced() {
        let many = |n: usize| {
            (0..n)
                .map(|i| profile(&format!("p{i}"), vec![], vec![]))
                .collect::<Vec<_>>()
        };
        assert!(check(&with_profiles(many(100)), Target::Windows).is_empty());
        assert_eq!(
            check(&with_profiles(many(101)), Target::Windows),
            [("p.new".to_string(), ErrorCode::TooLong)]
        );
        let templates = |n: usize| Config {
            templates: (0..n)
                .map(|i| template(&format!("t{i}"), &[], vec![], vec![]))
                .collect(),
            ..Config::default()
        };
        assert!(check(&templates(50), Target::Windows).is_empty());
        assert_eq!(
            check(&templates(51), Target::Windows),
            [("p.template".to_string(), ErrorCode::TooLong)]
        );
        let steps = |n: usize| vec![payload(&["all"]); n];
        assert!(check(
            &with_profiles(vec![profile("p", vec![], steps(200))]),
            Target::Windows
        )
        .is_empty());
        assert_eq!(
            check(
                &with_profiles(vec![profile("p", vec![], steps(201))]),
                Target::Windows
            ),
            [("f.desync".to_string(), ErrorCode::TooLong)]
        );
    }

    #[test]
    fn s7_9_a_valid_golden_configuration_has_no_issues_for_windows() {
        for (name, _, cfg) in crate::model::testkit::scenarios() {
            assert!(check(&cfg, Target::Windows).is_empty(), "{name}");
        }
    }

    #[test]
    fn s7_9_the_public_function_uses_the_real_catalog() {
        let cfg = with_globals(vec![text("g.debug", "console")]);
        assert_eq!(validate_config(&cfg, Target::Windows).len(), 1);
    }
}
