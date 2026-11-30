use crate::app::App;
use crate::runner::Task;
use crate::theme::pal;
use crate::ui::widgets::*;
use crate::ui::Page;
use crate::{cmds, t};
use eframe::egui::{self, RichText, Ui};

impl App {
    pub(crate) fn page_check(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        header(
            ui,
            t!(self.s, "Проверка сайтов", "Site check"),
            t!(
                self.s,
                "Проверяет выборку из вашего набора сайтов и сравнивает с прошлой проверкой",
                "Tests a sample of your site set and compares with the previous check"
            ),
        );
        let list = self.check_domains();
        card(ui, |ui| {
            caption(
                ui,
                &format!(
                    "{} {}",
                    t!(self.s, "Будет проверено доменов:", "Domains to test:"),
                    list.len()
                ),
            );
            ui.add_space(4.0);
            muted(
                ui,
                t!(
                    self.s,
                    "Совет: запустите проверку до включения Zapret и после, чтобы увидеть разницу",
                    "Tip: run the check before enabling Zapret and after it to see the difference"
                ),
            );
            ui.add_space(8.0);
            if btn(
                ui,
                t!(self.s, "Проверить сайты", "Check sites"),
                true,
                self.win_free() && !list.is_empty(),
            ) {
                self.check_prev = std::mem::take(&mut self.check_cur);
                self.start(Task::SiteCheck, cmds::site_check(&list), ctx);
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Результат", "Result"));
            if self.check_cur.is_empty() {
                muted(ui, t!(self.s, "Проверок ещё не было", "No checks yet"));
            }
            let mut failed: Vec<String> = Vec::new();
            for (d, ok, ms) in &self.check_cur {
                if !*ok {
                    failed.push(d.clone());
                }
                ui.horizontal(|ui| {
                    dot(ui, if *ok { p.ok } else { p.err });
                    ui.label(RichText::new(d).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let prev = self.check_prev.iter().find(|r| &r.0 == d);
                        if let Some((_, pok, _)) = prev {
                            caption(
                                ui,
                                &format!(
                                    "{}: {}",
                                    t!(self.s, "раньше", "before"),
                                    if *pok {
                                        t!(self.s, "открывался", "opened")
                                    } else {
                                        t!(self.s, "не открывался", "failed")
                                    }
                                ),
                            );
                        }
                        caption(
                            ui,
                            &if *ok {
                                format!("{ms} {}", t!(self.s, "мс", "ms"))
                            } else {
                                t!(self.s, "не открывается", "unreachable").to_string()
                            },
                        );
                    });
                });
            }
            if !self.check_cur.is_empty() {
                ui.add_space(8.0);
                let ok_n = self.check_cur.iter().filter(|r| r.1).count();
                muted(
                    ui,
                    &format!(
                        "{} {ok_n} {} {}",
                        t!(self.s, "Открывается:", "Reachable:"),
                        t!(self.s, "из", "of"),
                        self.check_cur.len()
                    ),
                );
            }
            if !failed.is_empty() && !self.runner.is_busy() {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if btn(ui, t!(self.s, "Повторить подбор стратегии", "Search for a strategy again"), true, true) {
                        self.s.domains = failed.join("\n");
                        self.page = Page::Strategy;
                    }
                    caption(ui, t!(self.s, "В подбор попадут недоступные домены. Провайдер мог изменить фильтрацию", "Unreachable domains will go into the sweep. Your ISP may have changed filtering"));
                });
            }
        });
    }
}
