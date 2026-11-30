use crate::app::App;
use crate::runner::Task;
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, Ui};

impl App {
    pub(crate) fn page_autostart(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Автозапуск вместе с Windows", "Start with Windows"), t!(self.s, "Служба winws2 с проверенной конфигурацией. Её можно остановить и включить вручную", "The winws2 service with your verified configuration. You can stop and start it manually"));
        card(ui, |ui| {
            let free = self.win_free();
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Установить службу", "Install the service"),
                    true,
                    free && self.status.conf,
                ) {
                    let sc = cmds::service_install(&self.s);
                    self.start(Task::ServiceInstall, sc, ctx);
                }
                if !self.status.conf {
                    caption(
                        ui,
                        t!(
                            self.s,
                            "Сначала сохраните конфигурацию",
                            "Save the configuration first"
                        ),
                    );
                }
            });
            ui.add_space(8.0);
            let has = self.status.service == "Running" || self.status.service == "Stopped";
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Запустить", "Start"),
                    false,
                    free && has && self.status.service == "Stopped",
                ) {
                    self.start(Task::ServiceCtl, cmds::service_start(), ctx);
                }
                if btn(
                    ui,
                    t!(self.s, "Временно остановить", "Stop for now"),
                    false,
                    free && self.status.service == "Running",
                ) {
                    self.start(Task::ServiceCtl, cmds::service_stop(), ctx);
                }
                if btn(
                    ui,
                    t!(self.s, "Включить автозапуск", "Enable autostart"),
                    false,
                    free && has,
                ) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(true), ctx);
                }
                if btn(
                    ui,
                    t!(self.s, "Отключить автозапуск", "Disable autostart"),
                    false,
                    free && has,
                ) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(false), ctx);
                }
            });
        });
    }
}
