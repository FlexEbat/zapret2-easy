//! Validation of values and configurations (section 8). Pure functions.

use super::{grammar, Config, Target, Value};
use crate::catalog::{Def, Kind};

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

pub fn validate_config(_cfg: &Config, _target: Target) -> Vec<Issue> {
    Vec::new()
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
}
