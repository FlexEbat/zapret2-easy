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
    all().iter().find(|d| d.id == id)
}

pub fn by_flag(flag: &str) -> Option<&'static Def> {
    all().iter().find(|d| d.flag == Some(flag))
}

pub fn by_var(var: &str) -> Option<&'static Def> {
    all().iter().find(|d| d.var == Some(var))
}

pub fn search(query: &str, lang: Lang, max: Level) -> Vec<&'static Def> {
    let q = query.trim().to_lowercase();
    all()
        .iter()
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
}
