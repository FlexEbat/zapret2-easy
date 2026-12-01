//! Checks a commit message against the format of section 11: `type(scope): summary`.
//! Usage: `check-commit-msg [FILE]`. Without a file the message is read from standard input.

use std::io::{Read, Write};

const TYPES: [&str; 6] = ["feat", "fix", "test", "refactor", "chore", "docs"];
const MAX_SUMMARY: usize = 50;

/// The subject line: the first line that is not a comment of the commit template.
fn subject(message: &str) -> &str {
    message.lines().find(|l| !l.starts_with('#')).unwrap_or("")
}

/// Returns the reason a message is rejected. Service commits `Merge ...` and `Revert "..."` pass.
pub fn check(message: &str) -> Result<(), String> {
    let line = subject(message);
    if line.starts_with("Merge ") || line.starts_with("Revert \"") {
        return Ok(());
    }
    if line.trim().is_empty() {
        return Err("the first line is empty".into());
    }
    let (head, summary) = line
        .split_once(": ")
        .ok_or("expected `type(scope): summary`")?;
    let (kind, scope) = head
        .split_once('(')
        .ok_or("the scope is missing, write `type(scope): summary`")?;
    let scope = scope
        .strip_suffix(')')
        .ok_or("the scope must end with `)`")?;
    if !TYPES.contains(&kind) {
        return Err(format!(
            "unknown type `{kind}`, use one of {}",
            TYPES.join(", ")
        ));
    }
    if scope.is_empty() {
        return Err("the scope is empty".into());
    }
    if !scope
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("the scope may hold lowercase Latin letters, digits and hyphens only".into());
    }
    let first = summary.chars().next().ok_or("the summary is empty")?;
    if first.is_whitespace() {
        return Err("the summary starts with a space".into());
    }
    if first.is_uppercase() {
        return Err("the summary starts with a capital letter".into());
    }
    if summary.ends_with('.') {
        return Err("the summary ends with a period".into());
    }
    let length = summary.chars().count();
    if length > MAX_SUMMARY {
        return Err(format!(
            "the summary has {length} characters, the limit is {MAX_SUMMARY}"
        ));
    }
    Ok(())
}

/// Runs the check for the given arguments. The message comes from the first argument (a file) or
/// from `stdin`. Returns the exit code and writes the reason to `err`.
fn run(args: &[String], stdin: &mut dyn Read, err: &mut dyn Write) -> i32 {
    let message = match args.first() {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                let _ = writeln!(err, "check-commit-msg: cannot read {path}: {e}");
                return 1;
            }
        },
        None => {
            let mut text = String::new();
            let _ = stdin.read_to_string(&mut text);
            text
        }
    };
    match check(&message) {
        Ok(()) => 0,
        Err(reason) => {
            let _ = writeln!(err, "check-commit-msg: {reason}");
            1
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args, &mut std::io::stdin(), &mut std::io::stderr()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0b_3_accepts_good_messages() {
        let ok = [
            "feat(catalog): add filter rows",
            "test(grammar): cover counter ranges",
            "fix(a-b1): x",
            "chore(deps): refresh lock",
            "docs(readme): explain the gate\n\nThe body says why.",
            "refactor(ui): split pages",
            "Merge branch 'x'",
            "Revert \"feat(a): b\"",
            "feat(a): 1 file moved",
            "# a comment line\nfeat(a): add b",
        ];
        for m in ok {
            assert_eq!(check(m), Ok(()), "{m:?}");
        }
    }

    #[test]
    fn s0b_3_accepts_a_summary_of_exactly_50_characters() {
        let summary = "a".repeat(50);
        assert_eq!(check(&format!("feat(x): {summary}")), Ok(()));
    }

    #[test]
    fn s0b_3_rejects_a_summary_of_51_characters() {
        let summary = "a".repeat(51);
        assert!(check(&format!("feat(x): {summary}"))
            .unwrap_err()
            .contains("51"));
    }

    #[test]
    fn s0b_3_rejects_each_broken_rule_with_its_own_reason() {
        let cases: [(&str, &str); 14] = [
            ("wip(a): add b", "unknown type"),
            ("Feat(a): add b", "unknown type"),
            ("feat: add b", "scope"),
            ("feat(): add b", "scope is empty"),
            ("feat(Cat): add b", "lowercase Latin"),
            ("feat(a b): add b", "lowercase Latin"),
            ("feat(a_b): add b", "lowercase Latin"),
            ("feat(a: add b", "scope"),
            ("feat(a): Add b", "capital"),
            ("feat(a): add b.", "period"),
            ("feat(a):  add b", "space"),
            ("feat(a): ", "summary"),
            ("feat(a)", "type(scope)"),
            ("add b", "type(scope)"),
        ];
        for (m, reason) in cases {
            let err = check(m).unwrap_err();
            assert!(err.contains(reason), "{m:?}: {err}");
        }
    }

    #[test]
    fn s0b_3_rejects_an_empty_message() {
        for m in ["", "\n", "   ", "\n\nfeat(a): add b", "# only a comment"] {
            assert_eq!(
                check(m),
                Err("the first line is empty".to_string()),
                "{m:?}"
            );
        }
    }

    #[test]
    fn s0b_3_merge_and_revert_need_their_exact_prefix() {
        assert!(check("Merged branch").is_err());
        assert!(check("Revert the thing").is_err());
        assert!(check("merge branch x").is_err());
    }

    #[test]
    fn s0b_3_counts_characters_not_bytes() {
        let summary = "é".repeat(50);
        assert_eq!(check(&format!("feat(a): {summary}")), Ok(()));
    }

    fn run_with(args: &[&str], stdin: &str) -> (i32, String) {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let mut err = Vec::new();
        let code = run(&args, &mut stdin.as_bytes(), &mut err);
        (code, String::from_utf8(err).unwrap())
    }

    #[test]
    fn s0b_3_run_reads_standard_input_without_arguments() {
        assert_eq!(run_with(&[], "feat(a): add b"), (0, String::new()));
        let (code, err) = run_with(&[], "bad message");
        assert_eq!(code, 1);
        assert!(err.starts_with("check-commit-msg:"), "{err}");
    }

    #[test]
    fn s0b_3_run_reads_the_message_from_a_file() {
        let dir = std::env::temp_dir().join(format!("z2e-commit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.txt");
        let bad = dir.join("bad.txt");
        std::fs::write(&good, "fix(a): repair b\n").unwrap();
        std::fs::write(&bad, "Fix: no scope.\n").unwrap();
        assert_eq!(run_with(&[good.to_str().unwrap()], "").0, 0);
        assert_eq!(run_with(&[bad.to_str().unwrap()], "").0, 1);
    }

    #[test]
    fn s0b_3_run_reports_an_unreadable_file() {
        let (code, err) = run_with(&["/no/such/commit/file"], "");
        assert_eq!(code, 1);
        assert!(err.contains("cannot read"), "{err}");
    }
}
