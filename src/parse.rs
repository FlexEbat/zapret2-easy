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

/// A site check line: `CHECK|domain|1|ms|code`.
pub fn parse_check(line: &str) -> Option<(String, bool, u64)> {
    let mut it = line.trim().strip_prefix("CHECK|")?.split('|');
    let d = it.next()?.to_string();
    let ok = it.next()? == "1";
    let ms = it.next()?.parse().ok()?;
    Some((d, ok, ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_line() {
        assert_eq!(
            parse_check("CHECK|youtube.com|1|230|200"),
            Some(("youtube.com".into(), true, 230))
        );
        assert_eq!(
            parse_check("CHECK|x.org|0|8001|000").map(|c| c.1),
            Some(false)
        );
        assert!(parse_check("hello").is_none());
    }

    #[test]
    fn ansi() {
        assert_eq!(clean_line("\u{1b}[1;32mok\u{1b}[0m\r"), "ok");
    }
}
