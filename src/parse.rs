//! Output line parsing: ANSI cleanup and site check results.

/// The state reported by the `probe` script: `installed=..;conf=..;service=..;version=..`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Probe {
    pub installed: bool,
    pub conf: bool,
    pub service: String,
    pub version: String,
}

/// Reads one `probe` output line. Other lines give `None`.
pub fn parse_probe(line: &str) -> Option<Probe> {
    let rest = line.trim().strip_prefix("installed=")?;
    let mut out = Probe::default();
    for part in format!("installed={rest}").split(';') {
        match part.split_once('=') {
            Some(("installed", v)) => out.installed = v == "True",
            Some(("conf", v)) => out.conf = v == "True",
            Some(("service", v)) => out.service = v.to_string(),
            Some(("version", v)) => out.version = v.to_string(),
            _ => {}
        }
    }
    Some(out)
}

/// Removes ANSI sequences and carriage returns from an output line.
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

/// One result line of the site check: `CHECK|domain|ok|ms|code`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckLine {
    pub domain: String,
    pub ok: bool,
    pub ms: u64,
    /// The HTTP status as curl printed it, three digits (`000` when there was none).
    pub code: String,
}

/// Reads one line of the check script. Anything that is not exactly five fields in this shape
/// gives `None`.
pub fn parse_check(line: &str) -> Option<CheckLine> {
    let fields: Vec<&str> = line.trim().strip_prefix("CHECK|")?.split('|').collect();
    let [domain, ok, ms, code] = fields[..] else {
        return None;
    };
    let ok = match ok {
        "1" => true,
        "0" => false,
        _ => return None,
    };
    if domain.is_empty()
        || !domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    if ms.is_empty() || ms.len() > 9 || !ms.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(CheckLine {
        domain: domain.to_string(),
        ok,
        ms: ms.parse().ok()?,
        code: code.to_string(),
    })
}

/// The sweep list a failed check produces: one unreachable domain per line.
pub fn unreachable_list(rows: &[(String, bool, u64)]) -> String {
    rows.iter()
        .filter(|r| !r.1)
        .map(|r| r.0.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// How a site is shown: its time, or "unreachable" in words.
pub fn site_time_text(ok: bool, ms: u64, en: bool) -> String {
    if ok {
        format!("{ms} {}", crate::i18n::tr(en, "мс", "ms"))
    } else {
        crate::i18n::tr(en, "не открывается", "unreachable").to_string()
    }
}

/// What a site was in the previous run, with its time. `None` when it was not checked then.
pub fn previous_text(prev: Option<(bool, u64)>, en: bool) -> Option<String> {
    let (ok, ms) = prev?;
    let was = if ok {
        format!(
            "{} {ms} {}",
            crate::i18n::tr(en, "открывался за", "opened in"),
            crate::i18n::tr(en, "мс", "ms")
        )
    } else {
        crate::i18n::tr(en, "не открывался", "was unreachable").to_string()
    };
    Some(format!(
        "{}: {was}",
        crate::i18n::tr(en, "раньше", "before")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(domain: &str, ok: bool, ms: u64, code: &str) -> CheckLine {
        CheckLine {
            domain: domain.into(),
            ok,
            ms,
            code: code.into(),
        }
    }

    #[test]
    fn s4_1_a_good_line_is_accepted_with_all_five_fields() {
        assert_eq!(
            parse_check("CHECK|youtube.com|1|230|200"),
            Some(line("youtube.com", true, 230, "200"))
        );
        assert_eq!(
            parse_check("CHECK|x.org|0|8001|000"),
            Some(line("x.org", false, 8001, "000"))
        );
        assert_eq!(
            parse_check("  CHECK|a-b.co.uk|1|0|301\r\n"),
            Some(line("a-b.co.uk", true, 0, "301"))
        );
    }

    #[test]
    fn s4_1_anything_else_is_rejected() {
        for bad in [
            "",
            "hello",
            "CHECK",
            "CHECK|",
            "CHECK|a.com|1|230",
            "CHECK|a.com|1|230|200|extra",
            "CHECK||1|230|200",
            "CHECK|a.com|2|230|200",
            "CHECK|a.com|yes|230|200",
            "CHECK|a.com|1|-5|200",
            "CHECK|a.com|1|x|200",
            "CHECK|a.com|1||200",
            "CHECK|a.com|1|1234567890|200",
            "CHECK|a.com|1|230|20",
            "CHECK|a.com|1|230|2000",
            "CHECK|a.com|1|230|abc",
            "CHECK|a com|1|230|200",
            "check|a.com|1|230|200",
            "xCHECK|a.com|1|230|200",
            "LIST|a.com",
        ] {
            assert_eq!(parse_check(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn s4_3_unreachable_sites_make_the_sweep_list() {
        let rows = vec![
            ("a.com".to_string(), true, 10),
            ("b.com".to_string(), false, 9000),
            ("c.com".to_string(), false, 8000),
        ];
        assert_eq!(unreachable_list(&rows), "b.com\nc.com");
        assert_eq!(unreachable_list(&rows[..1]), "");
        assert_eq!(unreachable_list(&[]), "");
    }

    #[test]
    fn s4_2_a_site_shows_its_time_or_unreachable_in_words() {
        assert_eq!(site_time_text(true, 230, true), "230 ms");
        assert_ne!(
            site_time_text(true, 230, false),
            site_time_text(true, 230, true)
        );
        assert_eq!(site_time_text(false, 8001, true), "unreachable");
        assert_ne!(site_time_text(false, 8001, false), "unreachable");
        assert!(!site_time_text(false, 8001, true).contains("8001"));
    }

    #[test]
    fn s4_2_the_previous_run_shows_what_the_site_was_with_its_time() {
        assert_eq!(
            previous_text(Some((true, 120)), true).as_deref(),
            Some("before: opened in 120 ms")
        );
        assert_eq!(
            previous_text(Some((false, 9000)), true).as_deref(),
            Some("before: was unreachable")
        );
        assert_eq!(previous_text(None, true), None);
        assert_ne!(
            previous_text(Some((true, 120)), false),
            previous_text(Some((true, 120)), true)
        );
    }

    #[test]
    fn ansi() {
        assert_eq!(clean_line("\u{1b}[1;32mok\u{1b}[0m\r"), "ok");
    }
}
