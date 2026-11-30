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

/// Translates the messages inside a generated script.
pub fn localize(en: bool, mut text: String) -> String {
    if !en {
        return text;
    }
    for (ru, e) in TABLE {
        text = text.replace(ru, e);
    }
    text
}

/// Longer phrases come before shorter ones: replacement runs in order.
pub const TABLE: &[(&str, &str)] = &[
    ("Нужна 64-разрядная", "A 64-bit"),
    (
        "Не удалось определить версию zapret2",
        "Could not determine the zapret2 version",
    ),
    (
        "Не удалось сверить контрольные суммы",
        "Could not verify the checksums",
    ),
    ("Контрольные суммы не совпали:", "Checksums do not match:"),
    ("Проверка контрольных сумм", "Verifying checksums"),
    ("Проверено файлов:", "Files verified:"),
    ("Найдена новая версия:", "New version found:"),
    ("  не совпало  ", "  mismatch  "),
    (" установлен в", " installed in"),
    ("Загрузка новой версии", "Downloading the new version"),
    ("Загрузка", "Downloading"),
    ("Архив получен:", "Archive received:"),
    ("МБ", "MB"),
    ("Проверка файлов в", "Checking files in"),
    ("Не хватает файлов:", "Missing files:"),
    ("Папка установки удалена", "Install folder removed"),
    ("Сначала скачайте комплект.", "Download the bundle first."),
    ("Не найден", "Not found:"),
    ("(уровень", "(level"),
    (
        "Сначала сохраните конфигурацию.",
        "Save the configuration first.",
    ),
    ("Нет guide.conf", "No guide.conf"),
    (
        "Служба установлена и запущена",
        "Service installed and started",
    ),
    (
        "Служба остановлена. Автозапуск сохранён",
        "Service stopped. Autostart is kept",
    ),
    ("Служба запущена снова", "Service started again"),
    ("Служба запущена", "Service started"),
    ("уже есть, пересоздаём", "already exists, recreating"),
    ("Тип запуска:", "Startup type:"),
    ("ещё не установлен", "is not installed yet"),
    ("Сравнение файлов", "Comparing files"),
    (
        "Установлена актуальная версия, обновление не требуется",
        "Already up to date, no update needed",
    ),
    ("Изменённых файлов:", "Changed files:"),
    ("Резервная копия:", "Backup:"),
    ("Обновление завершено.", "Update finished."),
    (
        "и список доменов сохранены",
        "and the domain list were kept",
    ),
    (
        "Ошибка: не удалось удалить службу. Перезагрузите",
        "Error: could not remove the service. Restart",
    ),
    ("и повторите", "and retry"),
    ("Службы", "Service"),
    ("Служба", "Service"),
    ("удалена", "removed"),
    ("Драйвер", "Driver"),
    ("удалён", "removed"),
    ("Файл обновления повреждён", "The update file is corrupted"),
    ("Готово", "Done"),
    ("  нет  ", "  missing  "),
    (" нет", " missing"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmds;
    use crate::settings::AppSettings;

    fn has_cyrillic(s: &str) -> bool {
        s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
    }

    #[test]
    fn english_scripts_have_no_russian() {
        let mut s = AppSettings {
            en: true,
            ..AppSettings::default()
        };
        s.uninstall_all();
        let scripts = [
            cmds::download(&s),
            cmds::probe(&s),
            cmds::diagnostics(&s, "x.log"),
            cmds::service_install(&s),
            cmds::service_start(),
            cmds::service_stop(),
            cmds::service_autostart(true),
            cmds::update(&s),
            cmds::uninstall(&s),
            cmds::self_update("https://x/y.exe", "C:\\a.exe", 1),
        ];
        for sc in scripts {
            let out = localize(true, sc);
            assert!(
                !has_cyrillic(&out),
                "left Russian text: {}",
                out.chars()
                    .filter(|c| has_cyrillic(&c.to_string()))
                    .collect::<String>()
            );
        }
    }
}
