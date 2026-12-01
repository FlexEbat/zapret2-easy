//! Strategy sweep: tries candidates from the zapret2 catalog (blockcheck2.d), runs winws2 and checks
//! a broad set of domains. Then the coverage plan: the fewest strategies that together open everything.

use crate::cmds;
use crate::model::{Config, Entry, Profile, Step, Value};
use crate::runner::{Msg, Task};
use crate::settings::AppSettings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

// ------------------------------------------------------------------ candidates

const POS_TLS: [&str; 9] = [
    "2",
    "1",
    "sniext+1",
    "sniext+4",
    "host+1",
    "midsld",
    "1,midsld",
    "1,midsld,1220",
    "1,sniext+1,host+1,midsld-2,midsld,midsld+2,endhost-1",
];
const FOOLINGS: [&str; 8] = [
    "tcp_md5",
    "badsum",
    "tcp_seq=-3000",
    "tcp_seq=1000000",
    "tcp_ack=-66000:tcp_ts_up",
    "tcp_ts=-1000",
    "tcp_flags_unset=ACK",
    "tcp_flags_set=SYN",
];
const FAKE: &str = "fake:blob=fake_default_tls";

fn pl(s: &str) -> String {
    format!("--payload=tls_client_hello {s}")
}

fn push(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

/// HTTPS candidates, most common first. Levels: 0 is very quick ... 3 is full.
pub fn tls_candidates(level: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();

    // level 0: the most common combinations
    for s in [
        format!("{FAKE}:tcp_md5 --lua-desync=multidisorder:pos=1,midsld"),
        format!("{FAKE}:tcp_md5:tcp_seq=-10000 --lua-desync=multidisorder:pos=1,midsld"),
        format!("{FAKE}:tcp_md5:repeats=6 --lua-desync=multidisorder:pos=midsld"),
        format!("{FAKE}:badsum --lua-desync=multidisorder:pos=1,midsld"),
        "--lua-desync=multisplit:pos=2".to_string(),
        "--lua-desync=multisplit:pos=1,midsld".to_string(),
        "--lua-desync=multidisorder:pos=1,midsld".to_string(),
        "--lua-desync=multisplit:pos=sniext+1".to_string(),
        "--lua-desync=multidisorder:pos=midsld".to_string(),
        "--lua-desync=fakedsplit:pos=1,midsld:tcp_md5".to_string(),
        "--lua-desync=fakeddisorder:pos=1,midsld:tcp_md5".to_string(),
        "--lua-desync=hostfakesplit:tcp_md5".to_string(),
        "--lua-desync=hostfakesplit:disorder_after:tcp_md5".to_string(),
    ] {
        push(&mut v, pl(&s));
    }
    push(
        &mut v,
        "--lua-desync=syndata --payload=tls_client_hello --lua-desync=multidisorder:pos=1,midsld"
            .into(),
    );
    push(&mut v, "--in-range=-s1 --lua-desync=oob:urp=b".into());
    if level == 0 {
        return v;
    }

    // level 1: all simple splits, fakes with the main distortions, syndata, oob
    for f in ["multisplit", "multidisorder"] {
        for p in POS_TLS {
            push(&mut v, pl(&format!("--lua-desync={f}:pos={p}")));
        }
    }
    for fool in &FOOLINGS[..4] {
        for f in ["multisplit", "multidisorder"] {
            for p in ["midsld", "1,midsld"] {
                push(
                    &mut v,
                    pl(&format!("{FAKE}:{fool} --lua-desync={f}:pos={p}")),
                );
            }
        }
    }
    for split in ["", "multisplit", "multidisorder"] {
        let tail = if split.is_empty() {
            String::new()
        } else {
            format!(" --payload=tls_client_hello --lua-desync={split}")
        };
        for sd in [
            "syndata",
            "syndata:blob=0x1603",
            "syndata:blob=fake_default_tls:tls_mod=rnd,dupsid,rndsni",
            "syndata:blob=fake_default_tls:tls_mod=rnd,dupsid,sni=google.com",
        ] {
            push(&mut v, format!("--lua-desync={sd}{tail}"));
        }
    }
    for urp in ["b", "0", "2", "midsld"] {
        push(&mut v, format!("--in-range=-s1 --lua-desync=oob:urp={urp}"));
    }
    if level == 1 {
        return v;
    }

    // level 2: TTL, autottl, other distortions, faked splits, hostfakesplit, seqovl, wssize
    for ttl in [2, 3, 4, 5, 6, 8, 10, 12] {
        let t = format!("ip_ttl={ttl}:ip6_ttl={ttl}");
        push(&mut v, pl(&format!("{FAKE}:{t}")));
        push(
            &mut v,
            pl(&format!(
                "{FAKE}:{t} --lua-desync=multidisorder:pos=1,midsld"
            )),
        );
    }
    for d in 1..=5 {
        let t = format!("ip_autottl=-{d},3-20:ip6_autottl=-{d},3-20");
        push(&mut v, pl(&format!("{FAKE}:{t}")));
        push(
            &mut v,
            pl(&format!(
                "{FAKE}:{t} --lua-desync=multidisorder:pos=1,midsld"
            )),
        );
    }
    for fool in &FOOLINGS[4..] {
        for f in ["multisplit", "multidisorder"] {
            for p in ["midsld", "1,midsld"] {
                push(
                    &mut v,
                    pl(&format!("{FAKE}:{fool} --lua-desync={f}:pos={p}")),
                );
            }
        }
    }
    for f in ["fakedsplit", "fakeddisorder"] {
        for fool in &FOOLINGS[..4] {
            for p in ["2", "1", "sniext+1", "midsld", "1,midsld"] {
                push(&mut v, pl(&format!("--lua-desync={f}:pos={p}:{fool}")));
            }
        }
    }
    for fool in &FOOLINGS[..3] {
        for variant in [
            "",
            "nofake1:",
            "nofake2:",
            "midhost=midsld:",
            "disorder_after:",
        ] {
            push(
                &mut v,
                pl(&format!("--lua-desync=hostfakesplit:{variant}{fool}")),
            );
        }
    }
    push(
        &mut v,
        pl("--lua-desync=tcpseg:pos=0,-1:seqovl=1 --lua-desync=drop"),
    );
    for p in ["10", "10,sniext+1", "10,sniext+4", "10,midsld"] {
        push(
            &mut v,
            pl(&format!("--lua-desync=multisplit:pos={p}:seqovl=1")),
        );
    }
    for (a, b) in [
        ("1", "2"),
        ("sniext", "sniext+1"),
        ("sniext+3", "sniext+4"),
        ("midsld-1", "midsld"),
    ] {
        push(
            &mut v,
            pl(&format!("--lua-desync=multidisorder:pos={b}:seqovl={a}")),
        );
    }
    for f in ["multisplit", "multidisorder"] {
        for p in POS_TLS {
            push(&mut v, format!("--lua-desync=wssize:wsize=1:scale=6 --payload=tls_client_hello --lua-desync={f}:pos={p}"));
        }
    }
    if level == 2 {
        return v;
    }

    // level 3: the full sweep
    for ttl in 1..=12 {
        for f in ["multisplit", "multidisorder"] {
            for p in ["2", "midsld", "1,midsld"] {
                push(
                    &mut v,
                    pl(&format!(
                        "{FAKE}:ip_ttl={ttl}:ip6_ttl={ttl} --lua-desync={f}:pos={p}"
                    )),
                );
            }
        }
    }
    for fool in FOOLINGS {
        for f in ["multisplit", "multidisorder"] {
            for p in POS_TLS {
                push(
                    &mut v,
                    pl(&format!("{FAKE}:{fool} --lua-desync={f}:pos={p}")),
                );
            }
        }
    }
    for d in 1..=5 {
        for p in ["2", "midsld", "1,midsld"] {
            push(&mut v, pl(&format!("{FAKE}:ip_autottl=-{d},3-20:ip6_autottl=-{d},3-20 --lua-desync=multisplit:pos={p}")));
        }
    }
    v
}

/// QUIC (HTTP/3) candidates.
pub fn quic_candidates(level: usize) -> Vec<String> {
    let q = |s: &str| format!("--payload=quic_initial {s}");
    let mut v: Vec<String> = Vec::new();
    let reps: &[u32] = if level == 0 {
        &[6, 11]
    } else {
        &[6, 11, 2, 1, 5, 10, 20]
    };
    for r in reps {
        v.push(q(&format!(
            "--lua-desync=fake:blob=fake_default_quic:repeats={r}"
        )));
    }
    if level >= 2 {
        for p in [8, 16, 32, 64] {
            v.push(q(&format!(
                "--lua-desync=send:ipfrag:ipfrag_pos_udp={p} --lua-desync=drop"
            )));
        }
        for p in [8, 16, 32, 64] {
            v.push(q(&format!("--lua-desync=fake:blob=fake_default_quic:repeats=6 --lua-desync=send:ipfrag:ipfrag_pos_udp={p} --lua-desync=drop")));
        }
    }
    v
}

/// A rough duration estimate: 6 seconds per strategy on average.
pub fn estimate_secs(n: usize) -> usize {
    n * 6
}

// ------------------------------------------------------------------ coverage plan

#[derive(Clone, Debug)]
pub struct SweepRes {
    pub args: String,
    pub ok: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub args: String,
    pub covers: Vec<String>,
    pub breaks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub args: String,
    pub domains: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Sites that are blocked without a bypass.
    pub blocked: Vec<String>,
    /// How many sites open even without a bypass.
    pub open: usize,
    /// The main strategy for all traffic.
    pub general: Option<Pick>,
    /// Extra strategies for domains that the main one does not open.
    pub specifics: Vec<Spec>,
    /// Domains that no variant opened.
    pub uncovered: Vec<String>,
}

pub fn build_plan(domains: &[String], baseline: &[bool], results: &[SweepRes]) -> Plan {
    let blocked: Vec<usize> = (0..domains.len()).filter(|&i| !baseline[i]).collect();
    let mut plan = Plan {
        blocked: blocked.iter().map(|&i| domains[i].clone()).collect(),
        open: baseline.iter().filter(|b| **b).count(),
        ..Default::default()
    };
    if blocked.is_empty() {
        return plan;
    }
    let covers =
        |r: &SweepRes| -> Vec<usize> { blocked.iter().copied().filter(|&i| r.ok[i]).collect() };
    let breaks = |r: &SweepRes| -> Vec<usize> {
        (0..domains.len())
            .filter(|&i| baseline[i] && !r.ok[i])
            .collect()
    };

    let best = results
        .iter()
        .filter(|r| !covers(r).is_empty())
        .max_by(|a, b| {
            let sa = covers(a).len() as i64 - 2 * breaks(a).len() as i64;
            let sb = covers(b).len() as i64 - 2 * breaks(b).len() as i64;
            sa.cmp(&sb).then(b.args.len().cmp(&a.args.len()))
        });
    let Some(best) = best else {
        plan.uncovered = plan.blocked.clone();
        return plan;
    };
    let gc = covers(best);
    plan.general = Some(Pick {
        args: best.args.clone(),
        covers: gc.iter().map(|&i| domains[i].clone()).collect(),
        breaks: breaks(best).iter().map(|&i| domains[i].clone()).collect(),
    });
    let mut remaining: Vec<usize> = blocked
        .iter()
        .copied()
        .filter(|i| !gc.contains(i))
        .collect();
    for _ in 0..4 {
        if remaining.is_empty() {
            break;
        }
        let pick = results
            .iter()
            .map(|r| {
                (
                    r,
                    remaining
                        .iter()
                        .copied()
                        .filter(|&i| r.ok[i])
                        .collect::<Vec<_>>(),
                )
            })
            .filter(|(_, c)| !c.is_empty())
            .max_by(|a, b| {
                a.1.len()
                    .cmp(&b.1.len())
                    .then(b.0.args.len().cmp(&a.0.args.len()))
            });
        let Some((r, c)) = pick else { break };
        plan.specifics.push(Spec {
            args: r.args.clone(),
            domains: c.iter().map(|&i| domains[i].clone()).collect(),
        });
        remaining.retain(|i| !c.contains(i));
    }
    plan.uncovered = remaining.iter().map(|&i| domains[i].clone()).collect();
    plan
}

/// The best QUIC variant: opens the most domains that QUIC cannot reach.
pub fn best_quic(baseline: &[bool], results: &[SweepRes]) -> Option<String> {
    results
        .iter()
        .map(|r| {
            (
                r,
                (0..baseline.len())
                    .filter(|&i| !baseline[i] && r.ok[i])
                    .count(),
            )
        })
        .filter(|(_, n)| *n > 0)
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.args.len().cmp(&a.0.args.len())))
        .map(|(r, _)| r.args.clone())
}

// ------------------------------------------------------------------ execution

pub struct Params {
    pub s: AppSettings,
    pub domains: Vec<String>,
    pub tls: Vec<String>,
    pub quic: Vec<String>,
    pub stop_early: bool,
}

fn bits(v: &[bool]) -> String {
    v.iter().map(|b| if *b { '1' } else { '0' }).collect()
}

pub fn parse_bits(s: &str) -> Vec<bool> {
    s.chars().map(|c| c == '1').collect()
}

// ------------------------------------------------------------------ plan to configuration

/// Turns the tokens of one profile (as `cmds::tcp_profile` writes them) into typed parts.
fn profile_from_tokens(name: &str, tokens: &[String], domains: &[String]) -> Profile {
    let mut filters: Vec<Entry> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    for token in tokens {
        let (flag, value) = token.split_once('=').unwrap_or((token.as_str(), ""));
        match flag {
            "--filter-tcp" => filters.push(Entry {
                id: "p.filter_tcp".into(),
                value: Value::Text(value.into()),
            }),
            "--filter-udp" => filters.push(Entry {
                id: "p.filter_udp".into(),
                value: Value::Text(value.into()),
            }),
            "--filter-l7" => filters.push(Entry {
                id: "p.filter_l7".into(),
                value: Value::Text(value.into()),
            }),
            "--out-range" => steps.push(Step::OutRange(value.into())),
            "--in-range" => steps.push(Step::InRange(value.into())),
            "--payload" => steps.push(Step::Payload(
                value.split(',').map(str::to_string).collect(),
            )),
            // Desync calls stay verbatim until the importer of slice 7 reads them into calls.
            _ => steps.push(Step::Raw(token.clone())),
        }
    }
    if !domains.is_empty() {
        filters.push(Entry {
            id: "l.hostlist_domains".into(),
            value: Value::List(domains.to_vec()),
        });
    }
    Profile {
        name: name.into(),
        skip: false,
        is_template: false,
        imports: Vec::new(),
        filters,
        steps,
    }
}

/// The configuration a plan stands for: one profile per extra strategy (`extra-1` to `extra-4`),
/// each limited to its domains, then `main` for all HTTPS traffic with no domain list, then a
/// `quic` profile when a QUIC strategy was chosen.
// Slice 7 calls this when a plan is applied; until then the interface still writes the old fields.
#[allow(dead_code)]
pub fn plan_to_config(plan: &Plan, quic: Option<&str>, ipv6: bool) -> Config {
    let mut cfg = Config::default();
    let Some(general) = &plan.general else {
        return cfg;
    };
    for (i, extra) in plan.specifics.iter().enumerate() {
        let tokens = cmds::tcp_profile(&extra.args, None, ipv6);
        cfg.profiles.push(profile_from_tokens(
            &format!("extra-{}", i + 1),
            &tokens,
            &extra.domains,
        ));
    }
    cfg.profiles.push(profile_from_tokens(
        "main",
        &cmds::tcp_profile(&general.args, None, ipv6),
        &[],
    ));
    if let Some(q) = quic {
        cfg.profiles.push(profile_from_tokens(
            "quic",
            &cmds::udp_profile(q, None, ipv6),
            &[],
        ));
    }
    cfg
}

/// What the sweep needs from the machine. The real one starts `winws2`, `curl` and `sc`
/// (in `runner.rs`); the tests use a scripted fake.
pub trait SweepEnv {
    fn winws_exists(&self) -> bool;
    fn service_running(&self) -> bool;
    fn stop_service(&self);
    fn start_service(&self);
    fn kill_winws(&self);
    fn has_http3(&self) -> bool;
    /// Checks every domain over HTTPS, or over HTTP/3 when `http3` is set.
    fn test_all(&self, domains: &[String], http3: bool) -> Vec<bool>;
    /// Runs `winws2` with one strategy and checks the domains. `None` when it did not start.
    fn try_strategy(&self, args: &str, quic: bool, domains: &[String]) -> Option<Vec<bool>>;
    fn pause(&self, secs: u64);
}

/// How many `winws2` start failures in a row end the sweep.
pub const MAX_START_FAILS: usize = 5;

/// The standard QUIC rule of `config.default`, offered when QUIC could not be tested.
pub const DEFAULT_QUIC: &str =
    "--payload=quic_initial --lua-desync=fake:blob=fake_default_quic:repeats=6";

/// The sweep. Results go out as `BASE|`, `RES|`, `PROG|`, `INFO|` lines. Returns false when the
/// sweep did not complete: `winws2` missing, repeated start failures, or a stop request.
/// A running `winws2` service is stopped first and started again at the end in every case.
pub fn run_sweep(
    env: &dyn SweepEnv,
    p: &Params,
    stop: &AtomicBool,
    send: &mut dyn FnMut(String),
) -> bool {
    if !env.winws_exists() {
        send("INFO|winws2.exe not found".into());
        return false;
    }
    let service_running = env.service_running();
    if service_running {
        send("INFO|STOPSVC".into());
        env.stop_service();
        env.pause(2);
    }
    env.kill_winws();

    send("INFO|BASELINE".into());
    let base = env.test_all(&p.domains, false);
    send(format!("BASE|{}", bits(&base)));
    let blocked = base.iter().filter(|b| !**b).count();
    let mut ok_run = true;
    if blocked == 0 {
        send("INFO|NOBLOCK".into());
    } else {
        let http3 = !p.quic.is_empty() && env.has_http3();
        let total = p.tls.len() + if http3 { p.quic.len() } else { 0 };
        if !p.quic.is_empty() && !http3 {
            send("INFO|NOHTTP3".into());
        }
        let mut done = 0usize;
        let mut fails = 0usize;
        let mut perfect = false;
        'tls: for args in &p.tls {
            if stop.load(Ordering::Relaxed) {
                ok_run = false;
                break 'tls;
            }
            match env.try_strategy(args, false, &p.domains) {
                Some(res) => {
                    fails = 0;
                    let covers = (0..res.len()).filter(|&i| !base[i] && res[i]).count();
                    let breaks = (0..res.len()).filter(|&i| base[i] && !res[i]).count();
                    if covers > 0 {
                        send(format!("RES|tls|{}|{}", bits(&res), args));
                    }
                    if covers == blocked && breaks == 0 {
                        perfect = true;
                    }
                }
                None => {
                    fails += 1;
                    if fails >= MAX_START_FAILS {
                        send("INFO|WINWSFAIL".into());
                        ok_run = false;
                        break 'tls;
                    }
                }
            }
            done += 1;
            send(format!("PROG|{done}|{total}"));
            if perfect && p.stop_early {
                send("INFO|PERFECT".into());
                break 'tls;
            }
        }
        if http3 && ok_run && !stop.load(Ordering::Relaxed) {
            // QUIC has its own baseline: what does not open over HTTP/3 without a bypass
            let qbase = env.test_all(&p.domains, true);
            send(format!("QBASE|{}", bits(&qbase)));
            for args in &p.quic {
                if stop.load(Ordering::Relaxed) {
                    ok_run = false;
                    break;
                }
                if let Some(res) = env.try_strategy(args, true, &p.domains) {
                    if (0..res.len()).any(|i| !qbase[i] && res[i]) {
                        send(format!("RES|quic|{}|{}", bits(&res), args));
                    }
                }
                done += 1;
                send(format!("PROG|{done}|{total}"));
            }
        }
    }
    env.kill_winws();
    if service_running {
        env.start_service();
        send("INFO|STARTSVC".into());
    }
    ok_run
}

/// The sweep on the real machine, reporting to the interface.
pub fn run(p: Params, tx: Sender<Msg>, stop: Arc<AtomicBool>, ctx: eframe::egui::Context) -> bool {
    let env = crate::runner::RealSweepEnv::new(p.s.clone());
    let mut send = |line: String| {
        let _ = tx.send(Msg::Line(Task::Sweep, line));
        ctx.request_repaint();
    };
    run_sweep(&env, &p, &stop, &mut send)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn r(args: &str, ok: &[bool]) -> SweepRes {
        SweepRes {
            args: args.into(),
            ok: ok.to_vec(),
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|x| x.to_string()).collect()
    }

    // ------------------------------------------------------------------ S2.1

    #[test]
    fn s2_1_the_number_of_candidates_grows_with_depth() {
        let n: Vec<usize> = (0..4).map(|l| tls_candidates(l).len()).collect();
        assert!(
            n[0] >= 12 && n[0] < n[1] && n[1] < n[2] && n[2] < n[3],
            "{n:?}"
        );
        let q: Vec<usize> = (0..4).map(|l| quic_candidates(l).len()).collect();
        assert!(q[0] < q[2], "{q:?}");
    }

    #[test]
    fn s2_1_no_depth_has_a_duplicate_candidate() {
        for level in 0..4 {
            for v in [tls_candidates(level), quic_candidates(level)] {
                let mut s = v.clone();
                s.sort();
                s.dedup();
                assert_eq!(s.len(), v.len(), "level {level}");
            }
        }
        assert!(tls_candidates(0)[0].contains("fake_default_tls:tcp_md5"));
    }

    #[test]
    fn s2_1_the_estimate_is_six_seconds_per_strategy() {
        assert_eq!(estimate_secs(10), 60);
        assert_eq!(estimate_secs(0), 0);
    }

    // ------------------------------------------------------------------ S2.3 and S2.4 (plan)

    #[test]
    fn s2_4_the_main_strategy_opens_the_most_blocked_sites() {
        let d = names(&["a.com", "b.com", "c.com"]);
        let plan = build_plan(
            &d,
            &[true, false, false],
            &[
                r("--s1", &[true, true, true]),
                r("--s2", &[true, true, false]),
            ],
        );
        let g = plan.general.unwrap();
        assert_eq!(g.args, "--s1");
        assert_eq!(g.covers, names(&["b.com", "c.com"]));
        assert!(plan.specifics.is_empty() && plan.uncovered.is_empty());
        assert_eq!(plan.open, 1);
    }

    #[test]
    fn s2_3_a_strategy_that_breaks_an_open_site_is_penalised() {
        let d = names(&["a.com", "b.com", "c.com", "d.com"]);
        let base = [true, false, false, false];
        // s1 opens b and c but breaks a (score 0); s2 opens b and c and breaks nothing (score 2).
        let res = [
            r("--s1", &[false, true, true, false]),
            r("--s2", &[true, true, true, false]),
            r("--s3", &[true, false, false, true]),
        ];
        let plan = build_plan(&d, &base, &res);
        assert_eq!(plan.general.as_ref().unwrap().args, "--s2");
        assert_eq!(plan.specifics.len(), 1);
        assert_eq!(plan.specifics[0].args, "--s3");
        assert_eq!(plan.specifics[0].domains, names(&["d.com"]));
        assert!(plan.uncovered.is_empty());
    }

    #[test]
    fn s2_4_the_score_is_unblocked_minus_twice_broken() {
        let d = names(&["a.com", "b.com", "c.com", "d.com", "e.com"]);
        let base = [true, true, false, false, false];
        // wide: opens 3 blocked, breaks 2 open ones -> 3 - 4 = -1. narrow: opens 1 -> 1.
        let res = [
            r("--wide", &[false, false, true, true, true]),
            r("--narrow", &[true, true, true, false, false]),
        ];
        let plan = build_plan(&d, &base, &res);
        assert_eq!(plan.general.unwrap().args, "--narrow");
        // one broken site costs two unblocked ones: 3 - 2 = 1 ties with 1 - 0 = 1 and the shorter wins
        let res = [
            r(
                "--one-broken-three-opened",
                &[false, true, true, true, true],
            ),
            r("--b", &[true, true, true, false, false]),
        ];
        assert_eq!(build_plan(&d, &base, &res).general.unwrap().args, "--b");
    }

    #[test]
    fn s2_4_a_tie_goes_to_the_shorter_strategy() {
        let d = names(&["a.com", "b.com"]);
        let res = [
            r("--a-longer-strategy", &[true, true]),
            r("--short", &[true, true]),
            r("--medium-one", &[true, true]),
        ];
        assert_eq!(
            build_plan(&d, &[false, false], &res).general.unwrap().args,
            "--short"
        );
    }

    #[test]
    fn s2_4_at_most_four_extra_strategies_cover_the_rest() {
        let d = names(
            &["a", "b", "c", "d", "e", "f", "g"]
                .map(|x| format!("{x}.com"))
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        );
        let base = [false; 7];
        let mut res = vec![r(
            "--main",
            &[true, true, false, false, false, false, false],
        )];
        for (i, only) in (2..7).enumerate() {
            let mut ok = [false; 7];
            ok[only] = true;
            res.push(r(&format!("--only{i}"), &ok));
        }
        let plan = build_plan(&d, &base, &res);
        assert_eq!(plan.general.as_ref().unwrap().args, "--main");
        assert_eq!(plan.specifics.len(), 4);
        assert_eq!(plan.uncovered.len(), 1);
        let covered: usize = plan.specifics.iter().map(|s| s.domains.len()).sum();
        assert_eq!(covered, 4);
    }

    #[test]
    fn s2_4_each_extra_lists_only_the_domains_the_main_one_does_not_open() {
        let d = names(&["a.com", "b.com", "c.com", "d.com", "e.com"]);
        let res = [
            r("--main", &[true, true, true, false, false]),
            r("--longer-extra", &[false, false, true, true, false]),
            r("--other", &[false, false, false, false, true]),
        ];
        let plan = build_plan(&d, &[false; 5], &res);
        assert_eq!(plan.general.as_ref().unwrap().args, "--main");
        // Both extras open one remaining site, so the shorter strategy comes first.
        assert_eq!(plan.specifics[0].args, "--other");
        assert_eq!(plan.specifics[0].domains, names(&["e.com"]));
        // The second also opens c.com, which the main strategy already covers: not listed.
        assert_eq!(plan.specifics[1].args, "--longer-extra");
        assert_eq!(plan.specifics[1].domains, names(&["d.com"]));
        assert!(plan.uncovered.is_empty());
    }

    #[test]
    fn s2_4_domains_that_no_strategy_opens_are_listed_as_not_unblocked() {
        let d = names(&["a.com", "b.com", "c.com"]);
        let plan = build_plan(
            &d,
            &[false, false, false],
            &[r("--s", &[true, false, false])],
        );
        assert_eq!(plan.uncovered, names(&["b.com", "c.com"]));
    }

    #[test]
    fn s2_3_nothing_blocked_or_nothing_working_gives_no_main_strategy() {
        let d = names(&["a.com", "b.com"]);
        assert!(build_plan(&d, &[true, true], &[]).general.is_none());
        assert!(build_plan(&d, &[true, true], &[r("--s", &[true, true])])
            .general
            .is_none());
        let p = build_plan(&d, &[false, false], &[r("--s", &[false, false])]);
        assert!(p.general.is_none());
        assert_eq!(p.uncovered.len(), 2);
    }

    #[test]
    fn s2_3_a_site_that_opens_without_bypass_is_never_counted_as_unblocked() {
        let d = names(&["open.com", "blocked.com"]);
        let plan = build_plan(&d, &[true, false], &[r("--s", &[true, true])]);
        assert_eq!(plan.general.unwrap().covers, names(&["blocked.com"]));
        assert_eq!(plan.blocked, names(&["blocked.com"]));
    }

    #[test]
    fn s2_4_the_best_quic_strategy_opens_the_most_sites_quic_cannot_reach() {
        let base = [false, false, true];
        let best = best_quic(
            &base,
            &[
                r("--a", &[true, false, true]),
                r("--b", &[true, true, true]),
            ],
        );
        assert_eq!(best.as_deref(), Some("--b"));
        assert!(best_quic(&base, &[r("--a", &[false, false, true])]).is_none());
        assert!(best_quic(&base, &[]).is_none());
        assert_eq!(
            best_quic(
                &base,
                &[
                    r("--long-name", &[true, false, true]),
                    r("--n", &[true, false, true])
                ]
            )
            .as_deref(),
            Some("--n")
        );
    }

    #[test]
    fn s2_3_result_bits_round_trip() {
        assert_eq!(
            parse_bits(&bits(&[true, false, true])),
            vec![true, false, true]
        );
        assert!(parse_bits("").is_empty());
    }

    // ------------------------------------------------------------------ the fake machine

    struct Fake {
        exists: bool,
        service: bool,
        http3: bool,
        base: Vec<bool>,
        qbase: Vec<bool>,
        /// Result per strategy in the order of the call; `None` is a start failure.
        tls: Vec<Option<Vec<bool>>>,
        quic: Vec<Option<Vec<bool>>>,
        log: RefCell<Vec<String>>,
        tls_calls: RefCell<usize>,
        quic_calls: RefCell<usize>,
    }

    impl Fake {
        fn new(base: &[bool]) -> Fake {
            Fake {
                exists: true,
                service: false,
                http3: false,
                base: base.to_vec(),
                qbase: base.to_vec(),
                tls: Vec::new(),
                quic: Vec::new(),
                log: RefCell::new(Vec::new()),
                tls_calls: RefCell::new(0),
                quic_calls: RefCell::new(0),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.log.borrow().clone()
        }
    }

    impl SweepEnv for Fake {
        fn winws_exists(&self) -> bool {
            self.exists
        }
        fn service_running(&self) -> bool {
            self.service
        }
        fn stop_service(&self) {
            self.log.borrow_mut().push("stop-service".into());
        }
        fn start_service(&self) {
            self.log.borrow_mut().push("start-service".into());
        }
        fn kill_winws(&self) {
            self.log.borrow_mut().push("kill".into());
        }
        fn has_http3(&self) -> bool {
            self.http3
        }
        fn test_all(&self, _domains: &[String], http3: bool) -> Vec<bool> {
            self.log
                .borrow_mut()
                .push(format!("test-all-{}", if http3 { "quic" } else { "tls" }));
            if http3 {
                self.qbase.clone()
            } else {
                self.base.clone()
            }
        }
        fn try_strategy(&self, args: &str, quic: bool, _domains: &[String]) -> Option<Vec<bool>> {
            self.log
                .borrow_mut()
                .push(format!("try-{}-{args}", if quic { "quic" } else { "tls" }));
            let (list, counter) = if quic {
                (&self.quic, &self.quic_calls)
            } else {
                (&self.tls, &self.tls_calls)
            };
            let i = *counter.borrow();
            *counter.borrow_mut() += 1;
            list.get(i).cloned().flatten()
        }
        fn pause(&self, _secs: u64) {}
    }

    fn params(tls: usize, quic: usize, stop_early: bool, n: usize) -> Params {
        Params {
            s: AppSettings::default(),
            domains: (0..n).map(|i| format!("d{i}.com")).collect(),
            tls: (0..tls).map(|i| format!("--t{i}")).collect(),
            quic: (0..quic).map(|i| format!("--q{i}")).collect(),
            stop_early,
        }
    }

    fn run_fake(env: &Fake, p: &Params, stopped: bool) -> (bool, Vec<String>) {
        let stop = AtomicBool::new(stopped);
        let mut lines = Vec::new();
        let ok = run_sweep(env, p, &stop, &mut |l| lines.push(l));
        (ok, lines)
    }

    // ------------------------------------------------------------------ S2.3 (order)

    #[test]
    fn s2_3_the_baseline_is_measured_before_any_strategy() {
        let mut env = Fake::new(&[true, false]);
        env.tls = vec![Some(vec![true, true]), Some(vec![true, false])];
        let (ok, lines) = run_fake(&env, &params(2, 0, false, 2), false);
        assert!(ok);
        let calls = env.calls();
        let base = calls.iter().position(|c| c == "test-all-tls").unwrap();
        let first = calls.iter().position(|c| c.starts_with("try-")).unwrap();
        assert!(base < first);
        assert_eq!(
            lines.iter().find(|l| l.starts_with("BASE|")).unwrap(),
            "BASE|10"
        );
    }

    #[test]
    fn s2_3_only_strategies_that_open_a_blocked_site_are_reported() {
        let mut env = Fake::new(&[true, false]);
        env.tls = vec![Some(vec![true, false]), Some(vec![false, true])];
        let (_, lines) = run_fake(&env, &params(2, 0, false, 2), false);
        let res: Vec<&String> = lines.iter().filter(|l| l.starts_with("RES|")).collect();
        assert_eq!(res.len(), 1);
        assert!(res[0].ends_with("|--t1"));
    }

    #[test]
    fn s2_3_when_every_site_already_opens_nothing_is_tried() {
        let env = Fake::new(&[true, true]);
        let (ok, lines) = run_fake(&env, &params(3, 2, false, 2), false);
        assert!(ok);
        assert!(lines.contains(&"INFO|NOBLOCK".to_string()));
        assert!(!env.calls().iter().any(|c| c.starts_with("try-")));
    }

    // ------------------------------------------------------------------ S2.5

    fn early_env() -> Fake {
        let mut env = Fake::new(&[true, false, false]);
        env.tls = vec![
            Some(vec![false, true, true]), // opens all but breaks an open site: not perfect
            Some(vec![true, true, true]),  // perfect
            Some(vec![true, true, false]),
            Some(vec![true, true, true]),
        ];
        env
    }

    #[test]
    fn s2_5_a_perfect_strategy_stops_the_sweep_early_below_full_depth() {
        let env = early_env();
        let (ok, lines) = run_fake(&env, &params(4, 0, true, 3), false);
        assert!(ok);
        assert_eq!(*env.tls_calls.borrow(), 2);
        assert!(lines.contains(&"INFO|PERFECT".to_string()));
    }

    #[test]
    fn s2_5_the_full_depth_keeps_going() {
        let env = early_env();
        let (_, lines) = run_fake(&env, &params(4, 0, false, 3), false);
        assert_eq!(*env.tls_calls.borrow(), 4);
        assert!(!lines.contains(&"INFO|PERFECT".to_string()));
    }

    #[test]
    fn s2_5_a_strategy_that_opens_all_but_breaks_one_is_not_perfect() {
        let mut env = Fake::new(&[true, false]);
        env.tls = vec![Some(vec![false, true]), Some(vec![false, true])];
        let (_, lines) = run_fake(&env, &params(2, 0, true, 2), false);
        assert_eq!(*env.tls_calls.borrow(), 2);
        assert!(!lines.contains(&"INFO|PERFECT".to_string()));
    }

    // ------------------------------------------------------------------ S2.6

    #[test]
    fn s2_6_a_running_service_is_stopped_for_the_sweep_and_started_after_it() {
        let mut env = Fake::new(&[false, false]);
        env.service = true;
        env.tls = vec![Some(vec![true, true])];
        let (ok, lines) = run_fake(&env, &params(1, 0, false, 2), false);
        assert!(ok);
        let calls = env.calls();
        assert_eq!(calls.first().unwrap(), "stop-service");
        assert_eq!(calls.last().unwrap(), "start-service");
        assert!(
            lines.contains(&"INFO|STOPSVC".to_string())
                && lines.contains(&"INFO|STARTSVC".to_string())
        );
    }

    #[test]
    fn s2_6_the_service_is_started_again_after_a_stop_request() {
        let mut env = Fake::new(&[false, false]);
        env.service = true;
        let (ok, _) = run_fake(&env, &params(5, 0, false, 2), true);
        assert!(!ok);
        let calls = env.calls();
        assert!(!calls.iter().any(|c| c.starts_with("try-")));
        assert_eq!(calls.last().unwrap(), "start-service");
    }

    #[test]
    fn s2_6_the_service_is_started_again_after_failed_starts_of_winws() {
        let mut env = Fake::new(&[false, false]);
        env.service = true;
        let (ok, _) = run_fake(&env, &params(8, 0, false, 2), false);
        assert!(!ok);
        assert_eq!(env.calls().last().unwrap(), "start-service");
    }

    #[test]
    fn s2_6_a_stopped_service_is_left_alone() {
        let mut env = Fake::new(&[false, false]);
        env.tls = vec![Some(vec![true, true])];
        run_fake(&env, &params(1, 0, false, 2), false);
        assert!(!env.calls().iter().any(|c| c.ends_with("-service")));
    }

    #[test]
    fn s2_6_a_missing_winws_changes_nothing() {
        let mut env = Fake::new(&[false]);
        env.exists = false;
        env.service = true;
        let (ok, lines) = run_fake(&env, &params(1, 0, false, 1), false);
        assert!(!ok && env.calls().is_empty());
        assert!(lines[0].starts_with("INFO|winws2.exe"));
    }

    // ------------------------------------------------------------------ S2.7

    #[test]
    fn s2_7_five_failed_starts_in_a_row_end_the_sweep_with_a_message() {
        let env = Fake::new(&[false, false]);
        let (ok, lines) = run_fake(&env, &params(20, 0, false, 2), false);
        assert!(!ok);
        assert_eq!(*env.tls_calls.borrow(), MAX_START_FAILS);
        assert!(lines.contains(&"INFO|WINWSFAIL".to_string()));
    }

    #[test]
    fn s2_7_four_failures_then_a_success_do_not_end_the_sweep() {
        let mut env = Fake::new(&[false, false]);
        env.tls = vec![
            None,
            None,
            None,
            None,
            Some(vec![true, false]),
            None,
            None,
            None,
            None,
            Some(vec![false, false]),
        ];
        let (ok, lines) = run_fake(&env, &params(10, 0, false, 2), false);
        assert!(ok);
        assert_eq!(*env.tls_calls.borrow(), 10);
        assert!(!lines.contains(&"INFO|WINWSFAIL".to_string()));
    }

    #[test]
    fn s2_7_the_limit_is_five() {
        assert_eq!(MAX_START_FAILS, 5);
    }

    // ------------------------------------------------------------------ S2.8

    #[test]
    fn s2_8_quic_is_tested_only_when_curl_has_http3() {
        let mut env = Fake::new(&[false, false]);
        env.http3 = true;
        env.qbase = vec![false, false];
        env.tls = vec![Some(vec![false, false])];
        env.quic = vec![Some(vec![true, false]), Some(vec![false, false])];
        let (ok, lines) = run_fake(&env, &params(1, 2, false, 2), false);
        assert!(ok);
        assert_eq!(*env.quic_calls.borrow(), 2);
        assert!(lines.contains(&"QBASE|00".to_string()));
        assert!(lines.iter().any(|l| l.starts_with("RES|quic|10|--q0")));
        assert!(!lines.contains(&"INFO|NOHTTP3".to_string()));
    }

    #[test]
    fn s2_8_without_http3_no_quic_strategy_runs_and_the_user_is_told() {
        let mut env = Fake::new(&[false, false]);
        env.http3 = false;
        env.tls = vec![Some(vec![true, true])];
        let (ok, lines) = run_fake(&env, &params(1, 3, false, 2), false);
        assert!(ok);
        assert_eq!(*env.quic_calls.borrow(), 0);
        assert!(!env.calls().contains(&"test-all-quic".to_string()));
        assert!(lines.contains(&"INFO|NOHTTP3".to_string()));
        assert!(lines.contains(&"PROG|1|1".to_string()));
    }

    #[test]
    fn s2_8_the_standard_quic_rule_is_the_one_of_config_default() {
        assert_eq!(
            DEFAULT_QUIC,
            "--payload=quic_initial --lua-desync=fake:blob=fake_default_quic:repeats=6"
        );
    }

    // ------------------------------------------------------------------ S2.9

    fn sample_plan() -> Plan {
        Plan {
            blocked: names(&["a.com", "b.com", "c.com"]),
            open: 0,
            general: Some(Pick {
                args: "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5"
                    .into(),
                covers: names(&["a.com"]),
                breaks: Vec::new(),
            }),
            specifics: vec![
                Spec {
                    args: "--lua-desync=multisplit:pos=2".into(),
                    domains: names(&["b.com", "b2.com"]),
                },
                Spec {
                    args: "--lua-desync=fakedsplit:pos=1".into(),
                    domains: names(&["c.com"]),
                },
            ],
            uncovered: Vec::new(),
        }
    }

    fn profile_names(cfg: &Config) -> Vec<&str> {
        cfg.profiles.iter().map(|p| p.name.as_str()).collect()
    }

    fn filter<'a>(p: &'a Profile, id: &str) -> Option<&'a Value> {
        p.filters.iter().find(|e| e.id == id).map(|e| &e.value)
    }

    #[test]
    fn s2_9_extra_profiles_come_before_main_and_quic_comes_last() {
        let cfg = plan_to_config(&sample_plan(), Some(DEFAULT_QUIC), false);
        assert_eq!(profile_names(&cfg), ["extra-1", "extra-2", "main", "quic"]);
    }

    #[test]
    fn s2_9_each_extra_profile_is_limited_to_its_own_domains() {
        let cfg = plan_to_config(&sample_plan(), None, false);
        assert_eq!(
            filter(&cfg.profiles[0], "l.hostlist_domains"),
            Some(&Value::List(names(&["b.com", "b2.com"])))
        );
        assert_eq!(
            filter(&cfg.profiles[1], "l.hostlist_domains"),
            Some(&Value::List(names(&["c.com"])))
        );
        assert!(cfg.profiles[0]
            .steps
            .contains(&Step::Raw("--lua-desync=multisplit:pos=2".into())));
    }

    #[test]
    fn s2_9_the_main_profile_covers_all_https_traffic_with_no_domain_list() {
        let cfg = plan_to_config(&sample_plan(), None, false);
        let main = &cfg.profiles[2];
        assert_eq!(
            filter(main, "p.filter_tcp"),
            Some(&Value::Text("443".into()))
        );
        assert_eq!(
            filter(main, "p.filter_l7"),
            Some(&Value::Text("tls".into()))
        );
        for id in ["l.hostlist", "l.hostlist_domains", "l.hostlist_exclude"] {
            assert!(filter(main, id).is_none(), "{id}");
        }
        assert_eq!(main.steps[0], Step::OutRange("-d10".into()));
        assert!(main
            .steps
            .contains(&Step::Payload(vec!["tls_client_hello".into()])));
        assert!(main.steps.contains(&Step::Raw(
            "--lua-desync=fake:blob=fake_default_tls:tcp_md5".into()
        )));
    }

    #[test]
    fn s2_9_a_quic_profile_exists_only_when_one_was_chosen() {
        let with = plan_to_config(&sample_plan(), Some(DEFAULT_QUIC), false);
        let quic = with.profiles.last().unwrap();
        assert_eq!(quic.name, "quic");
        assert_eq!(
            filter(quic, "p.filter_udp"),
            Some(&Value::Text("443".into()))
        );
        assert_eq!(
            filter(quic, "p.filter_l7"),
            Some(&Value::Text("quic".into()))
        );
        assert!(quic
            .steps
            .contains(&Step::Payload(vec!["quic_initial".into()])));
        assert!(filter(quic, "l.hostlist_domains").is_none());
        let without = plan_to_config(&sample_plan(), None, false);
        assert!(!profile_names(&without).contains(&"quic"));
    }

    #[test]
    fn s2_9_a_plan_without_extras_gives_only_main() {
        let mut plan = sample_plan();
        plan.specifics.clear();
        assert_eq!(profile_names(&plan_to_config(&plan, None, false)), ["main"]);
    }

    #[test]
    fn s2_9_a_plan_without_a_main_strategy_gives_an_empty_configuration() {
        let plan = Plan {
            blocked: names(&["a.com"]),
            uncovered: names(&["a.com"]),
            ..Plan::default()
        };
        assert_eq!(
            plan_to_config(&plan, Some(DEFAULT_QUIC), false),
            Config::default()
        );
    }

    #[test]
    fn s2_9_no_profile_is_a_template_or_skipped_and_none_imports() {
        for p in plan_to_config(&sample_plan(), Some(DEFAULT_QUIC), true).profiles {
            assert!(
                !p.skip && !p.is_template && p.imports.is_empty(),
                "{}",
                p.name
            );
        }
    }

    #[test]
    fn s2_9_ipv6_adds_the_matching_ttl_parameters() {
        let plan = Plan {
            general: Some(Pick {
                args: "--lua-desync=fake:blob=fake_default_tls:ip_ttl=4".into(),
                covers: Vec::new(),
                breaks: Vec::new(),
            }),
            ..Plan::default()
        };
        let v4 = plan_to_config(&plan, None, false);
        let v6 = plan_to_config(&plan, None, true);
        let text = |c: &Config| format!("{:?}", c.profiles[0].steps);
        assert!(!text(&v4).contains("ip6_ttl"));
        assert!(text(&v6).contains("ip6_ttl"));
    }
}
