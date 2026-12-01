//! The Windows notification area icon. Works only on Windows with the `tray` feature on.

use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TrayCmd {
    Start,
    Stop,
    Quit,
}

/// The entries of the tray menu, in the order they are shown.
#[cfg_attr(not(all(windows, feature = "tray")), allow(dead_code))] // used by the icon, which exists on Windows only
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Show,
    Start,
    Stop,
    Quit,
}

#[cfg_attr(not(all(windows, feature = "tray")), allow(dead_code))] // used by the icon, which exists on Windows only
pub const MENU: [Item; 4] = [Item::Show, Item::Start, Item::Stop, Item::Quit];

#[cfg_attr(not(all(windows, feature = "tray")), allow(dead_code))] // used by the icon, which exists on Windows only
pub fn label(item: Item, en: bool) -> &'static str {
    match item {
        Item::Show => crate::i18n::tr(en, "Показать окно", "Show window"),
        Item::Start => crate::i18n::tr(en, "Запустить службу", "Start service"),
        Item::Stop => crate::i18n::tr(en, "Остановить службу", "Stop service"),
        Item::Quit => crate::i18n::tr(en, "Выход", "Quit"),
    }
}

/// The command a menu entry sends to the program. Showing the window needs none.
#[cfg_attr(not(all(windows, feature = "tray")), allow(dead_code))] // used by the icon, which exists on Windows only
pub fn command(item: Item) -> Option<TrayCmd> {
    match item {
        Item::Show => None,
        Item::Start => Some(TrayCmd::Start),
        Item::Stop => Some(TrayCmd::Stop),
        Item::Quit => Some(TrayCmd::Quit),
    }
}

/// What closing the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// The process ends.
    Exit,
    /// The window is hidden and the process stays, reachable from the tray.
    HideToTray,
}

pub fn close_action(tray_on: bool, quitting: bool) -> CloseAction {
    if tray_on && !quitting {
        CloseAction::HideToTray
    } else {
        CloseAction::Exit
    }
}

/// Whether this build can show a tray icon at all.
pub const SUPPORTED: bool = cfg!(all(windows, feature = "tray"));

/// The log line when the tray option had to be switched off.
pub fn failure_text(supported: bool, en: bool) -> &'static str {
    if supported {
        crate::i18n::tr(
            en,
            "Не удалось создать значок в трее, параметр выключен",
            "The tray icon could not be created, the option is switched off",
        )
    } else {
        crate::i18n::tr(
            en,
            "Значок в трее доступен только в Windows-сборке с этой функцией, параметр выключен",
            "The tray icon is available only in the Windows build that includes it, the option is switched off",
        )
    }
}

pub struct Tray {
    pub rx: Receiver<TrayCmd>,
    #[cfg(all(windows, feature = "tray"))]
    _icon: tray_icon::TrayIcon,
}

#[cfg(all(windows, feature = "tray"))]
impl Tray {
    pub fn new(ctx: &eframe::egui::Context, en: bool) -> Option<Self> {
        use tray_icon::menu::{Menu, MenuEvent, MenuItem};
        use tray_icon::{Icon, TrayIconBuilder};

        let items: Vec<(Item, MenuItem)> = MENU
            .iter()
            .map(|i| (*i, MenuItem::new(label(*i, en), true, None)))
            .collect();
        let menu = Menu::new();
        for (_, item) in &items {
            menu.append(item).ok()?;
        }
        let icon = Icon::from_rgba(crate::icon::rgba(32), 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("zapret2-easy")
            .with_icon(icon)
            .build()
            .ok()?;

        let (tx, rx) = std::sync::mpsc::channel();
        let ids: Vec<(Item, tray_icon::menu::MenuId)> =
            items.iter().map(|(i, m)| (*i, m.id().clone())).collect();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = MenuEvent::receiver().recv() {
                use eframe::egui::ViewportCommand;
                let item = ids.iter().find(|(_, id)| *id == ev.id).map(|(i, _)| *i);
                match item.map(|i| (i, command(i))) {
                    Some((Item::Show, _)) => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    Some((_, Some(cmd))) => {
                        let _ = tx.send(cmd);
                    }
                    _ => {}
                }
                ctx.request_repaint();
            }
        });
        Some(Self { rx, _icon: tray })
    }
}

#[cfg(not(all(windows, feature = "tray")))]
impl Tray {
    pub fn new(_ctx: &eframe::egui::Context, _en: bool) -> Option<Self> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s3_4_the_menu_has_show_start_stop_quit_in_that_order() {
        assert_eq!(MENU, [Item::Show, Item::Start, Item::Stop, Item::Quit]);
    }

    #[test]
    fn s3_4_every_entry_has_a_different_label_in_each_language() {
        for item in MENU {
            assert_ne!(label(item, false), label(item, true), "{item:?}");
            assert!(!label(item, true).is_empty());
        }
        let mut en: Vec<&str> = MENU.iter().map(|i| label(*i, true)).collect();
        en.sort();
        en.dedup();
        assert_eq!(en.len(), 4);
    }

    #[test]
    fn s3_4_menu_entries_map_to_commands() {
        assert_eq!(command(Item::Show), None);
        assert_eq!(command(Item::Start), Some(TrayCmd::Start));
        assert_eq!(command(Item::Stop), Some(TrayCmd::Stop));
        assert_eq!(command(Item::Quit), Some(TrayCmd::Quit));
    }

    #[test]
    fn s3_4_closing_the_window_hides_it_only_when_the_tray_is_on_and_the_user_has_not_quit() {
        assert_eq!(close_action(true, false), CloseAction::HideToTray);
        assert_eq!(close_action(false, false), CloseAction::Exit);
        assert_eq!(close_action(true, true), CloseAction::Exit);
        assert_eq!(close_action(false, true), CloseAction::Exit);
    }

    #[test]
    fn s3_5_the_failure_line_explains_why_in_both_languages() {
        for supported in [false, true] {
            let (ru, en) = (
                failure_text(supported, false),
                failure_text(supported, true),
            );
            assert_ne!(ru, en);
            assert!(en.ends_with("switched off"), "{en}");
        }
        assert_ne!(failure_text(true, true), failure_text(false, true));
    }

    #[test]
    fn s3_5_a_build_without_the_tray_cannot_create_one() {
        if !SUPPORTED {
            let ctx = eframe::egui::Context::default();
            assert!(Tray::new(&ctx, true).is_none());
        }
    }
}
