//! Two-language interface. Script messages are translated through a phrase table.

// Used by the catalog search and `describe`, which arrive with slices 6 and 16.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
}

#[allow(dead_code)]
impl Lang {
    pub fn from_flag(en: bool) -> Lang {
        if en {
            Lang::En
        } else {
            Lang::Ru
        }
    }
}

pub fn tr(en: bool, ru: &'static str, e: &'static str) -> &'static str {
    if en {
        e
    } else {
        ru
    }
}

#[macro_export]
macro_rules! t {
    ($s:expr, $ru:expr, $en:expr) => {
        $crate::i18n::tr($s.en, $ru, $en)
    };
}

/// Swaps the English script messages for Russian ones when the interface is Russian.
/// A message is matched whole, between its quotes, so code is never touched.
pub fn localize(en: bool, mut text: String) -> String {
    if en {
        return text;
    }
    for p in crate::catalog::SCRIPT {
        for quote in ['\'', '"'] {
            text = text.replace(
                &format!("{quote}{}{quote}", p.en),
                &format!("{quote}{}{quote}", p.ru),
            );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::SCRIPT;
    use crate::cmds;
    use crate::settings::AppSettings;

    fn has_cyrillic(s: &str) -> bool {
        s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
    }

    fn scripts() -> Vec<String> {
        let mut s = AppSettings::default();
        s.uninstall_all();
        vec![
            cmds::download(&s),
            cmds::probe(&s),
            cmds::diagnostics(&s, "x.log"),
            cmds::service_install(&s),
            cmds::service_start(),
            cmds::service_stop(),
            cmds::service_autostart(true),
            cmds::service_autostart(false),
            cmds::update(&s),
            cmds::uninstall(&s),
            cmds::self_update("https://x/y.exe", "C:\\a.exe", 1),
        ]
    }

    #[test]
    fn s0a_8_english_scripts_have_no_russian() {
        for sc in scripts() {
            assert!(!has_cyrillic(&localize(true, sc)));
        }
    }

    #[test]
    fn s0a_8_russian_scripts_keep_no_english_message() {
        for sc in scripts() {
            let out = localize(false, sc);
            for p in SCRIPT {
                assert!(
                    !out.contains(&format!("'{}'", p.en))
                        && !out.contains(&format!("\"{}\"", p.en)),
                    "left: {}",
                    p.en
                );
            }
        }
    }

    #[test]
    fn s0a_8_every_script_message_is_used_by_some_script() {
        let all = scripts().join("\n");
        for p in SCRIPT {
            assert!(all.contains(p.en), "unused script message: {}", p.en);
        }
    }

    #[test]
    fn s0a_8_script_messages_are_not_empty_and_differ_between_languages() {
        for p in SCRIPT {
            assert!(!p.ru.is_empty() && !p.en.is_empty());
            assert_ne!(p.ru, p.en);
            assert!(has_cyrillic(p.ru) && !has_cyrillic(p.en), "{}", p.en);
        }
    }

    #[test]
    fn s0a_8_code_is_not_touched_by_localization() {
        let out = localize(false, "Get-Service -Name 'x'; Write-Host 'Done'".into());
        assert!(out.starts_with("Get-Service -Name 'x';"));
    }
}
