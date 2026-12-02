//! Script messages as `Text` pairs. Scripts are written in English; the Russian interface swaps in the Russian message.

use super::Text;

pub const SCRIPT: &[Text] = &[
    Text {
        ru: "Нужна 64-разрядная Windows 10 или 11. Ничего не установлено",
        en: "zapret2 needs a 64-bit Windows 10 or 11. Nothing was installed",
    },
    Text {
        ru: "Не удалось определить последнюю версию zapret2. Ничего не установлено",
        en: "Could not determine the latest zapret2 version. Nothing was installed",
    },
    Text {
        ru: "Загрузка zapret2 $tag",
        en: "Downloading zapret2 $tag",
    },
    Text {
        ru: "Проверка контрольных сумм",
        en: "Verifying checksums",
    },
    Text {
        ru: "  не совпало  $rel",
        en: "  mismatch  $rel",
    },
    Text {
        ru: "Проверено файлов: $n",
        en: "Files verified: $n",
    },
    Text {
        ru: "Не удалось сверить контрольные суммы",
        en: "Could not verify the checksums",
    },
    Text {
        ru: "Контрольные суммы не совпали: $bad",
        en: "Checksums do not match: $bad",
    },
    Text {
        ru: "Не найден $f",
        en: "Not found: $f",
    },
    Text {
        ru: "Готово. zapret2 $tag установлен в $dir",
        en: "Done. zapret2 $tag installed in $dir",
    },
    Text {
        ru: "Нет guide.conf. Сначала сохраните конфигурацию.",
        en: "No guide.conf. Save the configuration first.",
    },
    Text {
        ru: "Служба winws2 уже есть, пересоздаём",
        en: "Service winws2 already exists, recreating",
    },
    Text {
        ru: "Служба установлена и запущена",
        en: "Service installed and started",
    },
    Text {
        ru: "Служба запущена",
        en: "Service started",
    },
    Text {
        ru: "Служба остановлена. Автозапуск сохранён",
        en: "Service stopped. Autostart is kept",
    },
    Text {
        ru: "Тип запуска: Automatic",
        en: "Startup type: Automatic",
    },
    Text {
        ru: "Тип запуска: Manual",
        en: "Startup type: Manual",
    },
    Text {
        ru: "Zapret 2 ещё не установлен",
        en: "Zapret 2 is not installed yet",
    },
    Text {
        ru: "Установлена актуальная версия, обновление не требуется ($tag)",
        en: "Already up to date, no update needed ($tag)",
    },
    Text {
        ru: "Найдена новая версия: $cur -> $tag",
        en: "New version found: $cur -> $tag",
    },
    Text {
        ru: "Резервная копия: $bak",
        en: "Backup: $bak",
    },
    Text {
        ru: "Служба запущена снова",
        en: "Service started again",
    },
    Text {
        ru: "Обновление завершено. guide.conf и список доменов сохранены",
        en: "Update finished. guide.conf and the domain list were kept",
    },
    Text {
        ru: "Ошибка: не удалось удалить службу. Перезагрузите Windows и повторите",
        en: "Error: could not remove the service. Restart Windows and retry",
    },
    Text {
        ru: "Служба winws2 удалена",
        en: "Service winws2 removed",
    },
    Text {
        ru: "Службы winws2 нет",
        en: "Service winws2 missing",
    },
    Text {
        ru: "Драйвер WinDivert удалён",
        en: "Driver WinDivert removed",
    },
    Text {
        ru: "Папка установки удалена",
        en: "Install folder removed",
    },
    Text {
        ru: "Готово",
        en: "Done",
    },
    Text {
        ru: "Загрузка новой версии",
        en: "Downloading the new version",
    },
    Text {
        ru: "Файл обновления повреждён",
        en: "The update file is corrupted",
    },
    Text {
        ru: "Нет контрольной суммы обновления",
        en: "The checksum of the update is missing",
    },
    Text {
        ru: "Контрольная сумма обновления не совпала",
        en: "The update checksum does not match",
    },
];
