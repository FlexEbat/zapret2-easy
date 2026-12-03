//! Slice 6: the Appendix B parser and the manual options fixture.

#[path = "helpers/spec.rs"]
mod spec;

use spec::{parse_relations, parse_rows};
use std::collections::BTreeSet;

fn tech() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tech.md")).unwrap()
}

fn fixture() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/manual-options.txt"
    ))
    .unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (part, name) = l.split_once(' ').expect("`B.n name`");
            (part.to_string(), name.to_string())
        })
        .collect()
}

/// A tiny document with the shape of the real one.
fn doc(rows: &str) -> String {
    format!(
        "# t\n\n## Appendix A\n\n| x |\n\n## Appendix B. Settings\n\n### B.1 Global (`g`, slice 9)\n\n| id | option | kind | default | level | risk | on | title | plain |\n| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |\n{rows}\n- `g.b` requires `g.a`\n- `g.c` conflicts with `g.a`.\n\n## Appendix C. Other\n\n| name | part | reason |\n"
    )
}

const ROW_A: &str = "| g.a | --a | flag | - | Basic | Safe | WR | Title A | One sentence. |";
const ROW_B: &str =
    "| g.b | --b | int 1..5 | 2 | Advanced | Careful | R | Title B | Another sentence. |";

#[test]
fn s6_7_the_real_appendix_parses_and_every_row_is_complete() {
    let rows = parse_rows(&tech()).unwrap();
    assert!(rows.len() > 300, "{}", rows.len());
    let ids: BTreeSet<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), rows.len(), "ids repeat");
    for r in &rows {
        assert!(r.part.starts_with("B."), "{r:?}");
        assert!(!r.kind.is_empty() && !r.default.is_empty(), "{r:?}");
        assert!(
            ["Basic", "Advanced", "Expert"].contains(&r.level.as_str()),
            "{r:?}"
        );
        assert!(
            ["Safe", "Careful", "Dangerous"].contains(&r.risk.as_str()),
            "{r:?}"
        );
    }
    assert!(rows.iter().any(|r| r.id == "g.debug" && r.part == "B.1"));
}

#[test]
fn s6_7_every_part_from_b1_to_b13_has_rows() {
    let rows = parse_rows(&tech()).unwrap();
    for n in 1..=13 {
        let part = format!("B.{n}");
        assert!(rows.iter().any(|r| r.part == part), "{part}");
    }
}

#[test]
fn s6_7_a_small_document_gives_its_rows_in_order() {
    let rows = parse_rows(&doc(&format!("{ROW_A}\n{ROW_B}"))).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].id.as_str(), rows[0].part.as_str()), ("g.a", "B.1"));
    assert_eq!(rows[1].kind, "int 1..5");
    assert_eq!(rows[1].plain, "Another sentence.");
}

#[test]
fn s6_7_a_malformed_row_fails_with_the_row_text() {
    let short = "| g.x | --x | flag | - | Basic |";
    let err = parse_rows(&doc(&format!("{ROW_A}\n{short}"))).unwrap_err();
    assert!(err.contains(short), "{err}");
    let long = "| g.y | --y | flag | - | Basic | Safe | R | T | P | extra |";
    let err = parse_rows(&doc(long)).unwrap_err();
    assert!(err.contains(long), "{err}");
    let empty = "| g.z | --z | flag | - | Basic | Safe | R |  | Plain. |";
    let err = parse_rows(&doc(empty)).unwrap_err();
    assert!(err.contains(empty), "{err}");
}

#[test]
fn s6_7_a_wrong_header_or_a_row_outside_a_part_fails() {
    let bad_header = doc(ROW_A).replace("| id | option |", "| id | name |");
    assert!(parse_rows(&bad_header)
        .unwrap_err()
        .contains("| id | name |"));
    let orphan =
        "# t\n\n## Appendix B. Settings\n\n| g.a | --a | flag | - | Basic | Safe | R | T | P. |\n";
    assert!(parse_rows(orphan).unwrap_err().contains("| g.a |"));
}

#[test]
fn s6_7_a_document_without_appendix_b_fails() {
    assert!(parse_rows("# nothing\n").is_err());
    assert!(parse_relations("# nothing\n").is_err());
}

#[test]
fn s6_7_relations_are_read_and_lines_of_other_shapes_are_ignored() {
    let text = doc(ROW_A);
    let rel = parse_relations(&text).unwrap();
    assert_eq!(rel.len(), 2);
    assert_eq!(
        (rel[0].id.as_str(), rel[0].other.as_str(), rel[0].conflict),
        ("g.b", "g.a", false)
    );
    assert_eq!(
        (rel[1].id.as_str(), rel[1].other.as_str(), rel[1].conflict),
        ("g.c", "g.a", true)
    );
    let odd = text.replace("- `g.b` requires `g.a`", "- `g.b` requires `g.a` and more");
    assert_eq!(parse_relations(&odd).unwrap().len(), 1);
    let real = parse_relations(&tech()).unwrap();
    assert!(real.len() > 50);
    assert!(real
        .iter()
        .any(|r| r.id == "g.debug_file" && r.other == "g.debug" && !r.conflict));
}

/// The manual name of a row, as written in the fixture.
fn manual_name(row: &spec::SpecRow) -> String {
    let option = row.option.replace("=@", "");
    let parts: Vec<&str> = row.id.split('.').collect();
    if parts[0] == "f" && parts.len() == 3 {
        format!("{}:{option}", parts[1])
    } else {
        option
    }
}

fn appendix_c_names() -> BTreeSet<String> {
    let text = tech();
    let start = text.find("\n## Appendix C").unwrap();
    let end = text.find("\n## Appendix D").unwrap();
    let mut names = BTreeSet::new();
    for line in text[start..end]
        .lines()
        .filter(|l| l.starts_with("| `") || l.starts_with("| Lua"))
    {
        let first = line.trim_start_matches('|').split('|').next().unwrap();
        if first.contains("PKTWS_EXTRA") {
            for kind in ["POST", "PRE"] {
                for i in 1..=9 {
                    names.insert(format!("PKTWS_EXTRA_{kind}_{i}"));
                }
            }
            continue;
        }
        if first.contains("ip2net") || first.contains("Lua and C") {
            continue;
        }
        names.extend(first.split('`').skip(1).step_by(2).map(str::to_string));
    }
    names
}

#[test]
fn s6_7_every_fixture_line_is_a_row_of_appendix_b_or_a_name_of_appendix_c() {
    let rows = parse_rows(&tech()).unwrap();
    let from_b: BTreeSet<String> = rows.iter().map(manual_name).collect();
    let from_c = appendix_c_names();
    let lines = fixture();
    assert!(lines.len() > 300);
    for (part, name) in &lines {
        assert!(
            from_b.contains(name) || from_c.contains(name),
            "{part} {name}"
        );
        assert!(
            part.starts_with("B.") && part[2..].parse::<u8>().is_ok_and(|n| (1..=13).contains(&n)),
            "{part} {name}"
        );
    }
}

#[test]
fn s6_7_every_row_of_appendix_b_and_every_name_of_appendix_c_is_in_the_fixture() {
    let names: BTreeSet<String> = fixture().into_iter().map(|(_, n)| n).collect();
    for row in parse_rows(&tech()).unwrap() {
        assert!(names.contains(&manual_name(&row)), "{}", row.id);
    }
    for name in appendix_c_names() {
        assert!(names.contains(&name), "{name}");
    }
}

#[test]
fn s6_7_fixture_lines_are_unique_and_tagged_with_the_part_of_their_row() {
    let lines = fixture();
    let unique: BTreeSet<&String> = lines.iter().map(|(_, n)| n).collect();
    assert_eq!(unique.len(), lines.len());
    let rows = parse_rows(&tech()).unwrap();
    for row in &rows {
        let tag = lines
            .iter()
            .find(|(_, n)| *n == manual_name(row))
            .map(|(p, _)| p.clone());
        assert!(tag.is_some(), "{}", row.id);
    }
    for (part, name) in &lines {
        if let Some(row) = rows.iter().find(|r| manual_name(r) == *name) {
            assert_eq!(&row.part, part, "{name}");
        }
    }
}
