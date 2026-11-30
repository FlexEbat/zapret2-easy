//! Подбор стратегий: перебор кандидатов из каталога zapret2 (blockcheck2.d), запуск winws2 и проверка
//! широкого набора доменов. Затем план покрытия: минимум стратегий, которые вместе открывают всё.

use crate::cmds;
use crate::runner::{Msg, Task};
use crate::settings::AppSettings;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

// ------------------------------------------------------------------ кандидаты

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

/// Кандидаты для HTTPS в порядке убывания «ходовости». Уровни: 0 — очень быстро ... 3 — полностью.
pub fn tls_candidates(level: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();

    // уровень 0: самые ходовые связки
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

    // уровень 1: все простые разрезы, подделки с основными искажениями, syndata, oob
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

    // уровень 2: TTL, autottl, остальные искажения, faked-разрезы, hostfakesplit, seqovl, wssize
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

    // уровень 3: полный перебор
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

/// Кандидаты для QUIC (HTTP/3).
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

/// Грубая оценка длительности: в среднем 6 секунд на стратегию.
pub fn estimate_secs(n: usize) -> usize {
    n * 6
}

// ------------------------------------------------------------------ план покрытия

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
    /// Сайты, которые закрыты без обхода.
    pub blocked: Vec<String>,
    /// Сколько сайтов открывается и без обхода.
    pub open: usize,
    /// Основная стратегия для всего трафика.
    pub general: Option<Pick>,
    /// Дополнительные стратегии для доменов, которые основная не открывает.
    pub specifics: Vec<Spec>,
    /// Домены, которые не открыл ни один вариант.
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

/// Лучший вариант для QUIC: открывает больше всего недоступных по QUIC доменов.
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

// ------------------------------------------------------------------ выполнение

pub struct Params {
    pub s: AppSettings,
    pub domains: Vec<String>,
    pub tls: Vec<String>,
    pub quic: Vec<String>,
    pub stop_early: bool,
}

#[cfg(windows)]
const NULL: &str = "NUL";
#[cfg(not(windows))]
const NULL: &str = "/dev/null";
#[cfg(windows)]
const CURL: &str = "curl.exe";
#[cfg(not(windows))]
const CURL: &str = "curl";

fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn curl_ok(domain: &str, http3: bool) -> bool {
    let mut cmd = Command::new(CURL);
    cmd.args(["-s", "-o", NULL, "-4", "--connect-timeout", "4", "-m", "8"]);
    if http3 {
        cmd.arg("--http3-only");
    }
    cmd.arg(format!("https://{domain}/"))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// Проверяет все домены параллельно, порциями по 32.
fn test_all(domains: &[String], http3: bool) -> Vec<bool> {
    let mut out = Vec::with_capacity(domains.len());
    for chunk in domains.chunks(32) {
        let part: Vec<bool> = std::thread::scope(|sc| {
            let hs: Vec<_> = chunk
                .iter()
                .map(|d| sc.spawn(move || curl_ok(d, http3)))
                .collect();
            hs.into_iter().map(|h| h.join().unwrap_or(false)).collect()
        });
        out.extend(part);
    }
    out
}

fn curl_has_http3() -> bool {
    let mut cmd = Command::new(CURL);
    cmd.arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide(&mut cmd);
    cmd.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("HTTP3"))
        .unwrap_or(false)
}

fn sc(args: &[&str]) -> String {
    let mut cmd = Command::new("sc.exe");
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::null());
    hide(&mut cmd);
    cmd.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn kill_winws() {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/F", "/IM", "winws2.exe", "/T"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    let _ = cmd.status();
}

/// Запускает winws2 с одной стратегией, проверяет домены, останавливает. None, если winws2 не стартовал.
fn try_strategy(p: &Params, args: &str, quic: bool, http3: bool) -> Option<Vec<bool>> {
    let conf = cmds::sweep_conf(&p.s, args, quic);
    let path = std::env::temp_dir().join("zapret2-easy-sweep.conf");
    std::fs::write(&path, conf).ok()?;
    let mut cmd = Command::new(cmds::winws_exe(&p.s));
    cmd.arg(format!("@{}", path.to_string_lossy()))
        .current_dir(cmds::winws_dir(&p.s))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    std::thread::sleep(Duration::from_millis(1600));
    if let Ok(Some(_)) = child.try_wait() {
        return None;
    }
    let res = test_all(&p.domains, http3);
    let _ = child.kill();
    let _ = child.wait();
    kill_winws();
    Some(res)
}

fn bits(v: &[bool]) -> String {
    v.iter().map(|b| if *b { '1' } else { '0' }).collect()
}

pub fn parse_bits(s: &str) -> Vec<bool> {
    s.chars().map(|c| c == '1').collect()
}

/// Основной цикл. Результаты уходят в интерфейс строками `BASE|`, `RES|`, `PROG|`, `INFO|`.
pub fn run(p: Params, tx: Sender<Msg>, stop: Arc<AtomicBool>, ctx: eframe::egui::Context) -> bool {
    let send = |line: String| {
        let _ = tx.send(Msg::Line(Task::Sweep, line));
        ctx.request_repaint();
    };
    let exe = cmds::winws_exe(&p.s);
    if !std::path::Path::new(&exe).exists() && cfg!(windows) {
        send("INFO|winws2.exe not found".into());
        return false;
    }

    let service_running = sc(&["query", "winws2"]).contains("RUNNING");
    if service_running {
        send("INFO|STOPSVC".into());
        sc(&["stop", "winws2"]);
        std::thread::sleep(Duration::from_secs(2));
    }
    kill_winws();

    send("INFO|BASELINE".into());
    let base = test_all(&p.domains, false);
    send(format!("BASE|{}", bits(&base)));
    let blocked = base.iter().filter(|b| !**b).count();
    let mut ok_run = true;
    if blocked == 0 {
        send("INFO|NOBLOCK".into());
    } else {
        let http3 = !p.quic.is_empty() && curl_has_http3();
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
            match try_strategy(&p, args, false, false) {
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
                    if fails >= 5 {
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
            // для QUIC своя «база»: что не открывается по HTTP/3 без обхода
            let qbase = test_all(&p.domains, true);
            send(format!("QBASE|{}", bits(&qbase)));
            for args in &p.quic {
                if stop.load(Ordering::Relaxed) {
                    ok_run = false;
                    break;
                }
                if let Some(res) = try_strategy(&p, args, true, true) {
                    if (0..res.len()).any(|i| !qbase[i] && res[i]) {
                        send(format!("RES|quic|{}|{}", bits(&res), args));
                    }
                }
                done += 1;
                send(format!("PROG|{done}|{total}"));
            }
        }
    }
    kill_winws();
    if service_running {
        sc(&["start", "winws2"]);
        send("INFO|STARTSVC".into());
    }
    ok_run
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(args: &str, ok: &[bool]) -> SweepRes {
        SweepRes {
            args: args.into(),
            ok: ok.to_vec(),
        }
    }

    #[test]
    fn candidates_grow_and_are_unique() {
        let n: Vec<usize> = (0..4).map(|l| tls_candidates(l).len()).collect();
        assert!(
            n[0] >= 12 && n[0] < n[1] && n[1] < n[2] && n[2] < n[3],
            "{n:?}"
        );
        for l in 0..4 {
            let v = tls_candidates(l);
            let mut s = v.clone();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), v.len());
        }
        assert!(tls_candidates(0)[0].contains("fake_default_tls:tcp_md5"));
        assert!(quic_candidates(0).len() < quic_candidates(2).len());
    }

    #[test]
    fn plan_single_strategy_covers_all() {
        let d: Vec<String> = ["a.com", "b.com", "c.com"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        let base = [true, false, false];
        let plan = build_plan(
            &d,
            &base,
            &[
                r("--s1", &[true, true, true]),
                r("--s2", &[true, true, false]),
            ],
        );
        let g = plan.general.unwrap();
        assert_eq!(g.args, "--s1");
        assert!(plan.specifics.is_empty() && plan.uncovered.is_empty());
        assert_eq!(plan.open, 1);
    }

    #[test]
    fn plan_uses_specifics_and_penalizes_breakage() {
        let d: Vec<String> = ["a.com", "b.com", "c.com", "d.com"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        let base = [true, false, false, false];
        // s1 открывает b и c, но ломает a; s2 открывает b и c, не ломает; s3 открывает только d
        let res = [
            r("--s1", &[false, true, true, false]),
            r("--s2", &[true, true, true, false]),
            r("--s3", &[true, false, false, true]),
        ];
        let plan = build_plan(&d, &base, &res);
        assert_eq!(plan.general.as_ref().unwrap().args, "--s2");
        assert_eq!(plan.specifics.len(), 1);
        assert_eq!(plan.specifics[0].args, "--s3");
        assert_eq!(plan.specifics[0].domains, vec!["d.com".to_string()]);
        assert!(plan.uncovered.is_empty());
    }

    #[test]
    fn plan_nothing_blocked_or_nothing_works() {
        let d: Vec<String> = ["a.com".to_string(), "b.com".to_string()].to_vec();
        assert!(build_plan(&d, &[true, true], &[]).general.is_none());
        let p = build_plan(&d, &[false, false], &[r("--s", &[false, false])]);
        assert!(p.general.is_none());
        assert_eq!(p.uncovered.len(), 2);
    }

    #[test]
    fn quic_best() {
        let base = [false, false, true];
        assert_eq!(
            best_quic(
                &base,
                &[
                    r("--a", &[true, false, true]),
                    r("--b", &[true, true, true])
                ]
            )
            .as_deref(),
            Some("--b")
        );
    }

    #[test]
    fn bits_roundtrip() {
        assert_eq!(
            parse_bits(&bits(&[true, false, true])),
            vec![true, false, true]
        );
    }
}
