//! Config to plain-language sentences (section 5). Filled by slice 16.

use super::Config;
use crate::i18n::Lang;

pub fn describe(_cfg: &Config, _lang: Lang) -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_describe_returns_no_sentences_until_slice_16() {
        assert!(describe(&Config::default(), Lang::En).is_empty());
        assert!(describe(&Config::default(), Lang::Ru).is_empty());
    }
}
