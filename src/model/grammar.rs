//! Grammars of the setting kinds (section 8). Pure functions.

use super::validate::ErrorCode;

const MAX_DIGITS: usize = 9;

fn number(s: &str) -> Option<u64> {
    if s.is_empty() || s.len() > MAX_DIGITS || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

// ---------------------------------------------------------------- ports

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortItem {
    Any,
    One(u16),
    Range(u16, u16),
}

/// One chip of the port editor: an item, optionally negated with `~` ("all except").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortChip {
    pub except: bool,
    pub item: PortItem,
}

fn port(s: &str) -> Option<u16> {
    number(s)
        .filter(|n| (1..=65535).contains(n))
        .and_then(|n| u16::try_from(n).ok())
}

pub fn parse_ports(s: &str) -> Result<Vec<PortChip>, ErrorCode> {
    let mut out = Vec::new();
    for raw in s.split(',') {
        let (except, body) = match raw.strip_prefix('~') {
            Some(rest) => (true, rest),
            None => (false, raw),
        };
        let item = if body == "*" {
            PortItem::Any
        } else if let Some((a, b)) = body.split_once('-') {
            match (port(a), port(b)) {
                (Some(a), Some(b)) if a <= b => PortItem::Range(a, b),
                _ => return Err(ErrorCode::BadPort),
            }
        } else {
            PortItem::One(port(body).ok_or(ErrorCode::BadPort)?)
        };
        out.push(PortChip { except, item });
    }
    Ok(out)
}

pub fn format_ports(chips: &[PortChip]) -> String {
    let parts: Vec<String> = chips
        .iter()
        .map(|c| {
            let body = match c.item {
                PortItem::Any => "*".to_string(),
                PortItem::One(p) => p.to_string(),
                PortItem::Range(a, b) => format!("{a}-{b}"),
            };
            if c.except {
                format!("~{body}")
            } else {
                body
            }
        })
        .collect();
    parts.join(",")
}

// ------------------------------------------------------------- counters

/// Counter mode letters: `n` packet number, `d` data packet number, `b` byte position,
/// `s` sequence, `p` upper sequence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Packet,
    DataPacket,
    Byte,
    Seq,
    UpperSeq,
}

impl Mode {
    fn letter(self) -> char {
        match self {
            Mode::Packet => 'n',
            Mode::DataPacket => 'd',
            Mode::Byte => 'b',
            Mode::Seq => 's',
            Mode::UpperSeq => 'p',
        }
    }

    fn from_letter(c: char) -> Option<Mode> {
        match c {
            'n' => Some(Mode::Packet),
            'd' => Some(Mode::DataPacket),
            'b' => Some(Mode::Byte),
            's' => Some(Mode::Seq),
            'p' => Some(Mode::UpperSeq),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Point {
    pub mode: Mode,
    pub n: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Counter {
    /// `a`: always.
    Always,
    /// `x`: never.
    Never,
    /// `mX`
    At(Point),
    /// `mX-mY`, `-mY` or `mX-`; at least one end exists.
    Dash(Option<Point>, Option<Point>),
    /// `mX<mY` or `<mY`.
    Less(Option<Point>, Point),
}

fn point(s: &str) -> Option<Point> {
    let mut chars = s.chars();
    let mode = Mode::from_letter(chars.next()?)?;
    let n = u32::try_from(number(chars.as_str())?).ok()?;
    Some(Point { mode, n })
}

/// Both ends must be ordered when they use the same mode; ends in different modes are not comparable.
fn ordered(a: Point, b: Point) -> bool {
    a.mode != b.mode || a.n <= b.n
}

pub fn parse_counter(s: &str) -> Result<Counter, ErrorCode> {
    let bad = ErrorCode::BadCounter;
    match s {
        "a" => return Ok(Counter::Always),
        "x" => return Ok(Counter::Never),
        _ => {}
    }
    if let Some((l, r)) = s.split_once('<') {
        let right = point(r).ok_or(bad)?;
        if l.is_empty() {
            return Ok(Counter::Less(None, right));
        }
        let left = point(l).ok_or(bad)?;
        return if ordered(left, right) {
            Ok(Counter::Less(Some(left), right))
        } else {
            Err(bad)
        };
    }
    if let Some((l, r)) = s.split_once('-') {
        return match (l.is_empty(), r.is_empty()) {
            (true, false) => Ok(Counter::Dash(None, Some(point(r).ok_or(bad)?))),
            (false, true) => Ok(Counter::Dash(Some(point(l).ok_or(bad)?), None)),
            (false, false) => {
                let (left, right) = (point(l).ok_or(bad)?, point(r).ok_or(bad)?);
                if ordered(left, right) {
                    Ok(Counter::Dash(Some(left), Some(right)))
                } else {
                    Err(bad)
                }
            }
            (true, true) => Err(bad),
        };
    }
    point(s).map(Counter::At).ok_or(bad)
}

fn fmt_point(p: Point) -> String {
    format!("{}{}", p.mode.letter(), p.n)
}

pub fn format_counter(c: &Counter) -> String {
    let opt = |p: &Option<Point>| p.map(fmt_point).unwrap_or_default();
    match c {
        Counter::Always => "a".into(),
        Counter::Never => "x".into(),
        Counter::At(p) => fmt_point(*p),
        Counter::Dash(a, b) => format!("{}-{}", opt(a), opt(b)),
        Counter::Less(a, b) => format!("{}<{}", opt(a), fmt_point(*b)),
    }
}

// -------------------------------------------------------------- markers

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    Method,
    Host,
    EndHost,
    Sld,
    EndSld,
    MidSld,
    SniExt,
    ExtLen,
}

const ANCHORS: [(Anchor, &str); 8] = [
    (Anchor::Method, "method"),
    (Anchor::Host, "host"),
    (Anchor::EndHost, "endhost"),
    (Anchor::Sld, "sld"),
    (Anchor::EndSld, "endsld"),
    (Anchor::MidSld, "midsld"),
    (Anchor::SniExt, "sniext"),
    (Anchor::ExtLen, "extlen"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Marker {
    /// A byte position, negative counts from the end.
    Abs(i64),
    /// A named place in the request with an offset in bytes.
    Rel(Anchor, i64),
}

pub fn parse_marker(s: &str) -> Result<Marker, ErrorCode> {
    let bad = ErrorCode::BadMarker;
    if let Some(digits) = s.strip_prefix('-') {
        if let Some(n) = number(digits) {
            return Ok(Marker::Abs(-i64::try_from(n).map_err(|_| bad)?));
        }
    }
    if let Some(n) = number(s) {
        return Ok(Marker::Abs(i64::try_from(n).map_err(|_| bad)?));
    }
    let split = s.find(['+', '-']).unwrap_or(s.len());
    let (name, tail) = s.split_at(split);
    let anchor = ANCHORS
        .iter()
        .find(|(_, n)| *n == name)
        .map(|(a, _)| *a)
        .ok_or(bad)?;
    if tail.is_empty() {
        return Ok(Marker::Rel(anchor, 0));
    }
    let n = i64::try_from(number(&tail[1..]).ok_or(bad)?).map_err(|_| bad)?;
    Ok(Marker::Rel(
        anchor,
        if tail.starts_with('-') { -n } else { n },
    ))
}

pub fn format_marker(m: &Marker) -> String {
    match m {
        Marker::Abs(n) => n.to_string(),
        Marker::Rel(a, off) => {
            let name = ANCHORS
                .iter()
                .find(|(x, _)| x == a)
                .map(|(_, n)| *n)
                .unwrap_or_default();
            match off {
                0 => name.to_string(),
                o if *o > 0 => format!("{name}+{o}"),
                o => format!("{name}{o}"),
            }
        }
    }
}

/// A comma list of markers. Duplicates are accepted in input and removed in output.
pub fn parse_markers(s: &str) -> Result<Vec<Marker>, ErrorCode> {
    let mut out: Vec<Marker> = Vec::new();
    for part in s.split(',') {
        let m = parse_marker(part)?;
        if !out.contains(&m) {
            out.push(m);
        }
    }
    Ok(out)
}

pub fn format_markers(ms: &[Marker]) -> String {
    ms.iter().map(format_marker).collect::<Vec<_>>().join(",")
}

// ------------------------------------------------------------- integers

/// `Int`: ASCII digits, a leading `-` only when the minimum is negative, no leading zeros, no `-0`.
pub fn parse_int(s: &str, min: i64, max: i64) -> Result<i64, ErrorCode> {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let well_formed = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits.len() == 1 || !digits.starts_with('0'))
        && !(neg && (digits == "0" || min >= 0));
    if !well_formed {
        return Err(ErrorCode::NotInteger);
    }
    if digits.len() > 18 {
        return Err(ErrorCode::OutOfRange);
    }
    let n: i64 = digits.parse().map_err(|_| ErrorCode::NotInteger)?;
    let v = if neg { -n } else { n };
    if (min..=max).contains(&v) {
        Ok(v)
    } else {
        Err(ErrorCode::OutOfRange)
    }
}

fn byte(s: &str) -> Option<u8> {
    number(s).and_then(|n| u8::try_from(n).ok())
}

/// `IcmpList`: `*`, `T` or `T:C`, each number 0..=255.
pub fn check_icmp(s: &str) -> Result<(), ErrorCode> {
    for item in s.split(',') {
        let ok = item == "*"
            || match item.split_once(':') {
                Some((t, c)) => byte(t).is_some() && byte(c).is_some(),
                None => byte(item).is_some(),
            };
        if !ok {
            return Err(ErrorCode::BadIcmp);
        }
    }
    Ok(())
}

/// `IpProtoList`: `*` or numbers 0..=255.
pub fn check_ipproto(s: &str) -> Result<(), ErrorCode> {
    if s.split(',').all(|i| i == "*" || byte(i).is_some()) {
        Ok(())
    } else {
        Err(ErrorCode::BadIpProto)
    }
}

// ---------------------------------------------------------- hex, names

/// `Hex`: `0x` and an even number (1..=4096 digits, so at least one byte) of hexadecimal digits.
pub fn check_hex(s: &str) -> Result<(), ErrorCode> {
    let digits = s.strip_prefix("0x").ok_or(ErrorCode::BadHex)?;
    let ok = !digits.is_empty()
        && digits.len() <= 4096
        && digits.len() % 2 == 0
        && digits.bytes().all(|b| b.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(ErrorCode::BadHex)
    }
}

const LUA_WORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// `Ident`: a Lua variable name that is not a reserved word.
pub fn check_ident(s: &str) -> Result<(), ErrorCode> {
    let mut chars = s.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let ok = first_ok
        && s.chars().count() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !LUA_WORDS.contains(&s);
    if ok {
        Ok(())
    } else {
        Err(ErrorCode::BadIdent)
    }
}

/// `Path` text: not empty, no double quote and no vertical bar.
pub fn check_path(s: &str) -> Result<(), ErrorCode> {
    if s.is_empty() || s.contains(['"', '|']) {
        Err(ErrorCode::BadPath)
    } else {
        Ok(())
    }
}

/// `BlobSpec`: `name:0xHEX`, `name:@path` or `name:+N@path`.
pub fn check_blob(s: &str) -> Result<(), ErrorCode> {
    let bad = ErrorCode::BadBlob;
    let (name, source) = s.split_once(':').ok_or(bad)?;
    check_ident(name).map_err(|_| bad)?;
    if source.starts_with("0x") {
        return check_hex(source).map_err(|_| bad);
    }
    let (offset, path) = source.split_once('@').ok_or(bad)?;
    let offset_ok = match offset.strip_prefix('+') {
        Some(n) => number(n).is_some(),
        None => offset.is_empty(),
    };
    if offset_ok && check_path(path).is_ok() {
        Ok(())
    } else {
        Err(bad)
    }
}

// ------------------------------------------------------------- domains

fn labels_ok(labels: &[&str]) -> bool {
    labels.iter().all(|l| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// One domain item: optional `^` and `!` marks in any order, then a lower-cased domain.
/// A single label is accepted only as a suffix typed with a leading dot, such as `.com`.
/// Returns the item in lower case.
pub fn parse_domain(item: &str) -> Result<String, ErrorCode> {
    let bad = ErrorCode::BadDomain;
    let lower = item.to_lowercase();
    let name = lower.trim_start_matches(['^', '!']);
    let marks = lower.len() - name.len();
    if marks > 2
        || lower[..marks].matches('^').count() > 1
        || lower[..marks].matches('!').count() > 1
    {
        return Err(bad);
    }
    let (suffix, body) = match name.strip_prefix('.') {
        Some(rest) => (true, rest),
        None => (false, name),
    };
    let labels: Vec<&str> = body.split('.').collect();
    let enough = labels.len() >= 2 || suffix;
    if body.len() > 253 || !enough || !labels_ok(&labels) {
        return Err(bad);
    }
    Ok(lower)
}

/// A comma list of domains. Text after `#` in an item is a comment; empty items are dropped.
pub fn parse_domains(s: &str) -> Result<Vec<String>, ErrorCode> {
    let mut out = Vec::new();
    for raw in s.split(',') {
        let item = raw.split('#').next().unwrap_or("").trim();
        if !item.is_empty() {
            out.push(parse_domain(item)?);
        }
    }
    Ok(out)
}

// ------------------------------------------------------------ addresses

/// A comma list of IPv4 or IPv6 addresses, each with an optional `/prefix`.
pub fn parse_ips(s: &str) -> Result<Vec<String>, ErrorCode> {
    let bad = ErrorCode::BadAddress;
    let mut out = Vec::new();
    for item in s.split(',') {
        let (addr, prefix) = match item.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (item, None),
        };
        let ip: std::net::IpAddr = addr.parse().map_err(|_| bad)?;
        if let Some(p) = prefix {
            let max = if ip.is_ipv4() { 32 } else { 128 };
            let n = number(p).filter(|_| p.len() == 1 || !p.starts_with('0'));
            if !n.is_some_and(|n| n <= max) {
                return Err(bad);
            }
        }
        out.push(item.to_string());
    }
    Ok(out)
}

// ---------------------------------------------------- timeouts and misc

/// `Timeouts`: `S:E:F` or `S:E:F:U`, each 0..=86400.
pub fn check_timeouts(s: &str) -> Result<(), ErrorCode> {
    let parts: Vec<&str> = s.split(':').collect();
    let ok = (parts.len() == 3 || parts.len() == 4)
        && parts.iter().all(|p| number(p).is_some_and(|n| n <= 86400));
    if ok {
        Ok(())
    } else {
        Err(ErrorCode::BadTimeouts)
    }
}

/// `AutoTtl`: `delta,min-max`.
pub fn check_autottl(s: &str) -> Result<(), ErrorCode> {
    let bad = ErrorCode::BadAutoTtl;
    let (delta, range) = s.split_once(',').ok_or(bad)?;
    parse_int(delta, -255, 255).map_err(|_| bad)?;
    let (lo, hi) = range.split_once('-').ok_or(bad)?;
    let lo = parse_int(lo, 1, 255).map_err(|_| bad)?;
    let hi = parse_int(hi, 1, 255).map_err(|_| bad)?;
    if lo <= hi {
        Ok(())
    } else {
        Err(bad)
    }
}

/// `IfIndex`: `N` or `N.M`, each at most 6 ASCII digits.
pub fn check_ifindex(s: &str) -> Result<(), ErrorCode> {
    let ok = s
        .split('.')
        .all(|p| (1..=6).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
        && s.split('.').count() <= 2;
    if ok {
        Ok(())
    } else {
        Err(ErrorCode::NotInteger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_10_ports_round_trip() {
        for s in [
            "443",
            "80,443,500-1000",
            "*",
            "~80",
            "~1-1024,8443",
            "1-65535",
            "65535",
        ] {
            let chips = parse_ports(s).unwrap();
            assert_eq!(format_ports(&chips), s);
            assert_eq!(parse_ports(&format_ports(&chips)).unwrap(), chips);
        }
    }

    #[test]
    fn s0a_10_ports_reject_bad_input() {
        for s in [
            "",
            "0",
            "65536",
            "80,",
            ",80",
            "a",
            "10-5",
            "-5",
            "5-",
            "~",
            "~~80",
            "80-90-100",
            "1234567890",
            "+80",
            "8 0",
        ] {
            assert_eq!(parse_ports(s), Err(ErrorCode::BadPort), "{s:?}");
        }
    }

    #[test]
    fn s0a_10_counters_round_trip() {
        for s in [
            "a", "x", "d10", "-d10", "n2-n5", "s1<d3", "<d3", "d5-", "b0", "p7<p9",
        ] {
            let c = parse_counter(s).unwrap();
            assert_eq!(format_counter(&c), s);
            assert_eq!(parse_counter(&format_counter(&c)).unwrap(), c);
        }
    }

    #[test]
    fn s0a_10_counters_reject_bad_input() {
        for s in [
            "",
            "-",
            "<",
            "z1",
            "d",
            "d-1",
            "d5-d3",
            "p9<p7",
            "d1<",
            "n1-n2-n3",
            "d1.5",
            "aa",
            "A",
            "d1234567890",
            "d1<d2<d3",
        ] {
            assert_eq!(parse_counter(s), Err(ErrorCode::BadCounter), "{s:?}");
        }
    }

    #[test]
    fn s0a_10_counter_ends_in_different_modes_are_not_compared() {
        assert_eq!(
            parse_counter("s5<d3").map(|c| format_counter(&c)),
            Ok("s5<d3".into())
        );
    }

    #[test]
    fn s0a_10_markers_round_trip() {
        for s in [
            "2",
            "-5",
            "method",
            "host+2",
            "midsld",
            "sniext-1",
            "endsld+10",
            "0",
            "extlen",
        ] {
            let m = parse_marker(s).unwrap();
            assert_eq!(format_marker(&m), s);
            assert_eq!(parse_marker(&format_marker(&m)).unwrap(), m);
        }
    }

    #[test]
    fn s0a_10_markers_reject_bad_input() {
        for s in [
            "",
            "+",
            "-",
            "foo",
            "host+",
            "host++1",
            "host+a",
            "+5",
            "host 1",
            "1.5",
            "--5",
            "hostx",
            "host+1234567890",
        ] {
            assert_eq!(parse_marker(s), Err(ErrorCode::BadMarker), "{s:?}");
        }
    }

    #[test]
    fn s0a_10_marker_zero_offset_is_written_without_suffix() {
        assert_eq!(
            parse_marker("host+0").map(|m| format_marker(&m)),
            Ok("host".into())
        );
    }

    #[test]
    fn s0a_10_marker_list_drops_duplicates_in_output() {
        let ms = parse_markers("1,midsld,1,host+0,host").unwrap();
        assert_eq!(format_markers(&ms), "1,midsld,host");
        assert_eq!(parse_markers("1,,2"), Err(ErrorCode::BadMarker));
        assert_eq!(parse_markers(""), Err(ErrorCode::BadMarker));
    }
}
