//! Page enum, routing and shared widgets.

pub mod page_app;
pub mod page_check;
pub mod page_download;
pub mod page_overview;
pub mod page_preview;
pub mod page_remove;
pub mod page_router;
pub mod page_service;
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
}

pub(crate) const PAGES: [Page; 10] = [
    Page::Overview,
    Page::Download,
    Page::Strategy,
    Page::Launch,
    Page::Check,
    Page::Autostart,
    Page::Update,
    Page::Remove,
    Page::OpenWrt,
    Page::Settings,
];

pub(crate) fn page_name(p: Page, en: bool) -> &'static str {
    let (ru, e) = match p {
        Page::Overview => ("Обзор", "Overview"),
        Page::Download => ("Загрузка", "Download"),
        Page::Strategy => ("Подбор стратегий", "Strategy sweep"),
        Page::Launch => ("Конфигурация", "Configuration"),
        Page::Check => ("Проверка сайтов", "Site check"),
        Page::Autostart => ("Автозапуск", "Autostart"),
        Page::Update => ("Обновление", "Update"),
        Page::Remove => ("Удаление", "Uninstall"),
        Page::OpenWrt => ("Роутер OpenWrt", "OpenWrt router"),
        Page::Settings => ("Настройки", "Settings"),
    };
    i18n::tr(en, ru, e)
}
