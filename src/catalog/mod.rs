//! The settings catalog of Appendix B (section 4.1). Data only. Rows arrive with slices 6 to 15.

mod automation;
mod capture;
mod global;
mod lists;
mod methods;
mod profile;
mod router;
mod texts;

pub use texts::SCRIPT;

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

/// Settings at or below `max` whose title or synonyms hold the query; an empty query matches all.
fn search_in<'a>(defs: &'a [Def], query: &str, lang: Lang, max: Level) -> Vec<&'a Def> {
    let q = query.trim().to_lowercase();
    defs.iter()
        .filter(|d| d.level <= max)
        .filter(|d| {
            let title = match lang {
                Lang::Ru => d.title.ru,
                Lang::En => d.title.en,
            };
            q.is_empty()
                || title.to_lowercase().contains(&q)
                || d.synonyms.iter().any(|s| s.contains(q.as_str()))
        })
        .collect()
}

pub fn glossary(_term: &str) -> Option<Text> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Where = Where {
        windows: true,
        router: true,
    };

    fn def(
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

    fn sample() -> Vec<Def> {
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
        let defs = sample();
        assert_eq!(get_in(&defs, "g.debug").map(|d| d.id), Some("g.debug"));
        assert_eq!(by_flag_in(&defs, "--debug").map(|d| d.id), Some("g.debug"));
        assert_eq!(by_var_in(&defs, "MODE").map(|d| d.id), Some("o.mode"));
        assert!(get_in(&defs, "o.nope").is_none());
        assert!(by_flag_in(&defs, "--nope").is_none());
        assert!(by_var_in(&defs, "NOPE").is_none());
    }

    #[test]
    fn s0a_7_search_filters_by_level_language_and_synonym() {
        let defs = sample();
        assert_eq!(search_in(&defs, "", Lang::En, Level::Expert).len(), 2);
        assert_eq!(search_in(&defs, "", Lang::En, Level::Basic).len(), 1);
        assert_eq!(search_in(&defs, "debug", Lang::En, Level::Basic).len(), 1);
        assert!(search_in(&defs, "debug", Lang::Ru, Level::Basic).is_empty());
        let prefix: String = defs[0].title.ru.chars().take(3).collect();
        assert_eq!(search_in(&defs, &prefix, Lang::Ru, Level::Basic).len(), 1);
        assert_eq!(search_in(&defs, " DBG ", Lang::Ru, Level::Basic).len(), 1);
        assert!(search_in(&defs, "zzz", Lang::En, Level::Expert).is_empty());
    }
}
