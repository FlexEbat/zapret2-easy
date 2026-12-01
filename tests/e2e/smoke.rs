//! `--version`, `--help` and unknown flags of the built binary (S0A.3, S0B.5).

use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String, usize) {
    let home = std::env::temp_dir().join(format!(
        "z2e-version-{}-{}",
        std::process::id(),
        args.join("_")
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zapret2-easy"))
        .args(args)
        .env("ZAPRET2_EASY_HOME", &home)
        .output()
        .unwrap();
    let written = std::fs::read_dir(&home).unwrap().count();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        written,
    )
}

#[test]
fn s0a_3_version_prints_program_and_schema_and_writes_nothing() {
    let (code, out, _, written) = run(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.contains(env!("CARGO_PKG_VERSION")), "{out}");
    assert!(out.contains("schema 2"), "{out}");
    assert_eq!(written, 0);
}

#[test]
fn s0a_3_help_prints_usage_and_exits_with_zero() {
    let (code, out, _, written) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("usage"), "{out}");
    assert_eq!(written, 0);
}

#[test]
fn s0a_3_unknown_flag_exits_with_two_and_explains_on_stderr() {
    let (code, out, err, written) = run(&["--bogus"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("--bogus"), "{err}");
    assert_eq!(written, 0);
}

#[test]
fn s0b_5_built_binary_answers_version_with_exit_code_zero() {
    let (code, out, _, _) = run(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("zapret2-easy "), "{out}");
}

#[test]
fn s0b_5_checkers_are_built_and_answer_without_a_window() {
    let tech = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_check-commit-msg"))
        .current_dir(tech)
        .stdin(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "an empty message must be rejected"
    );
}
