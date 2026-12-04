//! Page enum, routing and shared widgets.

pub mod page_app;
pub mod page_check;
pub mod page_download;
pub mod page_overview;
pub mod page_preview;
pub mod page_remove;
pub mod page_router;
pub mod page_service;
pub mod page_settings;
pub mod page_sweep;
pub mod page_update;
pub mod widgets;

use crate::i18n;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Overview,
    Download,
    Strategy,
    Launch,
    Check,
    Autostart,
    Update,
    Remove,
    OpenWrt,
    Settings,
    Application,
}

pub(crate) const PAGES: [Page; 11] = [
    Page::Overview,
    Page::Download,
    Page::Strategy,
    Page::Settings,
    Page::Launch,
    Page::Check,
    Page::Autostart,
    Page::Update,
    Page::Remove,
    Page::OpenWrt,
    Page::Application,
];

pub(crate) fn page_name(p: Page, en: bool) -> &'static str {
    match p {
        Page::Overview => i18n::tr(en, "Обзор", "Overview"),
        Page::Download => i18n::tr(en, "Загрузка", "Download"),
        Page::Strategy => i18n::tr(en, "Подбор стратегий", "Strategy sweep"),
        Page::Launch => i18n::tr(en, "Конфигурация", "Configuration"),
        Page::Check => i18n::tr(en, "Проверка сайтов", "Site check"),
        Page::Autostart => i18n::tr(en, "Автозапуск", "Autostart"),
        Page::Update => i18n::tr(en, "Обновление", "Update"),
        Page::Remove => i18n::tr(en, "Удаление", "Uninstall"),
        Page::OpenWrt => i18n::tr(en, "Роутер OpenWrt", "OpenWrt router"),
        Page::Settings => i18n::tr(en, "Настройки", "Settings"),
        Page::Application => i18n::tr(en, "Приложение", "Application"),
    }
}
