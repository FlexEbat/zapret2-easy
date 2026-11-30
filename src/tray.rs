//! Значок в области уведомлений Windows. Работает только в Windows при включённой функции `tray`.

use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TrayCmd {
    Start,
    Stop,
    Quit,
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

        let show = MenuItem::new(
            if en {
                "Show window"
            } else {
                "Показать окно"
            },
            true,
            None,
        );
        let start = MenuItem::new(
            if en {
                "Start service"
            } else {
                "Запустить службу"
            },
            true,
            None,
        );
        let stop = MenuItem::new(
            if en {
                "Stop service"
            } else {
                "Остановить службу"
            },
            true,
            None,
        );
        let quit = MenuItem::new(if en { "Quit" } else { "Выход" }, true, None);
        let menu = Menu::new();
        for item in [&show, &start, &stop, &quit] {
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
        let (show_id, start_id, stop_id, quit_id) = (
            show.id().clone(),
            start.id().clone(),
            stop.id().clone(),
            quit.id().clone(),
        );
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = MenuEvent::receiver().recv() {
                use eframe::egui::ViewportCommand;
                if ev.id == show_id {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                } else if ev.id == start_id {
                    let _ = tx.send(TrayCmd::Start);
                } else if ev.id == stop_id {
                    let _ = tx.send(TrayCmd::Stop);
                } else if ev.id == quit_id {
                    let _ = tx.send(TrayCmd::Quit);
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
