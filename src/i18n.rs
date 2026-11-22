//! Двуязычный интерфейс. Текст скриптов и сообщений переводится таблицей замен.

pub fn tr(en: bool, ru: &'static str, e: &'static str) -> &'static str {
    if en { e } else { ru }
}

#[macro_export]
macro_rules! t {
    ($s:expr, $ru:expr, $en:expr) => {
        $crate::i18n::tr($s.en, $ru, $en)
    };
}

/// Переводит сообщения внутри сгенерированного скрипта.
pub fn localize(en: bool, mut text: String) -> String {
    if !en {
        return text;
    }
    for (ru, e) in TABLE {
        text = text.replace(ru, e);
    }
    text
}

/// Длинные фразы идут раньше коротких: замена выполняется по порядку.
pub const TABLE: &[(&str, &str)] = &[
    ("Нужна 64-разрядная", "A 64-bit"),
    ("Загрузка свежего комплекта", "Downloading the latest bundle"),
    ("Загрузка новой версии", "Downloading the new version"),
    ("Загрузка", "Downloading"),
    ("Архив получен:", "Archive received:"),
    ("МБ", "MB"),
    ("Проверка файлов в", "Checking files in"),
    ("Не хватает файлов:", "Missing files:"),
    ("Готово. Комплект установлен в", "Done. Bundle installed in"),
    ("Папка установки удалена", "Install folder removed"),
    ("Сначала скачайте комплект.", "Download the bundle first."),
    ("Не найден", "Not found:"),
    ("(уровень", "(level"),
    ("Сначала сохраните конфигурацию.", "Save the configuration first."),
    ("Нет guide.conf", "No guide.conf"),
    ("Служба установлена и запущена", "Service installed and started"),
    ("Служба остановлена. Автозапуск сохранён", "Service stopped. Autostart is kept"),
    ("Служба запущена снова", "Service started again"),
    ("Служба запущена", "Service started"),
    ("уже есть, пересоздаём", "already exists, recreating"),
    ("Тип запуска:", "Startup type:"),
    ("ещё не установлен", "is not installed yet"),
    ("Сравнение файлов", "Comparing files"),
    ("Установлена актуальная версия, обновление не требуется", "Already up to date, no update needed"),
    ("Изменённых файлов:", "Changed files:"),
    ("Резервная копия:", "Backup:"),
    ("Обновление завершено.", "Update finished."),
    ("и список доменов сохранены", "and the domain list were kept"),
    ("Ошибка: не удалось удалить службу. Перезагрузите", "Error: could not remove the service. Restart"),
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
    use crate::settings::Settings;

    fn has_cyrillic(s: &str) -> bool {
        s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
    }

    #[test]
    fn english_scripts_have_no_russian() {
        let mut s = Settings::default();
        s.en = true;
        s.uninstall_all();
        let scripts = [
            cmds::download(&s),
            cmds::blockcheck(&s),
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
            assert!(!has_cyrillic(&out), "left Russian text: {}", out.chars().filter(|c| has_cyrillic(&c.to_string())).collect::<String>());
        }
    }
}

