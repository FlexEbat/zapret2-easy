//! Test support for the compiler, the importer and the validation of configurations.

use super::compile_win::Paths;
use super::{Call, Config, Entry, Profile, Step, Value};
use crate::catalog::{spec_defs::spec_defs, Def};
use std::sync::OnceLock;

/// The settings of Appendix B, standing in for the catalog until its rows exist.
pub(crate) fn defs() -> &'static [Def] {
    static DEFS: OnceLock<Vec<Def>> = OnceLock::new();
    DEFS.get_or_init(spec_defs)
}

pub(crate) fn paths() -> Paths {
    Paths {
        install_dir: "C:\\zapret2".to_string(),
    }
}

pub(crate) fn text(id: &str, v: &str) -> Entry {
    Entry {
        id: id.to_string(),
        value: Value::Text(v.to_string()),
    }
}

pub(crate) fn int(id: &str, v: i64) -> Entry {
    Entry {
        id: id.to_string(),
        value: Value::Int(v),
    }
}

pub(crate) fn flag(id: &str) -> Entry {
    Entry {
        id: id.to_string(),
        value: Value::Flag(true),
    }
}

pub(crate) fn list(id: &str, items: &[&str]) -> Entry {
    Entry {
        id: id.to_string(),
        value: Value::List(items.iter().map(|s| s.to_string()).collect()),
    }
}

pub(crate) fn desync(func: &str, args: Vec<Entry>) -> Step {
    Step::Desync(Call {
        func: func.to_string(),
        args,
    })
}

pub(crate) fn payload(kinds: &[&str]) -> Step {
    Step::Payload(kinds.iter().map(|s| s.to_string()).collect())
}

pub(crate) fn profile(name: &str, filters: Vec<Entry>, steps: Vec<Step>) -> Profile {
    Profile {
        name: name.to_string(),
        skip: false,
        is_template: false,
        imports: Vec::new(),
        filters,
        steps,
    }
}

pub(crate) fn template(
    name: &str,
    imports: &[&str],
    filters: Vec<Entry>,
    steps: Vec<Step>,
) -> Profile {
    Profile {
        is_template: true,
        imports: imports.iter().map(|s| s.to_string()).collect(),
        ..profile(name, filters, steps)
    }
}

/// The text of a configuration file: one argument per line.
pub(crate) fn file_text(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn fake(blob: &str, mut more: Vec<Entry>) -> Step {
    let mut args = vec![text("f.fake.blob", blob)];
    args.append(&mut more);
    desync("fake", args)
}

fn pos(func: &str, v: &str) -> Entry {
    text(&format!("f.{func}.pos"), v)
}

/// The golden scenarios of slice 7: the stored file and the configuration it comes from.
pub(crate) fn scenarios() -> Vec<(&'static str, &'static str, Config)> {
    let tls = |ports: &str, l7: &[&str]| vec![text("p.filter_tcp", ports), list("p.filter_l7", l7)];
    let quic = || vec![text("p.filter_udp", "443"), list("p.filter_l7", &["quic"])];
    let md5 = || flag("s.fooling.tcp_md5");
    let mut tpl3 = template(
        "tpl3",
        &["tpl2"],
        vec![text("l.hostlist", "C:\\zapret2\\lists\\extra.txt")],
        vec![],
    );
    tpl3.is_template = true;
    let mut prof1 = profile(
        "prof1",
        vec![],
        vec![desync("multisplit", vec![pos("multisplit", "2")])],
    );
    prof1.imports = vec!["tpl1".to_string()];
    let mut prof2 = profile("prof2", vec![], vec![]);
    prof2.imports = vec!["tpl3".to_string()];
    let mut prof3 = profile("prof3", vec![text("p.filter_tcp", "80")], vec![]);
    prof3.skip = true;
    vec![
        (
            "empty",
            include_str!("../../tests/fixtures/golden/empty.conf"),
            Config::default(),
        ),
        (
            "config-default",
            include_str!("../../tests/fixtures/golden/config-default.conf"),
            Config {
                profiles: vec![
                    profile(
                        "",
                        tls("80", &["http"]),
                        vec![
                            payload(&["http_req"]),
                            fake("fake_default_http", vec![md5()]),
                            desync("multisplit", vec![pos("multisplit", "method+2")]),
                        ],
                    ),
                    profile(
                        "",
                        tls("443", &["tls"]),
                        vec![
                            payload(&["tls_client_hello"]),
                            fake(
                                "fake_default_tls",
                                vec![md5(), int("s.fooling.tcp_seq", -10000)],
                            ),
                            desync("multidisorder", vec![pos("multidisorder", "1,midsld")]),
                        ],
                    ),
                    profile(
                        "",
                        quic(),
                        vec![
                            payload(&["quic_initial"]),
                            fake("fake_default_quic", vec![int("s.rawsend.repeats", 6)]),
                        ],
                    ),
                ],
                ..Config::default()
            },
        ),
        (
            "typical-instance",
            include_str!("../../tests/fixtures/golden/typical-instance.conf"),
            Config {
                profiles: vec![profile(
                    "",
                    tls("80,443", &["http", "tls"]),
                    vec![
                        Step::OutRange("-s34228".into()),
                        Step::InRange("-s5556".into()),
                        desync("circular", vec![]),
                        Step::InRange("x".into()),
                        payload(&["tls_client_hello"]),
                        fake(
                            "fake_default_tls",
                            vec![flag("s.reconstruct.badsum"), int("f.inst.strategy", 1)],
                        ),
                        desync("multidisorder", vec![int("f.inst.strategy", 2)]),
                        payload(&["http_req"]),
                        fake(
                            "fake_default_http",
                            vec![flag("s.reconstruct.badsum"), int("f.inst.strategy", 1)],
                        ),
                        desync("multisplit", vec![int("f.inst.strategy", 2)]),
                    ],
                )],
                ..Config::default()
            },
        ),
        (
            "multi-profile",
            include_str!("../../tests/fixtures/golden/multi-profile.conf"),
            Config {
                globals: vec![
                    text("g.ctrack_timeouts", "60:300:30"),
                    text("w.wf_tcp_out", "80,443"),
                    text("w.wf_udp_out", "443"),
                ],
                lua_init: vec![
                    "@C:\\zapret2\\lua\\zapret-lib.lua".into(),
                    "@C:\\zapret2\\lua\\zapret-antidpi.lua".into(),
                ],
                blobs: vec!["tls_alt:@C:\\zapret2\\files\\tls_alt.bin".into()],
                profiles: vec![
                    profile(
                        "web",
                        tls("80,443", &["http", "tls"]),
                        vec![payload(&["tls_client_hello"]), fake("tls_alt", vec![md5()])],
                    ),
                    profile(
                        "quic",
                        quic(),
                        vec![
                            payload(&["quic_initial"]),
                            fake("fake_default_quic", vec![int("s.rawsend.repeats", 6)]),
                        ],
                    ),
                ],
                ..Config::default()
            },
        ),
        (
            "template-import",
            include_str!("../../tests/fixtures/golden/template-import.conf"),
            Config {
                templates: vec![
                    template(
                        "tpl1",
                        &[],
                        tls("443", &["tls"]),
                        vec![
                            payload(&["tls_client_hello"]),
                            fake("fake_default_tls", vec![md5()]),
                        ],
                    ),
                    template(
                        "tpl2",
                        &[],
                        quic(),
                        vec![fake("fake_default_quic", vec![int("s.rawsend.repeats", 6)])],
                    ),
                    tpl3,
                ],
                profiles: vec![prof1, prof2, prof3],
                ..Config::default()
            },
        ),
    ]
}
