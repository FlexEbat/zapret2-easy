//! Validation of values and configurations (section 8). Pure functions.

use super::{Config, Target, Value};
use crate::catalog::Def;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorCode {
    Required,
    TooLong,
    NotInteger,
    OutOfRange,
    BadPort,
    BadIcmp,
    BadIpProto,
    BadCounter,
    BadMarker,
    BadHex,
    BadIdent,
    BadBlob,
    BadDomain,
    BadAddress,
    BadPath,
    BadChoice,
    BadTimeouts,
    BadAutoTtl,
    BadName,
    DuplicateName,
    UnknownId,
    UnknownTemplate,
    TemplateCycle,
    MissingRequired,
    Conflict,
    NotForTarget,
    ControlCharacter,
    ContainsSpace,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Issue {
    pub id: String,
    pub profile: Option<String>,
    pub code: ErrorCode,
    pub detail: String,
}

/// Checks one raw value against the catalog entry. The checks of the first rules of section 8
/// (control characters, spaces) apply to every kind; the grammar of each kind arrives with slice 6.
pub fn validate(_def: &Def, raw: &str) -> Result<Value, ErrorCode> {
    check_text(raw)?;
    Ok(Value::Text(raw.trim().to_string()))
}

/// Rules 1 and 2 of section 8, shared by every kind and by the install folder check.
pub fn check_text(raw: &str) -> Result<(), ErrorCode> {
    if raw
        .chars()
        .any(|c| (c < '\u{20}' && c != '\t') || c == '\u{7f}')
    {
        return Err(ErrorCode::ControlCharacter);
    }
    if raw.trim().contains(' ') {
        return Err(ErrorCode::ContainsSpace);
    }
    Ok(())
}

/// Install folder rule of slice 0A: no spaces, no control characters, not empty.
pub fn check_install_dir(raw: &str) -> Result<(), ErrorCode> {
    check_text(raw)?;
    if raw.trim().is_empty() {
        return Err(ErrorCode::Required);
    }
    Ok(())
}

pub fn validate_config(_cfg: &Config, _target: Target) -> Vec<Issue> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_11_install_folder_with_a_space_is_rejected() {
        assert_eq!(
            check_install_dir("C:\\Program Files\\zapret2"),
            Err(ErrorCode::ContainsSpace)
        );
        assert_eq!(
            check_install_dir("C:\\my zapret"),
            Err(ErrorCode::ContainsSpace)
        );
    }

    #[test]
    fn s0a_11_install_folder_without_a_space_is_accepted() {
        assert_eq!(check_install_dir("C:\\zapret2"), Ok(()));
        assert_eq!(check_install_dir("D:\\tools\\z2"), Ok(()));
    }

    #[test]
    fn s0a_11_install_folder_rejects_empty_and_control_characters() {
        assert_eq!(check_install_dir(""), Err(ErrorCode::Required));
        assert_eq!(
            check_install_dir("C:\\z\u{7}2"),
            Err(ErrorCode::ControlCharacter)
        );
        assert_eq!(
            check_install_dir("C:\\z\n2"),
            Err(ErrorCode::ControlCharacter)
        );
        assert_eq!(
            check_install_dir("C:\\z\u{7f}"),
            Err(ErrorCode::ControlCharacter)
        );
    }

    #[test]
    fn s0a_11_a_tab_is_not_a_control_character_but_a_space_is_checked_after_it() {
        assert_eq!(check_text("a\tb"), Ok(()));
        assert_eq!(check_text("a b"), Err(ErrorCode::ContainsSpace));
    }

    #[test]
    fn s0a_11_validate_applies_the_shared_text_rules_and_trims() {
        let defs = crate::catalog::sample_defs();
        assert_eq!(
            validate(&defs[0], "  value "),
            Ok(Value::Text("value".into()))
        );
        assert_eq!(validate(&defs[0], "a b"), Err(ErrorCode::ContainsSpace));
        assert_eq!(
            validate(&defs[0], "a\u{1}b"),
            Err(ErrorCode::ControlCharacter)
        );
    }

    #[test]
    fn s0a_7_validate_config_reports_nothing_until_slice_6() {
        assert!(validate_config(&Config::default(), Target::Windows).is_empty());
        assert!(validate_config(&Config::default(), Target::Router).is_empty());
    }
}
