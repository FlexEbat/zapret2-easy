use crate::app::App;
use crate::runner::Task;
use crate::theme::pal;
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, Button, RichText, Ui};

impl App {
    pub(crate) fn page_remove(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(self.s, "Удаление Zapret 2", "Uninstall Zapret 2"),
            t!(
                self.s,
                "Останавливает программу и убирает службу winws2",
                "Stops the program and removes the winws2 service"
            ),
        );
        card(ui, |ui| {
            ui.checkbox(
                &mut self.s.remove_windivert,
                t!(
                    self.s,
                    "Удалить драйвер WinDivert, если он не нужен другим программам",
                    "Remove the WinDivert driver if no other program needs it"
                ),
            );
            ui.checkbox(
                &mut self.s.remove_files,
                t!(
                    self.s,
                    "Удалить папку установки",
                    "Delete the install folder"
                ),
            );
            ui.add_space(12.0);
            let label = RichText::new(t!(self.s, "Удалить", "Uninstall")).color(pal().err);
            if ui
                .add_enabled(
                    self.win_free(),
                    Button::new(label).min_size(egui::vec2(0.0, 36.0)),
                )
                .clicked()
            {
                let sc = cmds::uninstall(&self.s);
                self.start_checked(Task::Uninstall, sc, ctx);
            }
        });
    }
}
