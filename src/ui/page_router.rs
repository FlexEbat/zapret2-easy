use crate::app::App;
use crate::runner::{self};
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, TextEdit, Ui};

impl App {
    pub(crate) fn page_openwrt(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(self.s, "Роутер OpenWrt", "OpenWrt router"),
            t!(
                self.s,
                "OpenWrt 22.03+ с firewall4 и nftables, доступ по SSH от root",
                "OpenWrt 22.03+ with firewall4 and nftables, SSH access as root"
            ),
        );
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field_label(ui, t!(self.s, "Адрес роутера", "Router address"));
                    ui.add(TextEdit::singleline(&mut self.s.ow_host).desired_width(180.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, t!(self.s, "Порт SSH", "SSH port"));
                    ui.add(TextEdit::singleline(&mut self.s.ow_port).desired_width(72.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, t!(self.s, "Версия Zapret 2", "Zapret 2 version"));
                    ui.add(TextEdit::singleline(&mut self.s.ow_version).desired_width(120.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, t!(self.s, "Интерфейс LAN", "LAN interface"));
                    ui.add(TextEdit::singleline(&mut self.s.ow_lan).desired_width(96.0));
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Открыть SSH-терминал", "Open SSH terminal"),
                    true,
                    true,
                ) {
                    runner::open_ssh_terminal(&cmds::ow_ssh(&self.s));
                }
                if btn(
                    ui,
                    t!(self.s, "Проверить подключение", "Test connection"),
                    false,
                    !self.runner.is_busy(),
                ) {
                    self.start_ssh(cmds::ow_check(), ctx);
                }
            });
            ui.add_space(4.0);
            caption(ui, t!(self.s, "Кнопки «Выполнить» работают по ключу SSH без пароля. Интерактивный установщик запускайте в терминале", "The Run buttons need SSH key login without a password. Run the interactive installer in a terminal"));
        });
        let run = t!(self.s, "Выполнить", "Run");
        let blocks: [(&str, String, bool); 5] = [
            (
                t!(
                    self.s,
                    "1. Скачать официальный архив",
                    "1. Download the official archive"
                ),
                cmds::ow_download(&self.s),
                true,
            ),
            (
                t!(self.s, "2. Подобрать стратегию", "2. Find a strategy"),
                cmds::ow_blockcheck(&self.s),
                true,
            ),
            (
                t!(
                    self.s,
                    "3. Сохранить настройки и запустить установщик (в терминале)",
                    "3. Save settings and run the installer (in a terminal)"
                ),
                cmds::ow_install(&self.s),
                false,
            ),
            (
                t!(
                    self.s,
                    "4. Обновление с сохранением config и списков (в терминале)",
                    "4. Update keeping config and lists (in a terminal)"
                ),
                cmds::ow_update(&self.s),
                false,
            ),
            (
                t!(
                    self.s,
                    "5. Удаление (в терминале)",
                    "5. Uninstall (in a terminal)"
                ),
                cmds::ow_uninstall(),
                false,
            ),
        ];
        for (title, text, runnable) in blocks {
            ui.add_space(16.0);
            let clicked = card(ui, |ui| {
                code_block(ui, title, &text, if runnable { Some(run) } else { None })
            });
            if clicked {
                self.start_ssh(text, ctx);
            }
        }
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Управление службой", "Service control"));
            ui.horizontal(|ui| {
                for action in ["start", "stop", "enable", "disable"] {
                    if btn(ui, action, false, !self.runner.is_busy()) {
                        self.start_ssh(cmds::ow_service(action), ctx);
                    }
                }
            });
            ui.add_space(8.0);
            code_block(
                ui,
                t!(self.s, "Подключение", "Connection"),
                &cmds::ow_ssh(&self.s),
                None,
            );
        });
    }
}
