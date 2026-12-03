//! Parser of the tables of Appendix B of `tech.md` (section 9, slice 6).
//! A malformed table row is an error that carries the text of the row.
#![allow(dead_code)]

/// One row of an Appendix B table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecRow {
    /// The part of Appendix B, such as `B.8`.
    pub part: String,
    pub id: String,
    pub option: String,
    pub kind: String,
    pub default: String,
    pub level: String,
    pub risk: String,
    pub on: String,
    pub title: String,
    pub plain: String,
}

/// A line `` - `a` requires `b` `` or `` - `a` conflicts with `b` ``.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecRelation {
    pub id: String,
    pub conflict: bool,
    pub other: String,
}

const HEADER: [&str; 9] = [
    "id", "option", "kind", "default", "level", "risk", "on", "title", "plain",
];

fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_separator(cells: &[String]) -> bool {
    cells
        .iter()
        .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-'))
}

fn part_of(heading: &str) -> Option<String> {
    let rest = heading.strip_prefix("### B.")?;
    let end = rest.find(' ').unwrap_or(rest.len());
    Some(format!("B.{}", &rest[..end]))
}

/// The text of Appendix B: from its heading to the heading of Appendix C.
fn appendix_b(tech: &str) -> Result<&str, String> {
    let start = tech
        .find("\n## Appendix B")
        .ok_or("no heading `## Appendix B`")?;
    let rest = &tech[start + 1..];
    let end = rest.find("\n## Appendix C").unwrap_or(rest.len());
    Ok(&rest[..end])
}

fn backticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn relation(line: &str) -> Option<SpecRelation> {
    let body = line.strip_prefix("- ")?;
    let (conflict, word) = if body.contains("` conflicts with `") {
        (true, "` conflicts with `")
    } else if body.contains("` requires `") {
        (false, "` requires `")
    } else {
        return None;
    };
    let ticks = backticked(body);
    let (id, other) = (ticks.first()?, ticks.get(1)?);
    let expected = format!("`{id}{word}{other}`");
    (body.trim_end_matches('.') == expected).then(|| SpecRelation {
        id: id.clone(),
        conflict,
        other: other.clone(),
    })
}

/// Reads every table row of Appendix B. A row that does not have the nine cells, or a table
/// whose header is not the expected one, gives `Err` with the row text.
pub fn parse_rows(tech: &str) -> Result<Vec<SpecRow>, String> {
    let mut rows = Vec::new();
    let mut part: Option<String> = None;
    let mut seen_header = false;
    for line in appendix_b(tech)?.lines() {
        if line.starts_with("#") {
            part = part_of(line);
            seen_header = false;
            continue;
        }
        if !line.trim_start().starts_with('|') {
            continue;
        }
        let Some(part) = part.clone() else {
            return Err(format!("table row outside a part: {line}"));
        };
        let c = cells(line);
        if is_separator(&c) {
            continue;
        }
        if !seen_header {
            if c.iter().map(String::as_str).ne(HEADER) {
                return Err(format!("unexpected table header: {line}"));
            }
            seen_header = true;
            continue;
        }
        let [id, option, kind, default, level, risk, on, title, plain] = <[String; 9]>::try_from(c)
            .map_err(|c| format!("row has {} cells instead of 9: {line}", c.len()))?;
        if id.is_empty() || option.is_empty() || title.is_empty() || plain.is_empty() {
            return Err(format!("row with an empty cell: {line}"));
        }
        rows.push(SpecRow {
            part,
            id: id.trim_matches('`').to_string(),
            option: option.trim_matches('`').to_string(),
            kind: kind.trim_matches('`').to_string(),
            default,
            level,
            risk,
            on,
            title,
            plain,
        });
    }
    Ok(rows)
}

/// Reads the relation lines of Appendix B.
pub fn parse_relations(tech: &str) -> Result<Vec<SpecRelation>, String> {
    Ok(appendix_b(tech)?.lines().filter_map(relation).collect())
}

/// The named lists of B.0.1: `` - `@payload_types` = `a,b,c` ``, as (name without `@`, items).
pub fn parse_named_lists(tech: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut out = Vec::new();
    for line in appendix_b(tech)?.lines() {
        let Some(body) = line.strip_prefix("- `@") else {
            continue;
        };
        let ticks = backticked(&format!("`@{body}"));
        let (Some(name), Some(items)) = (ticks.first(), ticks.get(1)) else {
            return Err(format!("malformed named list: {line}"));
        };
        let name = name.trim_start_matches('@').to_string();
        out.push((name, items.split(',').map(str::to_string).collect()));
    }
    Ok(out)
}
