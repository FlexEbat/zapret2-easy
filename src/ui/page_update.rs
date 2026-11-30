use crate::app::App;
use crate::runner::Task;
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, Ui};

impl App {
    pub(crate) fn page_update(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(
                self.s,
                "Обновление с резервной копией",
                "Update with a backup"
            ),
            t!(
                self.s,
                "Установленные файлы сравниваются с официальным архивом",
                "Installed files are compared with the official archive"
            ),
        );
        card(ui, |ui| {
            muted(ui, t!(self.s, "Если комплект изменился, программа остановит службу, сохранит копию папки zapret-winws и заменит файлы. guide.conf и список доменов останутся", "If the bundle changed, the service is stopped, the zapret-winws folder is backed up and files are replaced. guide.conf and the domain list are kept"));
            ui.add_space(12.0);
            if btn(
                ui,
                t!(self.s, "Проверить и обновить", "Check and update"),
                true,
                self.win_free() && self.status.installed,
            ) {
                let sc = cmds::update(&self.s);
                self.start(Task::Update, sc, ctx);
            }
        });
    }
}
