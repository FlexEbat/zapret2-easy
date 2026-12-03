//! Slice 7, criterion 8: `import_conf(compile_windows(c))` equals `c` for every valid
//! configuration `c`. Configurations are generated from the settings of Appendix B by choosing
//! valid values per kind.

use super::compile_win::compile_with;
use super::import::{find_arg, import_with};
use super::testkit::{defs, paths};
use super::validate::{validate, validate_config_with};
use super::{Call, Config, Entry, Profile, Step, Target, Value};
use crate::catalog::{Def, Kind};
use proptest::prelude::*;

/// A few valid texts of a kind; the first one is the simplest.
fn pool(kind: &Kind) -> Vec<String> {
    let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match kind {
        Kind::Flag | Kind::Action => vec![],
        Kind::Bool01 => strs(&["0", "1"]),
        Kind::Int { min, max } => {
            let mut v = vec![min.to_string(), max.to_string()];
            if (*min..=*max).contains(&5) {
                v.push("5".into());
            }
            v
        }
        Kind::Text { max } => strs(&["abc", "a-b_9"])
            .into_iter()
            .filter(|s| s.len() <= *max)
            .collect(),
        Kind::Path { .. } => strs(&["C:\\zapret2\\lists\\a.txt", "D:\\x.bin"]),
        Kind::Choice(c) => c.iter().map(|s| s.to_string()).collect(),
        Kind::ChoiceList(c) => {
            let mut v: Vec<String> = c.iter().take(2).map(|s| s.to_string()).collect();
            if c.len() >= 2 {
                v.push(format!("{},{}", c[0], c[1]));
            }
            v
        }
        Kind::PortList => strs(&["443", "80,443", "1-65535", "~80,443"]),
        Kind::IcmpList => strs(&["*", "3", "3:4"]),
        Kind::IpProtoList => strs(&["*", "6,17"]),
        Kind::Counter => strs(&["a", "x", "d10", "-d10", "n3-n5", "s1<d3"]),
        Kind::Markers => strs(&["1", "2,host", "midsld+1", "-1,sld"]),
        Kind::Marker => strs(&["1", "host", "midsld+2"]),
        Kind::Hex => strs(&["0x00", "0xdeadbeef"]),
        Kind::Ident => strs(&["fake_default_tls", "my_blob"]),
        Kind::DomainList => strs(&["a.example", "^b.example,c.org"]),
        Kind::IpList => strs(&["10.0.0.0/8", "1.1.1.1,2001:db8::/32"]),
        Kind::BlobSpec => strs(&["a:0x00", "b:@C:\\x\\f.bin"]),
        Kind::Timeouts => strs(&["1:2:3", "0:0:0:86400"]),
        Kind::AutoTtl => strs(&["-1,3-20", "0,1-255"]),
        Kind::IfIndex => strs(&["1", "2.3"]),
        Kind::Raw => strs(&["abc"]),
    }
}

/// The settings of a namespace that a generated configuration may use: no relations, and no
/// setting that has a field of its own in the model.
fn usable(d: &Def, prefixes: &[&str]) -> bool {
    let own_field = [
        "g.lua_init",
        "g.blob",
        "p.new",
        "p.name",
        "p.skip",
        "p.template",
        "p.import",
        // An automatic list on a template and on a profile that imports it conflicts by design.
        "l.hostlist_auto",
    ];
    prefixes.iter().any(|p| d.id.starts_with(p))
        && d.flag.is_some()
        && d.on.windows
        && d.requires.is_empty()
        && d.conflicts.is_empty()
        && !own_field.contains(&d.id)
        && !matches!(d.kind, Kind::Action | Kind::Raw)
        && (matches!(d.kind, Kind::Flag) || !pool(&d.kind).is_empty())
}

fn value_of(d: &Def, pick: usize) -> Value {
    if matches!(d.kind, Kind::Flag) {
        return Value::Flag(true);
    }
    let texts = pool(&d.kind);
    validate(d, &texts[pick % texts.len()]).expect("pool values are valid")
}

fn entries(prefixes: &'static [&'static str]) -> impl Strategy<Value = Vec<Entry>> {
    let candidates: Vec<&'static Def> = defs().iter().filter(|d| usable(d, prefixes)).collect();
    let n = candidates.len();
    proptest::collection::btree_map(0..n, 0..8usize, 0..6).prop_map(move |m| {
        m.into_iter()
            .map(|(i, pick)| Entry {
                id: candidates[i].id.to_string(),
                value: value_of(candidates[i], pick),
            })
            .collect()
    })
}

/// Methods are the `f.<name>` rows of kind flag; their own arguments plus the shared ones.
fn methods() -> Vec<&'static str> {
    defs()
        .iter()
        .filter(|d| {
            d.id.starts_with("f.") && d.id.matches('.').count() == 1 && matches!(d.kind, Kind::Flag)
        })
        .map(|d| &d.id[2..])
        .collect()
}

fn call_args(func: &str) -> Vec<&'static Def> {
    defs()
        .iter()
        .filter(|d| d.id.matches('.').count() == 2 && d.on.windows)
        .filter(|d| {
            d.id.starts_with(&format!("f.{func}."))
                || d.id.starts_with("s.")
                || d.id.starts_with("f.inst.")
        })
        .filter(|d| {
            find_arg(defs(), func, crate::model::compile_win::arg_name(d.id))
                .is_some_and(|f| f.id == d.id)
        })
        .filter(|d| d.requires.iter().all(|r| *r == format!("f.{func}")))
        .filter(|d| d.conflicts.is_empty() && !matches!(d.kind, Kind::Action | Kind::Raw))
        .filter(|d| matches!(d.kind, Kind::Flag) || !pool(&d.kind).is_empty())
        .collect()
}

fn call() -> impl Strategy<Value = Step> {
    let names = methods();
    let n = names.len();
    (
        0..n,
        proptest::collection::btree_map(0..40usize, 0..8usize, 0..4),
    )
        .prop_map(move |(m, picks)| {
            let func = names[m];
            let pool = call_args(func);
            let mut args = Vec::new();
            for (i, pick) in picks {
                if pool.is_empty() {
                    break;
                }
                let d = pool[i % pool.len()];
                if args.iter().all(|a: &Entry| a.id != d.id) {
                    args.push(Entry {
                        id: d.id.to_string(),
                        value: value_of(d, pick),
                    });
                }
            }
            Step::Desync(Call {
                func: func.to_string(),
                args,
            })
        })
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => call(),
        1 => (0..4usize).prop_map(|i| Step::Payload(vec![["tls_client_hello", "http_req", "quic_initial", "all"][i].to_string()])),
        1 => (0..4usize).prop_map(|i| Step::OutRange(["a", "-d10", "n3-n5", "s1<d3"][i].to_string())),
        1 => (0..2usize).prop_map(|i| Step::InRange(["x", "-s5556"][i].to_string())),
    ]
}

fn profile(name: String, template: bool, imports: Vec<String>) -> impl Strategy<Value = Profile> {
    (
        entries(&["p.", "l."]),
        proptest::collection::vec(step(), 0..5),
        any::<bool>(),
    )
        .prop_map(move |(filters, steps, skip)| Profile {
            name: name.clone(),
            skip: skip && !template,
            is_template: template,
            imports: imports.clone(),
            filters,
            steps,
        })
}

fn config() -> impl Strategy<Value = Config> {
    (
        entries(&["g.", "w."]),
        proptest::collection::vec(0..3usize, 0..3),
        proptest::collection::vec(0..2usize, 0..3),
        0..3usize,
        0..3usize,
    )
        .prop_flat_map(|(globals, lua, blobs, tpl, prof)| {
            let templates: Vec<_> = (0..tpl)
                .map(|i| {
                    profile(
                        format!("t{i}"),
                        true,
                        (0..i).map(|j| format!("t{j}")).collect(),
                    )
                })
                .collect();
            let profiles: Vec<_> = (0..prof)
                .map(|i| {
                    profile(
                        format!("p{i}"),
                        false,
                        (0..tpl).map(|j| format!("t{j}")).take(i).collect(),
                    )
                })
                .collect();
            (Just(globals), Just(lua), Just(blobs), templates, profiles)
        })
        .prop_map(|(globals, lua, blobs, templates, profiles)| Config {
            globals,
            lua_init: lua
                .into_iter()
                .map(|i| ["@C:\\z\\a.lua", "@C:\\z\\b.lua", "@D:\\c.lua"][i].to_string())
                .collect(),
            blobs: blobs
                .into_iter()
                .map(|i| ["a:0x00", "b:@C:\\z\\f.bin"][i].to_string())
                .collect(),
            templates,
            profiles,
            ..Config::default()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn s7_8_import_of_compile_gives_the_same_configuration(cfg in config()) {
        prop_assert_eq!(validate_config_with(defs(), &cfg, Target::Windows), vec![]);
        let out = compile_with(defs(), &cfg, &paths());
        prop_assert!(out.issues.is_empty(), "{:?}", out.issues);
        let imported = import_with(defs(), &out.lines.join("\n"));
        prop_assert!(imported.issues.is_empty(), "{:?}", imported.issues);
        prop_assert_eq!(imported.cfg, cfg);
    }

    #[test]
    fn s7_8_compiled_lines_have_no_control_character_and_start_with_dashes(cfg in config()) {
        let out = compile_with(defs(), &cfg, &paths());
        for line in &out.lines {
            prop_assert!(line.starts_with("--") || line.starts_with('@'), "{line}");
            prop_assert!(!line.chars().any(char::is_control) && !line.contains(' '), "{line}");
        }
    }

    #[test]
    fn s7_8_compile_of_import_of_compile_is_stable(cfg in config()) {
        let first = compile_with(defs(), &cfg, &paths());
        let imported = import_with(defs(), &first.lines.join("\n"));
        let second = compile_with(defs(), &imported.cfg, &paths());
        prop_assert_eq!(first.lines, second.lines);
    }

    #[test]
    fn s7_8_import_never_panics_on_odd_text(text in "\\PC{0,200}") {
        let _ = import_with(defs(), &text);
        let _ = crate::model::import::import_args_with(defs(), &text);
    }
}

#[test]
fn s7_8_the_generator_reaches_methods_arguments_and_templates() {
    assert!(methods().len() > 10);
    assert!(call_args("fake").len() > 3);
    assert!(defs().iter().filter(|d| usable(d, &["g.", "w."])).count() > 5);
    assert!(defs().iter().filter(|d| usable(d, &["p.", "l."])).count() > 5);
}
