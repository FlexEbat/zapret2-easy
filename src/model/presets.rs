//! Named presets (section 5, Appendix D). Filled by slice 16.

use super::validate::ErrorCode;
use super::Config;
use crate::catalog::{Risk, Text};

pub struct Preset {
    pub id: &'static str,
    pub title: Text,
    pub plain: Text,
    pub risk: Risk,
}

pub fn presets() -> &'static [Preset] {
    &[]
}

/// An unknown id returns `BadChoice` and leaves the configuration unchanged.
pub fn apply_preset(id: &str, _cfg: &mut Config) -> Result<(), ErrorCode> {
    match presets().iter().find(|p| p.id == id) {
        Some(_) => Ok(()),
        None => Err(ErrorCode::BadChoice),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_unknown_preset_returns_bad_choice_and_changes_nothing() {
        let mut cfg = Config::default();
        assert_eq!(apply_preset("nope", &mut cfg), Err(ErrorCode::BadChoice));
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn s0a_7_there_are_no_presets_until_slice_16() {
        assert!(presets().is_empty());
    }
}
