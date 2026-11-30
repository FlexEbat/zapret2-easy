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
