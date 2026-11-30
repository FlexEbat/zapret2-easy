use crate::app::{App, Kind};
use crate::runner::Task;
use crate::ui::widgets::*;
use crate::{cmds, domains, t};
use eframe::egui::{self, ScrollArea, TextEdit, TextStyle, Ui};

impl App {
    pub(crate) fn page_launch(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(
                self.s,
                "Конфигурация и пробный запуск",
                "Configuration and trial run"
            ),
            t!(
                self.s,
                "Файлы guide.conf и guide-hosts.txt можно править вручную",
                "guide.conf and guide-hosts.txt can be edited by hand"
            ),
        );
        card(ui, |ui| {
            let hostlist_label = t!(self.s, "Применять только к доменам из списка (по умолчанию стратегия работает для всего трафика)", "Apply only to the listed domains (by default the strategy covers all traffic)");
            ui.checkbox(&mut self.s.legacy_mut().use_hostlist, hostlist_label);
            if self.s.legacy().use_hostlist {
                field_label(
                    ui,
                    t!(
                        self.s,
                        "Список доменов, по одному на строку",
                        "Domain list, one per line"
                    ),
                );
                ScrollArea::vertical()
                    .id_source("hosts_list")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut self.s.legacy_mut().hosts)
                                .font(TextStyle::Monospace)
                                .desired_rows(6)
                                .desired_width(f32::INFINITY),
                        );
                    });
                let n = self
                    .s
                    .legacy()
                    .hosts
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .count();
                caption(
                    ui,
                    &format!(
                        "{} {n}. {} {}",
                        t!(self.s, "Доменов:", "Domains:"),
                        t!(self.s, "Рекомендуется до", "Recommended up to"),
                        domains::LIMIT
                    ),
                );
                ui.horizontal(|ui| {
                    if btn(
                        ui,
                        t!(self.s, "Очистить и убрать дубли", "Clean and deduplicate"),
                        false,
                        true,
                    ) {
                        let (out, r) = domains::clean(&self.s.legacy().hosts, domains::LIMIT);
                        self.s.legacy_mut().hosts = out;
                        self.report(&r);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.s.list_src)
                            .hint_text(t!(
                                self.s,
                                "Путь к файлу или ссылка на список",
                                "File path or URL of a list"
                            ))
                            .desired_width(420.0),
                    );
                    let has = !self.s.list_src.trim().is_empty();
                    if btn(
                        ui,
                        t!(self.s, "Импорт", "Import"),
                        false,
                        has && !self.runner.is_busy(),
                    ) {
                        let src = self.s.list_src.trim().to_string();
                        if src.starts_with("http://") || src.starts_with("https://") {
                            self.list_buf.clear();
                            self.start(Task::ImportUrl, cmds::import_url(&src), ctx);
                        } else {
                            match std::fs::read_to_string(&src) {
                                Ok(text) => self.merge_list(&text),
                                Err(e) => self.push(
                                    Kind::Err,
                                    format!(
                                        "{} {e}",
                                        t!(
                                            self.s,
                                            "Не удалось прочитать файл:",
                                            "Could not read the file:"
                                        )
                                    ),
                                ),
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(
                ui,
                t!(self.s, "Предпросмотр guide.conf", "guide.conf preview"),
            );
            let mut preview = cmds::build_conf(&self.s)
                .map(|c| c.conf.replace("\r\n", "\n"))
                .unwrap_or_else(|| {
                    t!(
                        self.s,
                        "Выберите стратегию на предыдущем шаге",
                        "Pick a strategy on the previous step"
                    )
                    .into()
                });
            ui.add(
                TextEdit::multiline(&mut preview)
                    .font(TextStyle::Monospace)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let has = !self.s.legacy().tls_strategy.trim().is_empty()
                    || !self.s.legacy().quic_strategy.trim().is_empty();
                if btn(
                    ui,
                    t!(self.s, "Сохранить конфигурацию", "Save configuration"),
                    true,
                    has,
                ) {
                    self.save_conf();
                }
                if btn(
                    ui,
                    t!(
                        self.s,
                        "Проверить конфигурацию",
                        "Validate the configuration"
                    ),
                    false,
                    self.win_free() && self.status.conf,
                ) {
                    let exe = cmds::winws_exe(&self.s);
                    let cwd = cmds::winws_dir(&self.s);
                    let args = vec![
                        "--dry-run".to_string(),
                        format!("@{}", cmds::conf_path(&self.s)),
                    ];
                    self.push(Kind::Cmd, "> winws2.exe --dry-run @guide.conf");
                    self.runner
                        .run_program(Task::ConfCheck, &exe, &args, Some(&cwd), ctx);
                }
                if btn(
                    ui,
                    t!(self.s, "Пробный запуск", "Trial run"),
                    false,
                    self.win_free() && self.status.conf,
                ) {
                    let exe = cmds::winws_exe(&self.s);
                    let cwd = cmds::winws_dir(&self.s);
                    let mut conf_file = cmds::conf_path(&self.s);
                    if self.debug_trial {
                        let debug = conf_file.replace("guide.conf", "guide-debug.conf");
                        let body = std::fs::read_to_string(&conf_file).unwrap_or_default();
                        let _ = std::fs::write(&debug, format!("--debug=1\r\n{body}"));
                        conf_file = debug;
                    }
                    let arg = format!("@{conf_file}");
                    self.push(Kind::Cmd, "> winws2.exe @guide.conf");
                    self.trial = true;
                    self.runner
                        .run_program(Task::Trial, &exe, &[arg], Some(&cwd), ctx);
                }
                if btn(ui, t!(self.s, "Остановить", "Stop"), false, self.trial) {
                    self.runner.stop();
                }
            });
            ui.checkbox(
                &mut self.debug_trial,
                t!(
                    self.s,
                    "Подробный журнал пробного запуска (--debug)",
                    "Verbose trial log (--debug)"
                ),
            );
            ui.add_space(4.0);
            caption(ui, t!(self.s, "В пробном режиме откройте проверяемые сайты в браузере, затем нажмите «Остановить». Ошибки конфигурации видны в журнале при включённом --debug", "In the trial run open your sites in a browser, then press Stop. Configuration errors show up in the log when --debug is on"));
        });
    }
}
