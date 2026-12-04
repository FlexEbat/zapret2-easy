//! Script messages as `Text` pairs. Scripts are written in English; the Russian interface swaps in the Russian message.
use crate::model::validate::ErrorCode;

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

/// Short explanations of technical words, key in lower case, `glossary.<term>` of section 6.
pub const GLOSSARY: &[(&str, Text)] = &[
    (
        "dpi",
        Text {
            ru: "Система провайдера, которая разбирает содержимое трафика и блокирует сайты.",
            en: "The provider's system that inspects traffic content and blocks sites.",
        },
    ),
    (
        "sni",
        Text {
            ru: "Имя сайта, которое открыто передаётся в начале защищённого соединения.",
            en: "The site name sent in the clear at the start of a secure connection.",
        },
    ),
    (
        "tls",
        Text {
            ru: "Шифрование, которое защищает обычные сайты (HTTPS).",
            en: "The encryption that protects ordinary secure websites (HTTPS).",
        },
    ),
    (
        "tcp",
        Text {
            ru: "Надёжный способ передачи данных, на котором работает большинство сайтов.",
            en: "A reliable way of sending data that most websites use.",
        },
    ),
    (
        "udp",
        Text {
            ru: "Быстрый способ передачи данных без подтверждений, его используют звонки и игры.",
            en: "A fast way of sending data without confirmations, used by calls and games.",
        },
    ),
    (
        "quic",
        Text {
            ru: "Новый быстрый протокол защищённых сайтов (HTTP/3), работающий поверх UDP.",
            en: "The newer fast protocol for secure websites (HTTP/3), built on UDP.",
        },
    ),
    (
        "ttl",
        Text {
            ru: "Число пересылок, после которого пакет отбрасывается; им управляют, чтобы пакет не дошёл до сайта.",
            en: "The number of hops after which a packet is dropped; set low so a packet never reaches the site.",
        },
    ),
    (
        "mss",
        Text {
            ru: "Самый большой кусок данных, который можно отправить в одном пакете TCP.",
            en: "The largest chunk of data that may be sent in one TCP packet.",
        },
    ),
    (
        "ip",
        Text {
            ru: "Адрес компьютера или сайта в сети.",
            en: "The address of a computer or a site on the network.",
        },
    ),
    (
        "ipv4",
        Text {
            ru: "Старый вид адресов из четырёх чисел, например 192.168.1.1.",
            en: "The older kind of address made of four numbers, such as 192.168.1.1.",
        },
    ),
    (
        "ipv6",
        Text {
            ru: "Новый вид длинных адресов с буквами и двоеточиями.",
            en: "The newer kind of long address with letters and colons.",
        },
    ),
    (
        "port",
        Text {
            ru: "Номер от 1 до 65535, по которому программа на компьютере принимает данные; сайты чаще всего используют 443.",
            en: "A number from 1 to 65535 that tells which program receives data; secure sites usually use 443.",
        },
    ),
    (
        "domain",
        Text {
            ru: "Имя сайта, например example.com.",
            en: "The name of a site, such as example.com.",
        },
    ),
    (
        "hostlist",
        Text {
            ru: "Файл со списком сайтов, к которым применяется метод.",
            en: "A file with the sites a method is applied to.",
        },
    ),
    (
        "ipset",
        Text {
            ru: "Файл со списком IP-адресов, к которым применяется метод.",
            en: "A file with the IP addresses a method is applied to.",
        },
    ),
    (
        "payload",
        Text {
            ru: "Вид содержимого пакета, например начало защищённого соединения.",
            en: "The kind of content in a packet, such as the start of a secure connection.",
        },
    ),
    (
        "profile",
        Text {
            ru: "Набор условий и методов: какой трафик выбрать и что с ним сделать.",
            en: "A set of conditions and methods: which traffic to pick and what to do with it.",
        },
    ),
    (
        "flow",
        Text {
            ru: "Одно соединение между вашим компьютером и сервером.",
            en: "One connection between your computer and a server.",
        },
    ),
    (
        "window size",
        Text {
            ru: "Сколько данных можно отправить, не дожидаясь подтверждения.",
            en: "How much data may be sent without waiting for a confirmation.",
        },
    ),
    (
        "checksum",
        Text {
            ru: "Число, по которому проверяют, что пакет не повреждён.",
            en: "A number used to check that a packet is not damaged.",
        },
    ),
    (
        "fragment",
        Text {
            ru: "Часть сообщения, разрезанного на несколько пакетов.",
            en: "One piece of a message that was cut into several packets.",
        },
    ),
    (
        "syn",
        Text {
            ru: "Пакет, которым начинается соединение.",
            en: "The packet that starts a connection.",
        },
    ),
    (
        "rst",
        Text {
            ru: "Пакет, который сразу обрывает соединение.",
            en: "The packet that cuts a connection at once.",
        },
    ),
    (
        "ack",
        Text {
            ru: "Пакет-подтверждение, что данные получены.",
            en: "The packet confirming that data was received.",
        },
    ),
    (
        "windivert",
        Text {
            ru: "Драйвер Windows, который перехватывает сетевые пакеты для программы.",
            en: "The Windows driver that lets the program catch network packets.",
        },
    ),
    (
        "nfqueue",
        Text {
            ru: "Механизм Linux и OpenWrt, который передаёт пакеты программе на обработку.",
            en: "The Linux and OpenWrt mechanism that hands packets to the program.",
        },
    ),
    (
        "blob",
        Text {
            ru: "Именованный набор байтов или файл, который методы отправляют как поддельный пакет.",
            en: "A named set of bytes or a file that methods send as a fake packet.",
        },
    ),
    (
        "lua",
        Text {
            ru: "Язык скриптов, на котором написаны методы обхода.",
            en: "The scripting language the bypass methods are written in.",
        },
    ),
    (
        "ssid",
        Text {
            ru: "Имя сети Wi-Fi.",
            en: "The name of a Wi-Fi network.",
        },
    ),
    (
        "nlm",
        Text {
            ru: "Служба Windows, которая определяет сеть, к которой вы подключены.",
            en: "The Windows service that recognises which network you are connected to.",
        },
    ),
];

/// The text of an error code, `error.<code>` of the interface.
pub fn error_text(code: ErrorCode) -> Text {
    match code {
        ErrorCode::Required => Text {
            ru: "Укажите значение.",
            en: "Enter a value.",
        },
        ErrorCode::TooLong => Text {
            ru: "Значение слишком длинное.",
            en: "The value is too long.",
        },
        ErrorCode::NotInteger => Text {
            ru: "Нужно целое число без лишних знаков.",
            en: "A whole number is needed, without extra signs.",
        },
        ErrorCode::OutOfRange => Text {
            ru: "Число вне допустимых границ.",
            en: "The number is outside the allowed range.",
        },
        ErrorCode::BadPort => Text {
            ru: "Порт должен быть числом от 1 до 65535 или диапазоном.",
            en: "A port must be a number from 1 to 65535 or a range.",
        },
        ErrorCode::BadIcmp => Text {
            ru: "Тип ICMP: число от 0 до 255, можно через двоеточие, или звёздочка.",
            en: "An ICMP type is a number from 0 to 255, optionally with a colon, or a star.",
        },
        ErrorCode::BadIpProto => Text {
            ru: "Номер протокола должен быть от 0 до 255 или звёздочкой.",
            en: "A protocol number must be from 0 to 255 or a star.",
        },
        ErrorCode::BadCounter => Text {
            ru: "Не удалось разобрать счётчик пакетов.",
            en: "The packet counter could not be read.",
        },
        ErrorCode::BadMarker => Text {
            ru: "Не удалось разобрать место в пакете.",
            en: "The place in the packet could not be read.",
        },
        ErrorCode::BadHex => Text {
            ru: "Нужны шестнадцатеричные байты вида 0x00ff, чётным числом цифр.",
            en: "Hexadecimal bytes like 0x00ff are needed, with an even number of digits.",
        },
        ErrorCode::BadIdent => Text {
            ru: "Имя из латинских букв, цифр и подчёркивания, не слово языка Lua.",
            en: "A name of Latin letters, digits and underscores that is not a Lua word.",
        },
        ErrorCode::BadBlob => Text {
            ru: "Блок данных записывается как имя:0x… или имя:@файл.",
            en: "A blob is written as name:0x... or name:@file.",
        },
        ErrorCode::BadDomain => Text {
            ru: "В домене допустимы латинские буквы, цифры, дефис и точки.",
            en: "A domain may hold Latin letters, digits, hyphens and dots.",
        },
        ErrorCode::BadAddress => Text {
            ru: "Нужен адрес IPv4 или IPv6, при желании с длиной префикса.",
            en: "An IPv4 or IPv6 address is needed, optionally with a prefix length.",
        },
        ErrorCode::BadPath => Text {
            ru: "Путь не должен быть пустым и содержать кавычки или вертикальную черту.",
            en: "A path must not be empty or contain quotes or a vertical bar.",
        },
        ErrorCode::BadChoice => Text {
            ru: "Выберите одно из допустимых значений.",
            en: "Pick one of the allowed values.",
        },
        ErrorCode::BadTimeouts => Text {
            ru: "Нужно три или четыре числа через двоеточие, каждое до 86400.",
            en: "Three or four numbers separated by colons are needed, each up to 86400.",
        },
        ErrorCode::BadAutoTtl => Text {
            ru: "Формат: поправка, затем наименьшее и наибольшее значение, например -1,3-20.",
            en: "The format is a shift, then the lowest and highest value, such as -1,3-20.",
        },
        ErrorCode::BadName => Text {
            ru: "Имя: до 40 латинских букв, цифр, дефисов и подчёркиваний.",
            en: "A name has up to 40 Latin letters, digits, hyphens and underscores.",
        },
        ErrorCode::DuplicateName => Text {
            ru: "Такое имя уже есть.",
            en: "This name is already used.",
        },
        ErrorCode::UnknownId => Text {
            ru: "Такой настройки нет в каталоге.",
            en: "This setting is not in the catalog.",
        },
        ErrorCode::UnknownTemplate => Text {
            ru: "Такого шаблона нет.",
            en: "There is no such template.",
        },
        ErrorCode::TemplateCycle => Text {
            ru: "Шаблоны подключают друг друга по кругу.",
            en: "Templates import each other in a circle.",
        },
        ErrorCode::MissingRequired => Text {
            ru: "Для этой настройки нужна другая настройка.",
            en: "This setting needs another setting.",
        },
        ErrorCode::Conflict => Text {
            ru: "Эта настройка исключает другую, заданную вместе с ней.",
            en: "This setting excludes another one that is also set.",
        },
        ErrorCode::NotForTarget => Text {
            ru: "Эта настройка не работает на выбранной системе.",
            en: "This setting does not work on the chosen system.",
        },
        ErrorCode::ControlCharacter => Text {
            ru: "Служебные символы в значении не допускаются.",
            en: "Control characters are not allowed in a value.",
        },
        ErrorCode::ContainsSpace => Text {
            ru: "Пробелы в значении не допускаются.",
            en: "Spaces are not allowed in a value.",
        },
    }
}
