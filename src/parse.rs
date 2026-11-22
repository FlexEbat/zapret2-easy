//! Разбор вывода blockcheck2: из итогового отчёта достаём рабочие стратегии.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proto {
    Http,
    Tls,
    Quic,
}

impl Proto {
    pub fn label(&self) -> &'static str {
        match self {
            Proto::Http => "HTTP",
            Proto::Tls => "HTTPS (TLS)",
            Proto::Quic => "HTTP/3 (QUIC)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub proto: Proto,
    pub ipv: String,
    pub domain: String,
    /// Аргументы winws2 без имени программы.
    pub args: String,
}

/// Убирает ANSI-последовательности и возвраты каретки из строки вывода.
pub fn clean_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    for n in chars.by_ref() {
                        if n.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn proto_of(test: &str) -> Option<Proto> {
    if test.contains("http3") || test.contains("quic") {
        Some(Proto::Quic)
    } else if test.contains("https") || test.contains("tls") {
        Some(Proto::Tls)
    } else if test.contains("http") {
        Some(Proto::Http)
    } else {
        None
    }
}

fn strip_program(rest: &str) -> Option<String> {
    let rest = rest.trim();
    for prog in ["winws2", "nfqws2"] {
        if let Some(args) = rest.strip_prefix(prog) {
            let args = args.trim();
            if args.is_empty() || args.starts_with("not working") {
                return None;
            }
            return Some(args.to_string());
        }
    }
    None
}

/// Разбирает одну строку. Понимает и живую строку `!!!!! ... working strategy found ... !!!!!`,
/// и строку итогового отчёта `<тест> ipv4 <домен> : winws2 <аргументы>`.
pub fn parse_line(line: &str) -> Option<Found> {
    let line = clean_line(line);
    let line = line.trim();

    if let Some(body) = line.strip_prefix("!!!!!") {
        let body = body.trim_end_matches('!').trim();
        let (head, rest) = body.split_once(": working strategy found for ")?;
        let proto = proto_of(head)?;
        let (target, strat) = rest.split_once(" : ")?;
        let (ipv, domain) = target.split_once(' ')?;
        return Some(Found {
            proto,
            ipv: ipv.trim_start_matches("ipv").to_string(),
            domain: domain.trim().to_string(),
            args: strip_program(strat)?,
        });
    }

    let (head, strat) = line.split_once(" : ")?;
    let mut parts = head.split_whitespace();
    let test = parts.next()?;
    let ipv = parts.next()?;
    let domain = parts.next()?;
    if parts.next().is_some() || !ipv.starts_with("ipv") {
        return None;
    }
    Some(Found {
        proto: proto_of(test)?,
        ipv: ipv.trim_start_matches("ipv").to_string(),
        domain: domain.to_string(),
        args: strip_program(strat)?,
    })
}

/// Собирает все уникальные стратегии из текста.
#[cfg(test)]
pub fn parse_all(text: &str) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for line in text.lines() {
        if let Some(f) = parse_line(line) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_line() {
        let l = "!!!!! curl_test_https_tls12: working strategy found for ipv4 rutracker.org : winws2 --payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld !!!!!";
        let f = parse_line(l).unwrap();
        assert_eq!(f.proto, Proto::Tls);
        assert_eq!(f.ipv, "4");
        assert_eq!(f.domain, "rutracker.org");
        assert!(f.args.starts_with("--payload=tls_client_hello"));
        assert!(!f.args.ends_with('!'));
    }

    #[test]
    fn summary_line() {
        let l = "curl_test_http3 ipv4 rutracker.org : winws2 --payload=quic_initial --lua-desync=fake:blob=fake_default_quic:repeats=6";
        let f = parse_line(l).unwrap();
        assert_eq!(f.proto, Proto::Quic);
        assert_eq!(f.args, "--payload=quic_initial --lua-desync=fake:blob=fake_default_quic:repeats=6");
    }

    #[test]
    fn negative_lines() {
        assert!(parse_line("curl_test_https_tls12 ipv4 rutracker.org : winws2 not working").is_none());
        assert!(parse_line("curl_test_https_tls12 ipv4 rutracker.org : working without bypass").is_none());
        assert!(parse_line("* SUMMARY").is_none());
    }

    #[test]
    fn ansi_and_dedup() {
        let l = "\u{1b}[1;32m!!!!! curl_test_https_tls12: working strategy found for ipv4 a.org : winws2 --lua-desync=x !!!!!\u{1b}[0m\r";
        let text = format!("{l}\n{l}\n");
        assert_eq!(parse_all(&text).len(), 1);
    }
}
