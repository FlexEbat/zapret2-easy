//! Scan rules of section 18 and slice 0A, criterion 9.

use std::path::Path;

const PROCESS_FILES: [&str; 3] = ["runner.rs", "sweep.rs", "tray.rs"];

/// Returns one message per violation found in `text` of the file `name`.
fn scan(name: &str, text: &str) -> Vec<String> {
    let banned = [
        "todo!",
        "unimplemented!",
        "dbg!",
        "#[ignore]",
        "TODO",
        "FIXME",
    ];
    let mut found = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for b in banned {
            if line.contains(b) {
                found.push(format!("{name}:{}: {b}", i + 1));
            }
        }
        if line.contains("Command::new") && !PROCESS_FILES.contains(&name) {
            found.push(format!(
                "{name}:{}: Command::new outside the allowed files",
                i + 1
            ));
        }
    }
    found
}

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn s0a_9_scan_finds_every_banned_construct_in_fixtures() {
    for (bad, what) in [
        ("fn a() { todo!() }", "todo!"),
        ("fn a() { unimplemented!() }", "unimplemented!"),
        ("fn a() { dbg!(1); }", "dbg!"),
        ("#[ignore]\nfn t() {}", "#[ignore]"),
        ("// TODO later", "TODO"),
        ("// FIXME", "FIXME"),
    ] {
        let hits = scan("x.rs", bad);
        assert!(hits.iter().any(|h| h.contains(what)), "{what}: {hits:?}");
    }
    assert_eq!(scan("app.rs", "let c = Command::new(\"x\");").len(), 1);
    assert_eq!(scan("cmds.rs", "Command::new(\"x\")").len(), 1);
}

#[test]
fn s0a_9_scan_allows_process_files_and_clean_code() {
    for name in PROCESS_FILES {
        assert!(scan(name, "let c = Command::new(\"x\");").is_empty());
    }
    assert!(scan("a.rs", "fn main() {}\n// a plain comment").is_empty());
}

#[test]
fn s0a_9_source_tree_has_no_violations() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());
    let mut all = Vec::new();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        all.extend(scan(&name, &std::fs::read_to_string(&f).unwrap()));
    }
    assert!(all.is_empty(), "{all:#?}");
}

// ---------------------------------------------------------------- text rules (criterion 8)

fn has_cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

/// Finds the end of a bracketed group that starts at `open` (the bracket itself), skipping string literals.
fn group_end(text: &str, open: usize) -> usize {
    let bytes: Vec<char> = text.chars().collect();
    let (op, cl) = if bytes[open] == '{' {
        ('{', '}')
    } else {
        ('(', ')')
    };
    let (mut depth, mut i, mut in_str) = (0, open, false);
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if c == '\\' {
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == op {
            depth += 1;
        } else if c == cl {
            depth -= 1;
            if depth == 0 {
                return i;
            }
        }
        i += 1;
    }
    bytes.len() - 1
}

/// The calls that may hold Russian text: `t!(..)`, `tr(..)` and `Text { .. }`.
fn allowed_groups(text: &str) -> Vec<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..chars.len().min(i + 10)].iter().collect();
        let boundary = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        let open = if boundary && rest.starts_with("t!(") {
            Some(i + 2)
        } else if rest.starts_with("i18n::tr(") {
            Some(i + 8)
        } else if rest.starts_with("Text {") || rest.starts_with("Text{") {
            Some(i + rest.find('{').unwrap_or(0))
        } else {
            None
        };
        match open {
            Some(o) => {
                let end = group_end(text, o);
                found.push((i, end));
                i = end + 1;
            }
            None => i += 1,
        }
    }
    found
}

fn text_outside_allowed_forms(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let groups = allowed_groups(text);
    let mut outside = String::new();
    let mut at = 0;
    for (s, e) in groups {
        outside.extend(&chars[at..s]);
        at = e + 1;
    }
    outside.extend(&chars[at..]);
    outside
        .lines()
        .filter(|l| has_cyrillic(l))
        .map(|l| l.trim().to_string())
        .collect()
}

fn string_literals(group: &str) -> Vec<String> {
    let (mut out, mut cur, mut in_str, mut esc) = (Vec::new(), String::new(), false, false);
    for c in group.chars() {
        if in_str {
            if esc {
                cur.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
                cur.push(c);
            } else if c == '"' {
                in_str = false;
                out.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_str = true;
        }
    }
    out
}

fn placeholders(s: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        if let Some(j) = rest[i..].find('}') {
            found.push(rest[i..i + j + 1].to_string());
            rest = &rest[i + j + 1..];
        } else {
            break;
        }
    }
    found.sort();
    found
}

/// Pairs (ru, en) found in the allowed calls of one file. Calls with a different shape are skipped.
fn pairs(text: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    allowed_groups(text)
        .into_iter()
        .filter_map(|(s, e)| {
            let group: String = chars[s..=e].iter().collect();
            let lits = string_literals(&group);
            let is_text = group.starts_with("Text");
            match lits.len() {
                2 if is_text || group.starts_with("t!(") || group.starts_with("i18n::tr(") => {
                    if group.contains("ru:") || !is_text {
                        Some((lits[0].clone(), lits[1].clone()))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        })
        .collect()
}

#[test]
fn s0a_8_scan_flags_russian_outside_the_allowed_forms() {
    assert!(!text_outside_allowed_forms("let a = \"Привет\";").is_empty());
    assert!(!text_outside_allowed_forms("// Привет").is_empty());
    assert!(text_outside_allowed_forms("let a = t!(s, \"Привет\", \"Hi\");").is_empty());
    assert!(text_outside_allowed_forms("let a = i18n::tr(en, \"Привет\", \"Hi\");").is_empty());
    assert!(text_outside_allowed_forms("Text { ru: \"Привет\", en: \"Hi\" }").is_empty());
    assert!(text_outside_allowed_forms("t!(s, \"a (b\", \"c\") + \"Привет\"").len() == 1);
}

#[test]
fn s0a_8_source_tree_has_no_russian_outside_text_and_t() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut bad = Vec::new();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        for line in text_outside_allowed_forms(&std::fs::read_to_string(&f).unwrap()) {
            bad.push(format!("{name}: {line}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn s0a_8_every_pair_is_filled_and_keeps_its_placeholders() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut count = 0;
    let mut bad = Vec::new();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        for (ru, en) in pairs(&std::fs::read_to_string(&f).unwrap()) {
            count += 1;
            if ru.trim().is_empty() || en.trim().is_empty() {
                bad.push(format!("{name}: empty side in {ru:?} / {en:?}"));
            }
            if placeholders(&ru) != placeholders(&en) {
                bad.push(format!("{name}: placeholders differ in {ru:?} / {en:?}"));
            }
        }
    }
    assert!(count > 100, "the scan found only {count} pairs");
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn s0a_8_pair_check_catches_a_missing_side_and_a_lost_placeholder() {
    let found = pairs("t!(s, \"\", \"Hi {n}\") ");
    assert_eq!(found, vec![(String::new(), "Hi {n}".to_string())]);
    assert_ne!(placeholders("Привет {n}"), placeholders("Hi"));
    assert_eq!(placeholders("{b} {a}"), placeholders("{a} {b}"));
}

#[test]
fn s5_6_the_release_workflow_publishes_sha256sums_next_to_the_exe() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/build.yml"),
    )
    .unwrap();
    assert!(text.contains("Get-FileHash target/release/zapret2-easy.exe -Algorithm SHA256"));
    assert!(text.contains("zapret2-easy.exe\" | Set-Content -Path target/release/SHA256SUMS"));
    let release = &text[text.find("action-gh-release").unwrap()..];
    assert!(
        release.contains("target/release/zapret2-easy.exe")
            && release.contains("target/release/SHA256SUMS")
    );
    assert!(
        text.find("Set-Content -Path target/release/SHA256SUMS")
            .unwrap()
            > text.find("assets/app.manifest").unwrap(),
        "the hash is taken after the manifest is embedded"
    );
}

#[test]
fn s5_6_every_action_in_the_workflows_is_pinned_to_a_commit() {
    for name in ["ci.yml", "build.yml"] {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".github/workflows")
                .join(name),
        )
        .unwrap();
        for line in text.lines().filter(|l| {
            l.trim_start().starts_with("- uses:") || l.trim_start().starts_with("uses:")
        }) {
            let spec = line.split("uses:").nth(1).unwrap().trim();
            let (_, rev) = spec.split_once('@').unwrap_or(("", ""));
            let rev = rev.split_whitespace().next().unwrap_or("");
            assert!(
                rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit()),
                "{name}: {line}"
            );
        }
    }
}
