use crate::app::{App, Kind};
use crate::model::storage::{self};
use crate::runner::{self, Task};
use crate::ui::widgets::*;
use crate::{cmds, t};
use eframe::egui::{self, TextEdit, Ui};

impl App {
    pub(crate) fn page_application(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(self.s, "Приложение", "Application"),
            t!(
                self.s,
                "Язык, тема, значок в трее, перенос настроек, диагностика и обновление программы",
                "Language, theme, tray icon, settings transfer, diagnostics and app updates"
            ),
        );
        card(ui, |ui| {
            h2(ui, t!(self.s, "Внешний вид", "Appearance"));
            ui.horizontal(|ui| {
                field_label(ui, t!(self.s, "Язык", "Language"));
                ui.selectable_value(
                    &mut self.s.en,
                    false,
                    crate::i18n::tr(false, "Русский", "Russian"),
                );
                ui.selectable_value(&mut self.s.en, true, "English");
                ui.add_space(24.0);
                field_label(ui, t!(self.s, "Тема", "Theme"));
                ui.selectable_value(&mut self.s.light, false, t!(self.s, "Тёмная", "Dark"));
                ui.selectable_value(&mut self.s.light, true, t!(self.s, "Светлая", "Light"));
            });
            ui.add_space(8.0);
            if ui
                .checkbox(
                    &mut self.s.tray,
                    t!(
                        self.s,
                        "Сворачивать в трей при закрытии окна (Windows)",
                        "Minimize to the tray when the window is closed (Windows)"
                    ),
                )
                .changed()
            {
                self.set_tray(ctx);
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Перенос настроек", "Settings transfer"));
            field_label(
                ui,
                t!(self.s, "Файл настроек (JSON)", "Settings file (JSON)"),
            );
            ui.add(TextEdit::singleline(&mut self.s.cfg_path).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Экспорт", "Export"), false, true) {
                    match storage::export_to(&self.s.cfg_path.clone(), &self.s, &self.cfg) {
                        Ok(_) => self.push(
                            Kind::Ok,
                            format!(
                                "{} {}",
                                t!(self.s, "Настройки сохранены:", "Settings exported:"),
                                self.s.cfg_path
                            ),
                        ),
                        Err(e) => self.push(
                            Kind::Err,
                            format!(
                                "{} {e}",
                                t!(self.s, "Не удалось экспортировать:", "Export failed:")
                            ),
                        ),
                    }
                }
                if btn(ui, t!(self.s, "Импорт", "Import"), false, true) {
                    let path = self.s.cfg_path.clone();
                    match storage::import_from(&path) {
                        Ok(loaded) => {
                            let mut imported = loaded.app;
                            imported.cfg_path = path;
                            self.s = imported;
                            self.cfg = loaded.cfg;
                            self.persist();
                            for name in loaded.reset {
                                let text = format!(
                                    "{} {name}",
                                    t!(
                                        self.s,
                                        "Недопустимое значение, взято значение по умолчанию:",
                                        "Invalid value, the default is used for:"
                                    )
                                );
                                self.push(Kind::Err, text);
                            }
                            self.push(
                                Kind::Ok,
                                t!(self.s, "Настройки загружены", "Settings imported"),
                            );
                        }
                        Err(e) => {
                            let text = format!(
                                "{} {}",
                                t!(self.s, "Не удалось импортировать:", "Import failed:"),
                                e.describe(self.s.en)
                            );
                            self.push(Kind::Err, text);
                        }
                    }
                }
            });
            caption(
                ui,
                t!(
                    self.s,
                    "В файл попадают пути, списки доменов, стратегии и профили",
                    "The file contains paths, domain lists, strategies and profiles"
                ),
            );
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Диагностика", "Diagnostics"));
            muted(ui, t!(self.s, "Собирает версию Windows, состояние службы и драйвера, guide.conf и журнал в один текстовый файл в «Документах». В файл попадут ваши домены, проверьте его перед отправкой", "Collects the Windows version, service and driver state, guide.conf and the log into one text file in Documents. It includes your domains, review it before sharing"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Собрать диагностику", "Collect diagnostics"),
                    true,
                    self.win_free(),
                ) {
                    let log_file = std::env::temp_dir().join("zapret2-easy-applog.txt");
                    let lines: Vec<String> = self.log.iter().map(|l| l.1.clone()).collect();
                    let text = cmds::report_log(&lines);
                    let _ = std::fs::write(&log_file, text);
                    let sc = cmds::diagnostics(&self.s, &log_file.to_string_lossy());
                    self.start(Task::Diagnostics, sc, ctx);
                }
                if let Some(path) = self.diag_path.clone() {
                    if btn(
                        ui,
                        t!(self.s, "Показать в папке", "Show in folder"),
                        false,
                        cfg!(windows),
                    ) {
                        runner::show_in_folder(&path);
                    }
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Обновление программы", "App update"));
            caption(
                ui,
                &format!(
                    "{} {}",
                    t!(self.s, "Текущая версия:", "Current version:"),
                    env!("CARGO_PKG_VERSION")
                ),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(
                    ui,
                    t!(self.s, "Проверить обновления", "Check for updates"),
                    false,
                    self.win_free(),
                ) {
                    self.start(Task::SelfCheck, cmds::self_check(), ctx);
                }
                if let Some((tag, url, sums)) = self.update_info.clone() {
                    if btn(
                        ui,
                        &format!(
                            "{} {tag}",
                            t!(
                                self.s,
                                "Установить и перезапустить:",
                                "Install and restart:"
                            )
                        ),
                        true,
                        self.win_free(),
                    ) {
                        if let Ok(exe) = std::env::current_exe() {
                            let sc = cmds::self_update(&url, &sums, &exe.to_string_lossy(), std::process::id());
                            match sc {
                                Ok(sc) => self.start(Task::SelfUpdate, sc, ctx),
                                Err(_) => {
                                    let text = t!(
                                        self.s,
                                        "Адрес обновления не из релизов этой программы, обновление отменено",
                                        "The update address is not a release of this program, the update was cancelled"
                                    );
                                    self.push(Kind::Err, text.to_string());
                                }
                            }
                        }
                    }
                }
            });
            if !self.update_msg.is_empty() {
                ui.add_space(4.0);
                muted(ui, &self.update_msg.clone());
            }
        });
    }
}
