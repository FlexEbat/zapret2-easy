//! Traceability check of section 9: every acceptance criterion of section 15 of `tech.md`
//! has a test whose name carries the criterion id.
//! Usage: `check-criteria [--through LABEL]`. The option limits the check to the slices
//! from the first one up to and including the slice LABEL, in document order.

use std::io::Write;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Criterion {
    pub id: String,
    pub text: String,
    /// The item ends with `(manual)` or `(CI: job)`, so a person or a CI job checks it.
    pub external: bool,
}

fn is_external(text: &str) -> bool {
    let t = text.trim().trim_end_matches('.').trim();
    t.ends_with("(manual)")
        || (t.ends_with(')')
            && t.rfind("(CI:")
                .is_some_and(|i| !t[i..t.len() - 1].contains(')')))
}

fn item_start(line: &str) -> Option<(usize, &str)> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = line[digits..].strip_prefix(". ")?;
    Some((line[..digits].parse().ok()?, rest))
}

/// Reads the criteria of every slice of section 15, in document order.
pub fn parse_criteria(tech: &str) -> Vec<(String, Vec<Criterion>)> {
    let mut slices: Vec<(String, Vec<Criterion>)> = Vec::new();
    let mut in_section = false;
    let mut in_criteria = false;
    let mut current: Option<(usize, String)> = None;
    let mut after_blank = false;
    let flush = |slices: &mut Vec<(String, Vec<Criterion>)>,
                 current: &mut Option<(usize, String)>| {
        if let (Some((n, text)), Some((label, list))) = (current.take(), slices.last_mut()) {
            let external = is_external(&text);
            list.push(Criterion {
                id: format!("S{label}.{n}"),
                text,
                external,
            });
        }
    };
    for line in tech.lines() {
        let blank_before = std::mem::replace(&mut after_blank, line.trim().is_empty());
        if line.starts_with("## ") {
            flush(&mut slices, &mut current);
            in_section = line.starts_with("## 15.");
            in_criteria = false;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some(rest) = line.strip_prefix("### Slice ") {
            flush(&mut slices, &mut current);
            in_criteria = false;
            let label = rest.split(':').next().unwrap_or("").trim().to_string();
            slices.push((label, Vec::new()));
        } else if line.starts_with("**Acceptance criteria:**") {
            in_criteria = true;
        } else if in_criteria {
            if let Some((n, rest)) = item_start(line) {
                flush(&mut slices, &mut current);
                current = Some((n, rest.trim().to_string()));
            } else if line.starts_with("**")
                || line.starts_with("---")
                || line.starts_with("###")
                || (blank_before && !line.trim().is_empty() && !line.starts_with(' '))
            {
                flush(&mut slices, &mut current);
                in_criteria = false;
            } else if !line.trim().is_empty() {
                if let Some((_, text)) = current.as_mut() {
                    text.push(' ');
                    text.push_str(line.trim());
                }
            }
        }
    }
    flush(&mut slices, &mut current);
    slices
}

/// Names of the test functions in one source text: functions marked with an attribute that holds `test`.
pub fn test_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut marked = false;
    for line in source.lines() {
        let t = line.trim();
        if t.starts_with("#[") {
            marked |= t.contains("test");
        } else if let Some(pos) = t.find("fn ").filter(|_| {
            t.starts_with("fn ") || t.starts_with("pub fn ") || t.starts_with("async fn ")
        }) {
            if marked {
                let name: String = t[pos + 3..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                names.push(name);
            }
            marked = false;
        } else if !t.is_empty() && !t.starts_with("//") {
            marked = false;
        }
    }
    names
}

/// A test name carries an id when it holds the id with `.`, `_` or nothing as the separator,
/// compared without case, not preceded by a letter or digit and not followed by a digit.
/// The form without a separator is also rejected when a separator and a digit follow it,
/// because `s11_2` then names slice 11, not slice 1.
pub fn id_matches(id: &str, name: &str) -> bool {
    let id = id.to_lowercase();
    let name = name.to_lowercase();
    let (slice, item) = id.split_once('.').unwrap_or((&id, ""));
    ['.', '_', '\0'].iter().any(|sep| {
        let pattern = if *sep == '\0' {
            format!("{slice}{item}")
        } else {
            format!("{slice}{sep}{item}")
        };
        name.match_indices(&pattern).any(|(at, _)| {
            let before = name[..at].chars().next_back();
            let mut after = name[at + pattern.len()..].chars();
            let next = after.next();
            let compact_clash = *sep == '\0'
                && matches!(next, Some('_' | '.'))
                && after.next().is_some_and(|c| c.is_ascii_digit());
            !before.is_some_and(char::is_alphanumeric)
                && !next.is_some_and(|c| c.is_ascii_digit())
                && !compact_clash
        })
    })
}

/// Ids of the criteria without a test. `through` keeps the slices up to and including that label.
pub fn missing(tech: &str, names: &[String], through: Option<&str>) -> Result<Vec<String>, String> {
    let slices = parse_criteria(tech);
    if let Some(label) = through {
        if !slices.iter().any(|(l, _)| l == label) {
            return Err(format!("no slice `{label}` in section 15"));
        }
    }
    let mut out = Vec::new();
    for (label, list) in &slices {
        for c in list.iter().filter(|c| !c.external) {
            if !names.iter().any(|n| id_matches(&c.id, n)) {
                out.push(format!(
                    "{}: {}",
                    c.id,
                    c.text.chars().take(80).collect::<String>()
                ));
            }
        }
        if through == Some(label.as_str()) {
            break;
        }
    }
    Ok(out)
}

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Runs the check in `root`, the folder with `tech.md`, `src` and `tests`. Returns the exit code.
fn run(args: &[String], root: &Path, err: &mut dyn Write) -> i32 {
    let through = match args {
        [] => None,
        [flag, label] if flag == "--through" => Some(label.as_str()),
        _ => {
            let _ = writeln!(err, "usage: check-criteria [--through LABEL]");
            return 2;
        }
    };
    let tech = match std::fs::read_to_string(root.join("tech.md")) {
        Ok(text) => text,
        Err(e) => {
            let _ = writeln!(err, "check-criteria: cannot read tech.md: {e}");
            return 1;
        }
    };
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    let names: Vec<String> = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .flat_map(|text| test_names(&text))
        .collect();
    match missing(&tech, &names, through) {
        Ok(list) if list.is_empty() => 0,
        Ok(list) => {
            let _ = writeln!(
                err,
                "check-criteria: {} criteria without a test:",
                list.len()
            );
            for item in list {
                let _ = writeln!(err, "  {item}");
            }
            1
        }
        Err(e) => {
            let _ = writeln!(err, "check-criteria: {e}");
            2
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args, Path::new("."), &mut std::io::stderr()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "# t\n\n## 14. Rules\n\n1. not a criterion\n\n## 15. Stages\n\n### Slice 0A: base\n\n**Acceptance criteria:**\n\n1. First one.\n2. Second one\n   goes on a second line.\n3. A human check. (manual)\n4. A CI check. (CI: gate)\n\n**Tests:** x\n\n---\n\n### Slice 6: catalog\n\n**Acceptance criteria:**\n\n1. Ids are unique.\n\n**Do not:** y\n\n## 16. Review\n\n1. not a criterion either\n";

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn s0b_1_builds_ids_from_the_slice_label_and_item_number() {
        let slices = parse_criteria(SPEC);
        let ids: Vec<&str> = slices
            .iter()
            .flat_map(|(_, l)| l.iter().map(|c| c.id.as_str()))
            .collect();
        assert_eq!(ids, ["S0A.1", "S0A.2", "S0A.3", "S0A.4", "S6.1"]);
    }

    #[test]
    fn s0b_1_joins_the_lines_of_one_item() {
        let slices = parse_criteria(SPEC);
        assert_eq!(slices[0].1[1].text, "Second one goes on a second line.");
    }

    #[test]
    fn s0b_1_marks_manual_and_ci_items_as_external() {
        let slices = parse_criteria(SPEC);
        let flags: Vec<bool> = slices[0].1.iter().map(|c| c.external).collect();
        assert_eq!(flags, [false, false, true, true]);
    }

    #[test]
    fn s0b_1_a_mark_in_the_middle_of_an_item_does_not_skip_it() {
        for text in [
            "Runs (manual) first and then more",
            "A (CI: gate) check (and more)",
            "Plain.",
        ] {
            assert!(!is_external(text), "{text}");
        }
        for text in [
            "Ends here (manual)",
            "Ends here (manual).",
            "Ends here (CI: e2e)",
            "Ends here (CI: mut).",
        ] {
            assert!(is_external(text), "{text}");
        }
    }

    #[test]
    fn s0b_1_reports_every_id_without_a_test() {
        let list = missing(SPEC, &names(&["s0a_1_works"]), None).unwrap();
        let ids: Vec<&str> = list.iter().map(|s| s.split(':').next().unwrap()).collect();
        assert_eq!(ids, ["S0A.2", "S6.1"]);
    }

    #[test]
    fn s0b_1_a_complete_set_of_tests_reports_nothing() {
        let list = missing(SPEC, &names(&["s0a_1_x", "s0a_2_x", "s6_1_x"]), None).unwrap();
        assert!(list.is_empty());
    }

    #[test]
    fn s0b_1_external_items_need_no_test() {
        let list = missing(SPEC, &names(&["s0a_1_x", "s0a_2_x", "s6_1_x"]), None).unwrap();
        assert!(list
            .iter()
            .all(|l| !l.starts_with("S0A.3") && !l.starts_with("S0A.4")));
    }

    #[test]
    fn s0b_1_ignores_numbered_lists_outside_the_criteria() {
        let slices = parse_criteria(SPEC);
        assert_eq!(slices.len(), 2);
        assert_eq!(slices.iter().map(|(_, l)| l.len()).sum::<usize>(), 5);
    }

    #[test]
    fn s0b_1_matches_ids_with_each_separator_and_any_case() {
        for name in [
            "s6_2_rejects",
            "S6_2_rejects",
            "s6.2",
            "s62_rejects",
            "check_s6_2_x",
            "s6_2",
        ] {
            assert!(id_matches("S6.2", name), "{name}");
        }
    }

    #[test]
    fn s0b_1_does_not_match_a_longer_number_or_a_longer_label() {
        assert!(!id_matches("S0A.1", "s0a_10_other"));
        assert!(!id_matches("S0A.1", "s0a_12_other"));
        assert!(!id_matches("S1.1", "s11_2_other"));
        assert!(!id_matches("S6.2", "xs6_2_other"));
        assert!(!id_matches("S6.2", "s6_3_other"));
        assert!(!id_matches("S6.2", "s5_2_other"));
    }

    #[test]
    fn s0b_1_finds_test_functions_by_their_attribute() {
        let src = "#[test]\nfn s1_1_a() {}\n\nfn helper() {}\n\n#[test]\n#[should_panic]\npub fn s1_2_b() {}\n#[cfg(test)]\nmod tests {}\nfn s1_3_not_a_test() {}\n";
        assert_eq!(test_names(src), ["s1_1_a", "s1_2_b"]);
    }

    #[test]
    fn s0b_1_a_name_in_a_comment_or_a_string_is_not_a_test() {
        let src = "// fn s1_1_a() {}\nlet text = \"#[test] fn s1_2_b() {}\";\n";
        assert!(test_names(src).is_empty());
    }

    #[test]
    fn s0b_1_through_stops_after_the_named_slice() {
        let list = missing(SPEC, &names(&[]), Some("0A")).unwrap();
        assert!(list.iter().all(|l| l.starts_with("S0A")));
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn s0b_1_through_an_unknown_slice_is_an_error() {
        assert!(missing(SPEC, &names(&[]), Some("Z")).is_err());
    }

    fn project(tech: &str, test_source: &str) -> std::path::PathBuf {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("z2e-criteria-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("tests/e2e")).unwrap();
        std::fs::write(root.join("tech.md"), tech).unwrap();
        std::fs::write(root.join("tests/e2e/a.rs"), test_source).unwrap();
        std::fs::write(root.join("src/notes.txt"), "not rust").unwrap();
        root
    }

    fn run_in(args: &[&str], root: &Path) -> (i32, String) {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let mut err = Vec::new();
        let code = run(&args, root, &mut err);
        (code, String::from_utf8(err).unwrap())
    }

    #[test]
    fn s0b_1_run_exits_with_one_and_lists_missing_ids() {
        let root = project(SPEC, "#[test]\nfn s0a_1_x() {}\n");
        let (code, err) = run_in(&[], &root);
        assert_eq!(code, 1);
        assert!(err.contains("2 criteria without a test"), "{err}");
        assert!(err.contains("S0A.2") && err.contains("S6.1"), "{err}");
    }

    #[test]
    fn s0b_1_run_exits_with_zero_when_every_criterion_has_a_test() {
        let root = project(
            SPEC,
            "#[test]\nfn s0a_1_x() {}\n#[test]\nfn s0a_2_x() {}\n#[test]\nfn s6_1_x() {}\n",
        );
        assert_eq!(run_in(&[], &root), (0, String::new()));
    }

    #[test]
    fn s0b_1_run_honours_the_through_option() {
        let root = project(SPEC, "#[test]\nfn s0a_1_x() {}\n#[test]\nfn s0a_2_x() {}\n");
        assert_eq!(run_in(&["--through", "0A"], &root).0, 0);
        assert_eq!(run_in(&["--through", "6"], &root).0, 1);
    }

    #[test]
    fn s0b_1_run_rejects_bad_usage_and_unknown_slices() {
        let root = project(SPEC, "");
        assert_eq!(run_in(&["--bogus"], &root).0, 2);
        assert_eq!(run_in(&["--through"], &root).0, 2);
        let (code, err) = run_in(&["--through", "Z"], &root);
        assert_eq!(code, 2);
        assert!(err.contains("no slice"), "{err}");
    }

    #[test]
    fn s0b_1_run_reports_a_missing_tech_md() {
        let root = project(SPEC, "");
        std::fs::remove_file(root.join("tech.md")).unwrap();
        let (code, err) = run_in(&[], &root);
        assert_eq!(code, 1);
        assert!(err.contains("cannot read tech.md"), "{err}");
    }

    #[test]
    fn s0b_1_a_paragraph_after_the_last_item_does_not_become_part_of_it() {
        let spec = "## 15. Stages\n\n### Slice 8: x\n\n**Acceptance criteria:**\n\n1. First.\n2. A human check. (manual)\n\nScreens and their groups:\n\n| a |\n\n**Tests:** y\n";
        let parsed = parse_criteria(spec);
        let items = &parsed[0].1;
        assert_eq!(items.len(), 2);
        assert!(items[1].external, "{}", items[1].text);
        assert_eq!(items[1].text, "A human check. (manual)");
    }
}
