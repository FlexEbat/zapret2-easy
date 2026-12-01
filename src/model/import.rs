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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_import_returns_empty_results_until_slice_7() {
        let imported = import_conf("--filter-tcp=443");
        assert_eq!(imported.cfg, Config::default());
        assert!(imported.issues.is_empty());
        assert!(import_args("--lua-desync=fake").is_empty());
    }
}
