//! Test support: the whole of Appendix B as a list of `Def`, built from `tech.md`.
//! The real catalog fills up in slices 9 to 15; until then the compiler and the importer are
//! tested against this list, which has the same ids, options and kinds as the final catalog.

#[path = "../../tests/helpers/spec.rs"]
mod spec;

use super::{Def, Group, Kind, Level, Risk, Scope, Text, Where};

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn leak_list(items: Vec<&'static str>) -> &'static [&'static str] {
    Box::leak(items.into_boxed_slice())
}

fn expand(list: &str, named: &[(String, Vec<String>)]) -> &'static [&'static str] {
    let mut items = Vec::new();
    for item in list.split(',') {
        match item.strip_prefix('@') {
            Some(name) => {
                let (_, values) = named
                    .iter()
                    .find(|(n, _)| n == name)
                    .unwrap_or_else(|| panic!("unknown named list {name}"));
                items.extend(values.iter().map(|v| leak(v)));
            }
            None => items.push(leak(item)),
        }
    }
    leak_list(items)
}

fn kind_of(text: &str, named: &[(String, Vec<String>)]) -> Kind {
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    match word {
        "flag" => Kind::Flag,
        "bool01" => Kind::Bool01,
        "int" => {
            let (lo, hi) = rest.split_once("..").expect("int MIN..MAX");
            Kind::Int {
                min: lo.parse().unwrap(),
                max: hi.parse().unwrap(),
            }
        }
        "text" => Kind::Text {
            max: rest.parse().unwrap(),
        },
        "path" => Kind::Path { must_exist: false },
        "choice" => Kind::Choice(expand(&rest.replace('/', ","), named)),
        "choices" => Kind::ChoiceList(expand(rest, named)),
        "ports" => Kind::PortList,
        "icmp" => Kind::IcmpList,
        "ipproto" => Kind::IpProtoList,
        "counter" => Kind::Counter,
        "markers" => Kind::Markers,
        "marker" => Kind::Marker,
        "hex" => Kind::Hex,
        "ident" => Kind::Ident,
        "domains" => Kind::DomainList,
        "ips" => Kind::IpList,
        "blob" => Kind::BlobSpec,
        "timeouts" => Kind::Timeouts,
        "autottl" => Kind::AutoTtl,
        "ifindex" => Kind::IfIndex,
        "action" => Kind::Action,
        "raw" => Kind::Raw,
        other => panic!("unknown kind {other}"),
    }
}

fn scope_of(id: &str) -> Scope {
    match id.split('.').next().unwrap() {
        "g" | "w" => Scope::Global,
        "p" | "l" => Scope::Profile,
        "r" => Scope::InProfile,
        "f" | "s" | "a" => Scope::Function,
        "o" => Scope::Router,
        _ => Scope::Blockcheck,
    }
}

fn level_of(s: &str) -> Level {
    match s {
        "Basic" => Level::Basic,
        "Advanced" => Level::Advanced,
        _ => Level::Expert,
    }
}

fn risk_of(s: &str) -> Risk {
    match s {
        "Safe" => Risk::Safe,
        "Careful" => Risk::Careful,
        _ => Risk::Dangerous,
    }
}

/// Every row of Appendix B, in the order of the appendix.
pub(crate) fn spec_defs() -> Vec<Def> {
    let tech = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tech.md")).unwrap();
    let named = spec::parse_named_lists(&tech).unwrap();
    let relations = spec::parse_relations(&tech).unwrap();
    spec::parse_rows(&tech)
        .unwrap()
        .iter()
        .map(|row| {
            let namespace = row.id.split('.').next().unwrap();
            let is_flag = row.option.starts_with("--");
            let is_var = matches!(namespace, "o" | "b");
            let pick = |conflict: bool| -> &'static [&'static str] {
                leak_list(
                    relations
                        .iter()
                        .filter(|r| r.id == row.id && r.conflict == conflict)
                        .map(|r| leak(&r.other))
                        .collect(),
                )
            };
            Def {
                id: leak(&row.id),
                flag: is_flag.then(|| leak(&row.option)),
                var: is_var.then(|| leak(&row.option)),
                scope: scope_of(&row.id),
                group: Group::Process,
                kind: kind_of(&row.kind, &named),
                default: (row.default != "-").then(|| leak(&row.default)),
                level: level_of(&row.level),
                risk: risk_of(&row.risk),
                on: Where {
                    windows: row.on.contains('W'),
                    router: row.on.contains('R'),
                },
                title: Text {
                    ru: leak(&row.title),
                    en: leak(&row.title),
                },
                plain: Text {
                    ru: leak(&row.plain),
                    en: leak(&row.plain),
                },
                synonyms: &[],
                requires: pick(false),
                conflicts: pick(true),
                manual: "",
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_defs_cover_every_row_with_unique_ids() {
        let defs = spec_defs();
        assert!(defs.len() > 300);
        let mut ids: Vec<&str> = defs.iter().map(|d| d.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), defs.len());
        let debug = defs.iter().find(|d| d.id == "g.debug").unwrap();
        assert_eq!(debug.flag, Some("--debug"));
        let fake = defs.iter().find(|d| d.id == "f.fake.blob").unwrap();
        assert_eq!((fake.flag, fake.kind), (None, Kind::Ident));
    }
}
