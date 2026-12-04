//! The settings catalog of Appendix B (section 4.1). Data only. Rows arrive with slices 6 to 15.

mod automation;
mod capture;
mod global;
mod lists;
mod methods;
mod profile;
mod router;
#[cfg(test)]
pub(crate) mod spec_defs;
mod texts;

#[cfg(test)]
pub(crate) use texts::GLOSSARY;
pub use texts::{error_text, SCRIPT};

use crate::i18n::Lang;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text {
    pub ru: &'static str,
    pub en: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Basic,
    Advanced,
    Expert,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Risk {
    Safe,
    Careful,
    Dangerous,
}

/// Where the setting exists. A setting can exist in both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Where {
    pub windows: bool,
    pub router: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Global,
    Profile,
    InProfile,
    Function,
    Router,
    Blockcheck,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Process,
    Logging,
    Engine,
    Profiles,
    Filters,
    Ranges,
    Capture,
    Network,
    Lists,
    AutoList,
    Cache,
    Server,
    Methods,
    Fooling,
    Packet,
    Fragmentation,
    Automation,
    Router,
    RouterLists,
    RouterFirewall,
    Blockcheck,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Flag,
    Bool01,
    Int { min: i64, max: i64 },
    Text { max: usize },
    Path { must_exist: bool },
    Choice(&'static [&'static str]),
    ChoiceList(&'static [&'static str]),
    PortList,
    IcmpList,
    IpProtoList,
    Counter,
    Markers,
    Marker,
    Hex,
    Ident,
    DomainList,
    IpList,
    BlobSpec,
    Timeouts,
    AutoTtl,
    IfIndex,
    Action,
    Raw,
}

pub struct Def {
    pub id: &'static str,
    pub flag: Option<&'static str>,
    pub var: Option<&'static str>,
    pub scope: Scope,
    pub group: Group,
    pub kind: Kind,
    pub default: Option<&'static str>,
    pub level: Level,
    pub risk: Risk,
    pub on: Where,
    pub title: Text,
    pub plain: Text,
    pub synonyms: &'static [&'static str],
    pub requires: &'static [&'static str],
    pub conflicts: &'static [&'static str],
    pub manual: &'static str,
}

pub fn all() -> &'static [Def] {
    &[]
}

pub fn get(id: &str) -> Option<&'static Def> {
    get_in(all(), id)
}

pub fn by_flag(flag: &str) -> Option<&'static Def> {
    by_flag_in(all(), flag)
}

pub fn by_var(var: &str) -> Option<&'static Def> {
    by_var_in(all(), var)
}

pub fn search(query: &str, lang: Lang, max: Level) -> Vec<&'static Def> {
    search_in(all(), query, lang, max)
}

fn get_in<'a>(defs: &'a [Def], id: &str) -> Option<&'a Def> {
    defs.iter().find(|d| d.id == id)
}

fn by_flag_in<'a>(defs: &'a [Def], flag: &str) -> Option<&'a Def> {
    defs.iter().find(|d| d.flag == Some(flag))
}

fn by_var_in<'a>(defs: &'a [Def], var: &str) -> Option<&'a Def> {
    defs.iter().find(|d| d.var == Some(var))
}

/// Settings at or below `max` that match every word of the query, in catalog order. A word
/// matches the title in `lang`, a synonym, the option name with or without its dashes, the
/// router variable, or the id. An empty query matches all.
pub(crate) fn search_in<'a>(defs: &'a [Def], query: &str, lang: Lang, max: Level) -> Vec<&'a Def> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.trim_start_matches('-').to_lowercase())
        .collect();
    defs.iter()
        .filter(|d| d.level <= max)
        .filter(|d| {
            let title = match lang {
                Lang::Ru => d.title.ru,
                Lang::En => d.title.en,
            };
            let fields: Vec<String> = std::iter::once(title)
                .chain(d.synonyms.iter().copied())
                .chain([d.id])
                .chain(d.flag.map(|f| f.trim_start_matches('-')))
                .chain(d.var)
                .map(str::to_lowercase)
                .collect();
            words
                .iter()
                .all(|w| fields.iter().any(|f| f.contains(w.as_str())))
        })
        .collect()
}

/// The keys of the glossary, in lower case.
pub fn glossary_keys() -> impl Iterator<Item = &'static str> {
    texts::GLOSSARY.iter().map(|(k, _)| *k)
}

/// A short explanation of a technical word (`glossary.<term>`), in both languages.
/// The term is matched ignoring case; a space and an underscore are the same.
pub fn glossary(term: &str) -> Option<Text> {
    let key = term.trim().to_lowercase().replace('_', " ");
    texts::GLOSSARY
        .iter()
        .find(|(t, _)| *t == key)
        .map(|(_, text)| *text)
}

#[cfg(test)]
const BOTH: Where = Where {
    windows: true,
    router: true,
};

#[cfg(test)]
pub(crate) fn def(
    id: &'static str,
    flag: Option<&'static str>,
    var: Option<&'static str>,
    level: Level,
    title: Text,
) -> Def {
    Def {
        id,
        flag,
        var,
        scope: Scope::Global,
        group: Group::Process,
        kind: Kind::Flag,
        default: None,
        level,
        risk: Risk::Safe,
        on: BOTH,
        title,
        plain: Text {
            ru: "Пояснение.",
            en: "A note.",
        },
        synonyms: &["dbg"],
        requires: &[],
        conflicts: &[],
        manual: "",
    }
}

#[cfg(test)]
/// Two rows for tests of the catalog API and of validation.
pub(crate) fn sample_defs() -> Vec<Def> {
    vec![
        def(
            "g.debug",
            Some("--debug"),
            None,
            Level::Basic,
            Text {
                ru: "Отладка",
                en: "Debug log",
            },
        ),
        def(
            "o.mode",
            None,
            Some("MODE"),
            Level::Expert,
            Text {
                ru: "Режим",
                en: "Mode",
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_unknown_id_flag_and_variable_give_none() {
        assert!(get("nope").is_none());
        assert!(by_flag("--nope").is_none());
        assert!(by_var("NOPE").is_none());
        assert!(glossary("nope").is_none());
    }

    #[test]
    fn s0a_7_search_on_an_empty_catalog_is_empty() {
        assert!(search("", Lang::En, Level::Expert).is_empty());
        assert!(search("anything", Lang::Ru, Level::Basic).is_empty());
    }

    #[test]
    fn s0a_7_lookups_find_a_row_by_id_flag_and_variable() {
        let defs = sample_defs();
        assert_eq!(get_in(&defs, "g.debug").map(|d| d.id), Some("g.debug"));
        assert_eq!(by_flag_in(&defs, "--debug").map(|d| d.id), Some("g.debug"));
        assert_eq!(by_var_in(&defs, "MODE").map(|d| d.id), Some("o.mode"));
        assert!(get_in(&defs, "o.nope").is_none());
        assert!(by_flag_in(&defs, "--nope").is_none());
        assert!(by_var_in(&defs, "NOPE").is_none());
    }

    #[test]
    fn s0a_7_search_filters_by_level_language_and_synonym() {
        let defs = sample_defs();
        assert_eq!(search_in(&defs, "", Lang::En, Level::Expert).len(), 2);
        assert_eq!(search_in(&defs, "", Lang::En, Level::Basic).len(), 1);
        assert_eq!(search_in(&defs, "debug", Lang::En, Level::Basic).len(), 1);
        assert!(search_in(&defs, "log", Lang::Ru, Level::Basic).is_empty());
        assert_eq!(search_in(&defs, "log", Lang::En, Level::Basic).len(), 1);
        let prefix: String = defs[0].title.ru.chars().take(3).collect();
        assert_eq!(search_in(&defs, &prefix, Lang::Ru, Level::Basic).len(), 1);
        assert_eq!(search_in(&defs, " DBG ", Lang::Ru, Level::Basic).len(), 1);
        assert!(search_in(&defs, "zzz", Lang::En, Level::Expert).is_empty());
    }

    fn row(id: &'static str, flag: Option<&'static str>, level: Level, title: Text) -> Def {
        Def {
            synonyms: &["circumvent", "bypass"],
            ..def(id, flag, None, level, title)
        }
    }

    const EMPTY: &str = "";

    fn rows() -> Vec<Def> {
        vec![
            row(
                "g.alpha",
                Some("--alpha-one"),
                Level::Basic,
                Text {
                    ru: "Альфа настройка",
                    en: "Alpha setting",
                },
            ),
            row(
                "g.beta",
                Some("--beta"),
                Level::Advanced,
                Text {
                    ru: "Бета настройка",
                    en: "Beta setting",
                },
            ),
            Def {
                var: Some("MODE_FILTER"),
                synonyms: &[],
                ..row(
                    "o.mode_filter",
                    None,
                    Level::Expert,
                    Text {
                        ru: "Гамма фильтр",
                        en: "Gamma filter",
                    },
                )
            },
        ]
    }

    /// The `n`-th word of the Russian title of a row, so that no Russian letters sit in test code.
    fn ru_word(d: &[Def], row: usize, n: usize) -> String {
        d[row].title.ru.split(' ').nth(n).unwrap().to_lowercase()
    }

    fn ids(found: Vec<&Def>) -> Vec<&'static str> {
        found.into_iter().map(|d| d.id).collect()
    }

    #[test]
    fn s6_4_search_finds_by_title_words_in_both_languages() {
        let d = rows();
        assert_eq!(
            ids(search_in(&d, "alpha", Lang::En, Level::Expert)),
            ["g.alpha"]
        );
        assert_eq!(
            ids(search_in(&d, "SETTING", Lang::En, Level::Expert)),
            ["g.alpha", "g.beta"]
        );
        assert_eq!(
            ids(search_in(&d, &ru_word(&d, 0, 1), Lang::Ru, Level::Expert)),
            ["g.alpha", "g.beta"]
        );
        assert_eq!(
            ids(search_in(&d, &ru_word(&d, 1, 0), Lang::Ru, Level::Expert)),
            ["g.beta"]
        );
        assert!(search_in(&d, &ru_word(&d, 1, 0), Lang::En, Level::Expert).is_empty());
        assert_eq!(
            ids(search_in(&d, "setting alpha", Lang::En, Level::Expert)),
            ["g.alpha"]
        );
        assert!(search_in(&d, "alpha gamma", Lang::En, Level::Expert).is_empty());
    }

    #[test]
    fn s6_4_search_finds_by_synonym_option_name_variable_and_id() {
        let d = rows();
        assert_eq!(
            ids(search_in(&d, "bypass", Lang::Ru, Level::Expert)),
            ["g.alpha", "g.beta"]
        );
        assert_eq!(
            ids(search_in(&d, "--alpha-one", Lang::En, Level::Expert)),
            ["g.alpha"]
        );
        assert_eq!(
            ids(search_in(&d, "alpha-one", Lang::Ru, Level::Expert)),
            ["g.alpha"]
        );
        assert_eq!(
            ids(search_in(&d, "-beta", Lang::En, Level::Expert)),
            ["g.beta"]
        );
        assert_eq!(
            ids(search_in(&d, "mode_filter", Lang::En, Level::Expert)),
            ["o.mode_filter"]
        );
        assert_eq!(
            ids(search_in(&d, "MODE_FILTER", Lang::Ru, Level::Expert)),
            ["o.mode_filter"]
        );
        assert_eq!(
            ids(search_in(&d, "g.beta", Lang::En, Level::Expert)),
            ["g.beta"]
        );
        assert!(search_in(&d, "nothing-like-it", Lang::En, Level::Expert).is_empty());
    }

    #[test]
    fn s6_4_search_respects_the_level_and_an_empty_query_returns_the_level() {
        let d = rows();
        assert_eq!(ids(search_in(&d, "", Lang::En, Level::Basic)), ["g.alpha"]);
        assert_eq!(
            ids(search_in(&d, "  ", Lang::En, Level::Advanced)),
            ["g.alpha", "g.beta"]
        );
        assert_eq!(
            ids(search_in(&d, "", Lang::Ru, Level::Expert)),
            ["g.alpha", "g.beta", "o.mode_filter"]
        );
        assert!(search_in(&d, "beta", Lang::En, Level::Basic).is_empty());
        assert!(search_in(&d, "gamma", Lang::En, Level::Advanced).is_empty());
    }

    #[test]
    fn s6_4_search_order_is_the_catalog_order_every_time() {
        let d = rows();
        let first = ids(search_in(&d, "setting", Lang::En, Level::Expert));
        for _ in 0..3 {
            assert_eq!(
                ids(search_in(&d, "setting", Lang::En, Level::Expert)),
                first
            );
        }
        assert_eq!(first, ["g.alpha", "g.beta"]);
    }

    const GLOSSARY_TERMS: [&str; 30] = [
        "DPI",
        "SNI",
        "TLS",
        "TCP",
        "UDP",
        "QUIC",
        "TTL",
        "MSS",
        "IP",
        "IPv4",
        "IPv6",
        "port",
        "domain",
        "hostlist",
        "ipset",
        "payload",
        "profile",
        "flow",
        "window size",
        "checksum",
        "fragment",
        "SYN",
        "RST",
        "ACK",
        "WinDivert",
        "NFQUEUE",
        "blob",
        "Lua",
        "SSID",
        "NLM",
    ];

    #[test]
    fn s6_5_glossary_has_both_languages_for_every_listed_term() {
        for term in GLOSSARY_TERMS {
            let t = glossary(term).unwrap_or_else(|| panic!("missing {term}"));
            for text in [t.ru, t.en] {
                assert!(!text.is_empty(), "{term}");
                assert!(text.split_whitespace().count() <= 25, "{term}: {text}");
            }
            assert_ne!(t.ru, t.en, "{term}");
        }
    }

    #[test]
    fn s6_5_glossary_terms_are_those_of_section_6_and_nothing_else() {
        let spec =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tech.md")).unwrap();
        let line = spec
            .lines()
            .find(|l| l.starts_with("- Technical words ("))
            .expect("the glossary rule of section 6");
        let inside = &line[line.find('(').unwrap() + 1..line.find(')').unwrap()];
        let listed: Vec<String> = inside
            .split(", ")
            .map(|t| t.trim().to_lowercase())
            .collect();
        assert_eq!(listed.len(), GLOSSARY.len());
        for term in &listed {
            assert!(glossary(term).is_some(), "{term}");
        }
        assert!(GLOSSARY.iter().all(|(k, _)| listed.iter().any(|t| t == k)));
    }

    #[test]
    fn s6_5_glossary_ignores_case_and_spelling_of_a_space_and_gives_none_for_others() {
        assert_eq!(glossary("WINDOW SIZE"), glossary("window_size"));
        assert_eq!(glossary(" tls "), glossary("TLS"));
        assert!(glossary("window").is_none());
        assert!(glossary("").is_none());
        assert!(glossary("router").is_none());
    }

    fn sentences(text: &str) -> usize {
        let chars: Vec<char> = text.chars().collect();
        (0..chars.len())
            .filter(|&i| matches!(chars[i], '.' | '!' | '?') && chars.get(i + 1).is_none_or_space())
            .count()
    }

    trait NoneOrSpace {
        fn is_none_or_space(&self) -> bool;
    }

    impl NoneOrSpace for Option<&char> {
        fn is_none_or_space(&self) -> bool {
            self.map_or(true, |c| c.is_whitespace())
        }
    }

    /// Everything section 9 demands of the catalog; returns one message per violation.
    fn problems(defs: &[Def]) -> Vec<String> {
        let mut out = Vec::new();
        for (i, d) in defs.iter().enumerate() {
            let others = &defs[..i];
            if others.iter().any(|o| o.id == d.id) {
                out.push(format!("{}: duplicate id", d.id));
            }
            if d.flag.is_some() && others.iter().any(|o| o.flag == d.flag) {
                out.push(format!("{}: duplicate flag", d.id));
            }
            if d.var.is_some() && others.iter().any(|o| o.var == d.var) {
                out.push(format!("{}: duplicate variable", d.id));
            }
            for r in d.requires.iter().chain(d.conflicts) {
                if get_in(defs, r).is_none() {
                    out.push(format!("{}: unknown relation {r}", d.id));
                }
            }
            for (lang, title, plain) in [
                ("ru", d.title.ru, d.plain.ru),
                ("en", d.title.en, d.plain.en),
            ] {
                if title.is_empty() || plain.is_empty() {
                    out.push(format!("{}: empty {lang} text", d.id));
                }
                if title.chars().count() > 40 {
                    out.push(format!("{}: {lang} title too long", d.id));
                }
                if sentences(plain) != 1 || !plain.ends_with(['.', '!', '?']) {
                    out.push(format!("{}: {lang} plain is not one sentence", d.id));
                }
                if plain.split_whitespace().count() > 25 {
                    out.push(format!("{}: {lang} plain over 25 words", d.id));
                }
            }
            if let Some(def) = d.default {
                let fine = match d.kind {
                    Kind::Choice(c) => c.contains(&def),
                    _ => crate::model::validate(d, def).is_ok(),
                };
                if !fine {
                    out.push(format!("{}: default {def} is not valid", d.id));
                }
            }
        }
        out
    }

    #[test]
    fn s6_6_the_whole_catalog_satisfies_the_invariants() {
        assert_eq!(problems(all()), Vec::<String>::new());
    }

    #[test]
    fn s6_6_the_invariants_catch_each_kind_of_broken_row() {
        assert!(problems(&[good()]).is_empty());
        let check = |bad: Def, needle: &str| {
            let found = problems(&[good(), bad]);
            assert!(
                found.iter().any(|m| m.contains(needle)),
                "{needle}: {found:?}"
            );
        };
        check(good(), "duplicate id");
        check(
            Def {
                id: "g.b",
                ..good()
            },
            "duplicate flag",
        );
        let with_var = Def {
            var: Some("V"),
            ..good()
        };
        let found = problems(&[
            with_var,
            Def {
                id: "g.b",
                flag: None,
                var: Some("V"),
                ..good()
            },
        ]);
        assert!(found.iter().any(|m| m.contains("duplicate variable")));
        check(
            Def {
                id: "g.b",
                flag: None,
                requires: &["nope"],
                ..good()
            },
            "unknown relation",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                conflicts: &["nope"],
                ..good()
            },
            "unknown relation",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                title: Text { ru: EMPTY, en: "A" },
                ..good()
            },
            "empty ru",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                plain: Text {
                    ru: "Ok.",
                    en: EMPTY,
                },
                ..good()
            },
            "empty en",
        );
        let long = "x".repeat(41);
        let long: &'static str = Box::leak(long.into_boxed_str());
        check(
            Def {
                id: "g.b",
                flag: None,
                title: Text { ru: "А", en: long },
                ..good()
            },
            "title too long",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                plain: Text {
                    ru: "Ok",
                    en: "A note.",
                },
                ..good()
            },
            "not one sentence",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                plain: Text {
                    ru: "One. Two.",
                    en: "A note.",
                },
                ..good()
            },
            "not one sentence",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                plain: Text {
                    ru: "Ok.",
                    en: "One. Two.",
                },
                ..good()
            },
            "not one sentence",
        );
        let wordy: &'static str = Box::leak(format!("{}.", "w ".repeat(26)).into_boxed_str());
        check(
            Def {
                id: "g.b",
                flag: None,
                plain: Text {
                    ru: "Ok.",
                    en: wordy,
                },
                ..good()
            },
            "over 25 words",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                kind: Kind::Choice(&["a", "b"]),
                default: Some("c"),
                ..good()
            },
            "default c",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                kind: Kind::Int { min: 0, max: 5 },
                default: Some("9"),
                ..good()
            },
            "default 9",
        );
        check(
            Def {
                id: "g.b",
                flag: None,
                kind: Kind::PortList,
                default: Some("0"),
                ..good()
            },
            "default 0",
        );
        let ok_defaults = [
            Def {
                id: "g.c",
                flag: None,
                kind: Kind::Choice(&["a", "b"]),
                default: Some("a"),
                ..good()
            },
            Def {
                id: "g.d",
                flag: None,
                kind: Kind::Int { min: 0, max: 5 },
                default: Some("5"),
                ..good()
            },
            Def {
                id: "g.e",
                flag: None,
                kind: Kind::Counter,
                default: Some("d10"),
                ..good()
            },
        ];
        assert!(problems(&ok_defaults).is_empty());
    }

    fn good() -> Def {
        row("g.a", Some("--a"), Level::Basic, Text { ru: "А", en: "A" })
    }
}
