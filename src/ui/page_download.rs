use crate::app::App;
use crate::runner::Task;
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, TextEdit, Ui};

impl App {
    pub(crate) fn page_download(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Загрузка комплекта", "Download the bundle"), t!(self.s, "Официальный релиз из репозитория bol-van/zapret2, контрольные суммы сверяются с sha256sum.txt релиза", "The official release from bol-van/zapret2, checksums are verified against the release sha256sum.txt"));
        card(ui, |ui| {
            field_label(ui, t!(self.s, "Папка установки", "Install folder"));
            ui.add(TextEdit::singleline(&mut self.s.install_dir).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            caption(ui, t!(self.s, "Источник: github.com/bol-van/zapret2, последний релиз. Нужен 64-разрядный Windows 10/11 и права администратора", "Source: github.com/bol-van/zapret2, latest release. Needs 64-bit Windows 10/11 and administrator rights"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Скачать и проверить", "Download and verify"),
                    true,
                    self.win_free(),
                ) {
                    let sc = cmds::download(&self.s);
                    self.start_checked(Task::Download, sc, ctx);
                }
                if self.status.installed {
                    let v = if self.status.version.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", self.status.version)
                    };
                    caption(
                        ui,
                        &format!(
                            "{}{v}",
                            t!(
                                self.s,
                                "Комплект уже установлен, повторная загрузка перезапишет файлы",
                                "Already installed; downloading again overwrites the files"
                            )
                        ),
                    );
                }
            });
        });
    }
}
