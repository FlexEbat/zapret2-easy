//! Document check of section 17. Reads `tech.md` and the project documents in the current folder.
//! The mode comes from the `Localization` line of `tech.md`: `deferred` or `enabled`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// Source documents of section 17. Translations live next to them as `NAME.<language>.md`.
const DOCUMENTS: [&str; 5] = [
    "tech.md",
    "README.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "CHANGELOG.md",
];
const LANGUAGES: [&str; 1] = ["ru"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Deferred,
    Enabled,
}

/// Reads the mode from the line `**Localization: deferred**`.
pub fn parse_mode(tech: &str) -> Result<Mode, String> {
    let line = tech
        .lines()
        .map(|l| l.trim().trim_matches('*').trim())
        .find(|l| l.starts_with("Localization:"))
        .ok_or("tech.md has no `Localization` line")?;
    match line["Localization:".len()..].trim() {
        "deferred" => Ok(Mode::Deferred),
        "enabled" => Ok(Mode::Enabled),
        other => Err(format!(
            "`Localization: {other}` is not `deferred` or `enabled`"
        )),
    }
}

// ----------------------------------------------------------------------------- SHA-256

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// The first 12 hex characters of the SHA-256 of the text with `\r\n` replaced by `\n`.
pub fn source_hash(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    sha256(normalized.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ----------------------------------------------------------------------------- structure

/// Heading levels in order, ignoring lines inside code blocks.
pub fn heading_levels(text: &str) -> Vec<usize> {
    let mut in_code = false;
    let mut levels = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code {
            let hashes = line.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
                levels.push(hashes);
            }
        }
    }
    levels
}

/// Number of fenced code blocks (opening fences).
pub fn code_blocks(text: &str) -> usize {
    text.lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count()
        / 2
}

fn version_line(text: &str) -> Option<&str> {
    text.lines()
        .find(|l| l.starts_with("**Version:"))
        .map(str::trim)
}

fn header_hash(translation: &str) -> Option<(String, String)> {
    let first = translation.lines().next()?.trim();
    let inner = first
        .strip_prefix("<!-- i18n-source:")?
        .strip_suffix("-->")?
        .trim();
    let (name, hash) = inner.split_once(" sha256:")?;
    Some((name.trim().to_string(), hash.trim().to_string()))
}

fn placeholder_problems(name: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    if text.contains("{{") {
        found.push(format!("{name}: contains two opening braces in a row"));
    }
    if text.lines().any(|l| l.starts_with("TEMPLATE:")) {
        found.push(format!("{name}: has a line that starts with `TEMPLATE:`"));
    }
    found
}

/// Checks the documents. `files` maps a file name to its text; missing files are absent from the map.
pub fn check(files: &BTreeMap<String, String>) -> Vec<String> {
    let Some(tech) = files.get("tech.md") else {
        return vec!["tech.md is missing".into()];
    };
    let mut problems = Vec::new();
    let mode = match parse_mode(tech) {
        Ok(mode) => Some(mode),
        Err(e) => {
            problems.push(e);
            None
        }
    };
    for name in DOCUMENTS {
        if let Some(text) = files.get(name) {
            problems.extend(placeholder_problems(name, text));
        }
    }
    if mode != Some(Mode::Enabled) {
        return problems;
    }
    for name in DOCUMENTS {
        let Some(source) = files.get(name) else {
            problems.push(format!("{name}: the source document is missing"));
            continue;
        };
        for lang in LANGUAGES {
            let translated = name.replace(".md", &format!(".{lang}.md"));
            let Some(translation) = files.get(&translated) else {
                problems.push(format!("{translated}: the translation is missing"));
                continue;
            };
            match header_hash(translation) {
                None => problems.push(format!("{translated}: the first line is not `<!-- i18n-source: {name} sha256:<12 hex> -->`")),
                Some((src, hash)) => {
                    if src != name {
                        problems.push(format!("{translated}: the header names `{src}` instead of `{name}`"));
                    }
                    if hash != source_hash(source) {
                        problems.push(format!("{translated}: the hash in the header is stale, the source `{name}` changed"));
                    }
                }
            }
            if heading_levels(source) != heading_levels(translation) {
                problems.push(format!(
                    "{translated}: the heading structure differs from {name}"
                ));
            }
            if code_blocks(source) != code_blocks(translation) {
                problems.push(format!(
                    "{translated}: the number of code blocks differs from {name}"
                ));
            }
            if name == "tech.md" && version_line(source) != version_line(translation) {
                problems.push(format!(
                    "{translated}: the version line differs from {name}"
                ));
            }
        }
    }
    problems
}

/// Reads the documents in `root` and checks them. Returns the exit code.
fn run(root: &Path, err: &mut dyn Write) -> i32 {
    let mut files = BTreeMap::new();
    for name in DOCUMENTS {
        for lang in LANGUAGES {
            for file in [
                name.to_string(),
                name.replace(".md", &format!(".{lang}.md")),
            ] {
                if let Ok(text) = std::fs::read_to_string(root.join(&file)) {
                    files.insert(file, text);
                }
            }
        }
    }
    let problems = check(&files);
    for p in &problems {
        let _ = writeln!(err, "check-docs: {p}");
    }
    i32::from(!problems.is_empty())
}

fn main() {
    std::process::exit(run(Path::new("."), &mut std::io::stderr()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const TECH: &str = "# T\n\n**Version: v1** (2026-11-23)\n\n**Localization: enabled**\n\n## A\n\n```\ncode\n```\n\n### B\n";

    fn translation(source: &str, body: &str) -> String {
        format!(
            "<!-- i18n-source: tech.md sha256:{} -->\n{body}",
            source_hash(source)
        )
    }

    fn with(files: &[(&str, &str)]) -> BTreeMap<String, String> {
        files
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// A complete enabled set: every source plus its translation.
    fn enabled_set() -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        m.insert("tech.md".into(), TECH.to_string());
        m.insert("tech.ru.md".into(), translation(TECH, "# T-ru\n\n**Version: v1** (2026-11-23)\n\n**Localization: enabled**\n\n## A-ru\n\n```\ncode\n```\n\n### B-ru\n"));
        for name in ["README", "CONTRIBUTING", "SECURITY", "CHANGELOG"] {
            let src = format!("# {name}\n\n## One\n");
            m.insert(
                format!("{name}.ru.md"),
                format!(
                    "<!-- i18n-source: {name}.md sha256:{} -->\n# {name}\n\n## One-ru\n",
                    source_hash(&src)
                ),
            );
            m.insert(format!("{name}.md"), src);
        }
        m
    }

    #[test]
    fn s0b_2_reads_both_modes() {
        assert_eq!(parse_mode("**Localization: deferred**"), Ok(Mode::Deferred));
        assert_eq!(
            parse_mode("x\n**Localization: enabled**\ny"),
            Ok(Mode::Enabled)
        );
        assert_eq!(parse_mode("Localization: deferred"), Ok(Mode::Deferred));
    }

    #[test]
    fn s0b_2_any_other_mode_value_is_an_error() {
        for value in ["maybe", "", "Deferred", "enabled now", "on"] {
            let err = parse_mode(&format!("**Localization: {value}**")).unwrap_err();
            assert!(
                err.contains("not `deferred` or `enabled`"),
                "{value:?}: {err}"
            );
        }
        assert!(parse_mode("no such line").is_err());
    }

    #[test]
    fn s0b_2_a_bad_mode_makes_check_fail() {
        let problems = check(&with(&[("tech.md", "**Localization: later**")]));
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn s0b_2_deferred_mode_with_a_clean_tech_md_is_green() {
        assert!(check(&with(&[("tech.md", "# T\n\n**Localization: deferred**\n")])).is_empty());
    }

    #[test]
    fn s0b_2_two_opening_braces_fail_in_both_modes() {
        for mode in ["deferred", "enabled"] {
            let tech = format!("**Localization: {mode}**\nvalue {{{{name}}}}\n");
            let problems = check(&with(&[("tech.md", &tech)]));
            assert!(
                problems.iter().any(|p| p.contains("two opening braces")),
                "{mode}: {problems:?}"
            );
        }
    }

    #[test]
    fn s0b_2_one_brace_and_a_split_pair_are_fine() {
        assert!(check(&with(&[(
            "tech.md",
            "**Localization: deferred**\n{ a } {\n{"
        )]))
        .is_empty());
    }

    #[test]
    fn s0b_2_a_template_line_fails_in_both_modes() {
        for mode in ["deferred", "enabled"] {
            let tech = format!("**Localization: {mode}**\nTEMPLATE: fill me\n");
            let problems = check(&with(&[("tech.md", &tech)]));
            assert!(
                problems.iter().any(|p| p.contains("TEMPLATE")),
                "{mode}: {problems:?}"
            );
        }
    }

    #[test]
    fn s0b_2_the_word_template_inside_a_line_is_fine() {
        assert!(check(&with(&[(
            "tech.md",
            "**Localization: deferred**\nA TEMPLATE: inside, and template: lower\n"
        )]))
        .is_empty());
    }

    #[test]
    fn s0b_2_placeholders_are_checked_in_the_other_documents_too() {
        let problems = check(&with(&[
            ("tech.md", "**Localization: deferred**"),
            ("README.md", "x {{y}}"),
        ]));
        assert!(problems.iter().any(|p| p.starts_with("README.md")));
    }

    #[test]
    fn s0b_2_a_missing_tech_md_fails() {
        assert_eq!(
            check(&BTreeMap::new()),
            vec!["tech.md is missing".to_string()]
        );
    }

    #[test]
    fn s0b_2_a_complete_enabled_set_is_green() {
        let problems = check(&enabled_set());
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_missing_translation() {
        let mut m = enabled_set();
        m.remove("README.ru.md");
        let problems = check(&m);
        assert_eq!(
            problems,
            vec!["README.ru.md: the translation is missing".to_string()]
        );
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_missing_source() {
        let mut m = enabled_set();
        m.remove("SECURITY.md");
        assert!(check(&m)
            .iter()
            .any(|p| p.contains("SECURITY.md: the source document is missing")));
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_stale_hash() {
        let mut m = enabled_set();
        m.insert("README.md".into(), "# README\n\n## One\n\nchanged\n".into());
        let problems = check(&m);
        assert!(problems.iter().any(|p| p.contains("stale")), "{problems:?}");
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_missing_or_wrong_header() {
        for first in [
            "# no header",
            "<!-- i18n-source: README.md -->",
            "<!-- i18n-source: OTHER.md sha256:000000000000 -->",
        ] {
            let mut m = enabled_set();
            m.insert(
                "README.ru.md".into(),
                format!("{first}\n# README\n\n## One-ru\n"),
            );
            assert!(!check(&m).is_empty(), "{first}");
        }
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_different_heading_structure() {
        let mut m = enabled_set();
        let src = m["README.md"].clone();
        m.insert(
            "README.ru.md".into(),
            translation_of("README.md", &src, "# README\n\n### One-ru\n"),
        );
        assert!(check(&m).iter().any(|p| p.contains("heading structure")));
    }

    #[test]
    fn s0b_2_headings_inside_code_blocks_do_not_count() {
        assert_eq!(
            heading_levels("# A\n```\n# not a heading\n```\n## B\n"),
            vec![1, 2]
        );
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_different_number_of_code_blocks() {
        let mut m = enabled_set();
        let src = m["README.md"].clone();
        m.insert(
            "README.ru.md".into(),
            translation_of("README.md", &src, "# README\n\n## One-ru\n\n```\nx\n```\n"),
        );
        assert!(check(&m).iter().any(|p| p.contains("code blocks")));
    }

    #[test]
    fn s0b_2_enabled_mode_reports_a_different_version_line() {
        let mut m = enabled_set();
        m.insert("tech.ru.md".into(), translation(TECH, "# T-ru\n\n**Version: v2** (2026-11-23)\n\n**Localization: enabled**\n\n## A-ru\n\n```\ncode\n```\n\n### B-ru\n"));
        assert!(check(&m).iter().any(|p| p.contains("version line")));
    }

    #[test]
    fn s0b_2_the_version_line_is_compared_for_tech_md_only() {
        let mut m = enabled_set();
        assert!(check(&m).is_empty());
        let src = "**Version: v1**\n# README\n\n## One\n";
        m.insert("README.md".into(), src.into());
        m.insert(
            "README.ru.md".into(),
            translation_of("README.md", src, "**Version: v9**\n# README\n\n## One-ru\n"),
        );
        assert!(check(&m).is_empty());
    }

    fn translation_of(name: &str, source: &str, body: &str) -> String {
        format!(
            "<!-- i18n-source: {name} sha256:{} -->\n{body}",
            source_hash(source)
        )
    }

    #[test]
    fn s0b_2_hash_normalises_windows_line_endings() {
        assert_eq!(source_hash("a\r\nb\r\n"), source_hash("a\nb\n"));
        assert_ne!(source_hash("a\nb\n"), source_hash("a\nb"));
        assert_eq!(source_hash("a\r\nb"), source_hash("a\nb"));
    }

    #[test]
    fn s0b_2_hash_matches_known_sha256_values() {
        assert_eq!(source_hash(""), "e3b0c44298fc");
        assert_eq!(source_hash("abc"), "ba7816bf8f01");
        let long = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(source_hash(long), "248d6a61d206");
        assert_eq!(source_hash(&"a".repeat(1000)), "41edece42d63");
    }

    #[test]
    fn s0b_2_a_translation_of_a_crlf_source_stays_fresh() {
        let mut m = enabled_set();
        let crlf = "# README\r\n\r\n## One\r\n";
        m.insert("README.md".into(), crlf.into());
        assert!(check(&m).is_empty());
    }

    fn folder(files: &[(&str, &str)]) -> std::path::PathBuf {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("z2e-docs-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, text) in files {
            std::fs::write(root.join(name), text).unwrap();
        }
        root
    }

    #[test]
    fn s0b_2_run_is_green_for_a_clean_deferred_folder() {
        let root = folder(&[("tech.md", "# T\n\n**Localization: deferred**\n")]);
        let mut err = Vec::new();
        assert_eq!(run(&root, &mut err), 0);
        assert!(err.is_empty());
    }

    #[test]
    fn s0b_2_run_exits_with_one_and_names_each_problem() {
        let root = folder(&[
            ("tech.md", "**Localization: deferred**\nTEMPLATE: x\n"),
            ("README.md", "{{x}}"),
        ]);
        let mut err = Vec::new();
        assert_eq!(run(&root, &mut err), 1);
        let text = String::from_utf8(err).unwrap();
        assert!(
            text.contains("tech.md") && text.contains("README.md"),
            "{text}"
        );
    }

    #[test]
    fn s0b_2_run_fails_without_tech_md() {
        let root = folder(&[]);
        let mut err = Vec::new();
        assert_eq!(run(&root, &mut err), 1);
    }

    #[test]
    fn s0b_2_run_reads_translations_next_to_the_sources() {
        let tech = "# T\n\n**Version: v1**\n\n**Localization: enabled**\n";
        let ru = format!("<!-- i18n-source: tech.md sha256:{} -->\n# T\n\n**Version: v1**\n\n**Localization: enabled**\n", source_hash(tech));
        let root = folder(&[("tech.md", tech), ("tech.ru.md", &ru)]);
        let mut err = Vec::new();
        assert_eq!(run(&root, &mut err), 1, "the other documents are missing");
        let text = String::from_utf8(err).unwrap();
        assert!(!text.contains("tech.ru.md"), "{text}");
        assert!(
            text.contains("README.md: the source document is missing"),
            "{text}"
        );
    }
}
