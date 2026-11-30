//! winws2 configuration text to Config (section 5). Filled by slice 7.

use super::validate::Issue;
use super::{Config, Step};

pub struct Imported {
    pub cfg: Config,
    pub issues: Vec<Issue>,
}

pub fn import_conf(_text: &str) -> Imported {
    Imported {
        cfg: Config::default(),
        issues: Vec::new(),
    }
}

pub fn import_args(_args: &str) -> Vec<Step> {
    Vec::new()
}
