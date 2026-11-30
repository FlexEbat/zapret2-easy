use crate::app::App;
use crate::runner::Task;
use crate::sweep::{self};
use crate::theme::pal;
use crate::ui::widgets::*;
use crate::ui::Page;
use crate::{domains, explain, t};
use eframe::egui::{self, RichText, ScrollArea, TextEdit, TextStyle, Ui};

impl App {
    pub(crate) fn page_strategy(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        let en = self.s.en;
        header(
            ui,
            t!(self.s, "Подбор стратегий", "Strategy sweep"),
            t!(self.s, "Проверка широкого набора сайтов и план из минимума стратегий, который открывает как можно больше", "Tests a broad set of sites and builds a plan from the fewest strategies that unblock as many as possible"),
        );
        card(ui, |ui| {
            h2(ui, t!(self.s, "Сайты для проверки", "Sites to test"));
            ScrollArea::vertical()
                .id_source("sweep_list")
                .max_height(140.0)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.s.domains)
                            .font(TextStyle::Monospace)
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                });
            let n = domains::clean(&self.s.domains, 1000).1.kept;
            caption(ui, &format!("{} {n}. {}", t!(self.s, "Доменов:", "Domains:"), t!(self.s, "Чем шире и разнообразнее набор, тем надёжнее вывод. До 100", "The broader and more varied the set, the more reliable the result. Up to 100")));
            ui.horizontal(|ui| {
                if small_btn(
                    ui,
                    t!(self.s, "Широкий набор по умолчанию", "Broad default set"),
                    true,
                ) {
                    self.s.domains = domains::DEFAULT_SWEEP.to_string();
                }
                if small_btn(
                    ui,
                    t!(self.s, "Очистить и убрать дубли", "Clean and deduplicate"),
                    true,
                ) {
                    let (out, r) = domains::clean(&self.s.domains, domains::LIMIT);
                    self.s.domains = out;
                    self.report(&r);
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Подбор", "Sweep"));
            ui.horizontal(|ui| {
                field_label(ui, t!(self.s, "Глубина", "Depth"));
                let names_ru = ["Очень быстро", "Быстро", "Стандартно", "Полностью"];
                let names_en = ["Very quick", "Quick", "Standard", "Full"];
                let cur = self.s.scan_level.min(3);
                egui::ComboBox::from_id_source("scan")
                    .selected_text(if en { names_en[cur] } else { names_ru[cur] })
                    .show_ui(ui, |ui| {
                        for i in 0..4 {
                            ui.selectable_value(
                                &mut self.s.scan_level,
                                i,
                                if en { names_en[i] } else { names_ru[i] },
                            );
                        }
                    });
                let count = sweep::tls_candidates(cur).len();
                caption(
                    ui,
                    &format!(
                        "{count} {} · ≈ {} {}",
                        t!(self.s, "стратегий", "strategies"),
                        sweep::estimate_secs(count) / 60 + 1,
                        t!(self.s, "мин", "min")
                    ),
                );
            });
            ui.add_space(4.0);
            ui.checkbox(
                &mut self.s.test_http3,
                t!(
                    self.s,
                    "Проверять и HTTP/3 (QUIC), если curl это поддерживает",
                    "Also test HTTP/3 (QUIC) if curl supports it"
                ),
            );
            ui.checkbox(&mut self.s.ipv6, t!(self.s, "Добавлять IPv6-аналоги параметров TTL (в zapret2 они не применяются сами)", "Add IPv6 counterparts of TTL parameters (zapret2 does not apply them automatically)"));
            ui.add_space(4.0);
            caption(ui, t!(self.s, "На время подбора служба winws2 останавливается, а затем запускается снова. Сеть может кратко подвисать", "The winws2 service is stopped during the sweep and restarted afterwards. The network may stall briefly"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = self.win_free() && self.status.installed;
                if btn(
                    ui,
                    t!(self.s, "Запустить подбор", "Run the sweep"),
                    true,
                    ready,
                ) {
                    self.start_sweep(ctx);
                }
                if btn(
                    ui,
                    t!(self.s, "Остановить", "Stop"),
                    false,
                    self.runner.busy == Some(Task::Sweep),
                ) {
                    self.runner.stop();
                }
                if !self.status.installed {
                    caption(
                        ui,
                        t!(
                            self.s,
                            "Сначала скачайте релиз zapret2",
                            "Download the zapret2 release first"
                        ),
                    );
                }
            });
            if self.runner.busy == Some(Task::Sweep) && self.sweep_prog.1 > 0 {
                ui.add_space(8.0);
                let frac = self.sweep_prog.0 as f32 / self.sweep_prog.1 as f32;
                ui.add(
                    egui::ProgressBar::new(frac)
                        .text(format!("{} / {}", self.sweep_prog.0, self.sweep_prog.1)),
                );
            }
        });

        if let Some(plan) = self.plan.clone() {
            ui.add_space(16.0);
            card(ui, |ui| {
                h2(ui, t!(self.s, "План", "Plan"));
                let total = self.sweep_domains.len();
                muted(
                    ui,
                    &format!(
                        "{} {} {} {total}. {} {}",
                        t!(
                            self.s,
                            "Без обхода не открывается",
                            "Blocked without bypass:"
                        ),
                        plan.blocked.len(),
                        t!(self.s, "из", "of"),
                        t!(self.s, "Открывается сразу:", "Open already:"),
                        plan.open
                    ),
                );
                ui.add_space(8.0);
                match &plan.general {
                    None if plan.blocked.is_empty() => muted(ui, t!(self.s, "Все проверенные сайты открываются без обхода", "All tested sites open without bypass")),
                    None => muted(ui, t!(self.s, "Ни одна из проверенных стратегий не открыла закрытые сайты. Попробуйте глубину «Полностью»", "None of the tested strategies unblocked the blocked sites. Try the Full depth")),
                    Some(g) => {
                        ui.label(RichText::new(t!(self.s, "Основная стратегия, для всего трафика", "Main strategy, for all traffic")).color(p.accent));
                        caption(ui, &format!("{} {} {} {}", t!(self.s, "Открывает", "Unblocks"), g.covers.len(), t!(self.s, "из", "of"), plan.blocked.len()));
                        if !g.breaks.is_empty() {
                            ui.label(RichText::new(format!("{} {}", t!(self.s, "Может ломать:", "May break:"), g.breaks.join(", "))).size(12.0).color(p.warn));
                        }
                        ui.add(egui::Label::new(RichText::new(&g.args).monospace().color(p.text2)).wrap(true));
                        ui.collapsing(t!(self.s, "Что делает эта стратегия", "What this strategy does"), |ui| {
                            for line in explain::describe(&g.args, en) {
                                caption(ui, &format!("• {line}"));
                            }
                        });
                        for (i, sp) in plan.specifics.iter().enumerate() {
                            ui.separator();
                            ui.label(RichText::new(format!("{} {}", t!(self.s, "Дополнительная стратегия", "Extra strategy"), i + 1)).color(p.accent));
                            caption(ui, &format!("{}: {}", t!(self.s, "только для", "only for"), sp.domains.join(", ")));
                            ui.add(egui::Label::new(RichText::new(&sp.args).monospace().color(p.text2)).wrap(true));
                        }
                    }
                }
                if !plan.uncovered.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            t!(
                                self.s,
                                "Не открылись ни одним вариантом:",
                                "Not unblocked by any option:"
                            ),
                            plan.uncovered.join(", ")
                        ))
                        .size(12.0)
                        .color(p.err),
                    );
                }
                if plan.general.is_some() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if btn(ui, t!(self.s, "Применить план", "Apply the plan"), true, true) {
                            self.apply_plan();
                            self.page = Page::Launch;
                        }
                        caption(ui, t!(self.s, "Основная стратегия применится ко всему HTTPS-трафику, дополнительные только к своим доменам", "The main strategy applies to all HTTPS traffic, extra ones only to their own domains"));
                    });
                }
            });
        }

        if !self.sweep_res.is_empty() {
            ui.add_space(16.0);
            card(ui, |ui| {
                h2(ui, t!(self.s, "Лучшие варианты", "Best options"));
                let base = self.sweep_base.clone();
                let blocked = base.iter().filter(|b| !**b).count();
                let mut rows: Vec<(usize, usize, usize)> = self
                    .sweep_res
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let covers = (0..r.ok.len())
                            .filter(|&k| !base.get(k).copied().unwrap_or(true) && r.ok[k])
                            .count();
                        let breaks = (0..r.ok.len())
                            .filter(|&k| base.get(k).copied().unwrap_or(false) && !r.ok[k])
                            .count();
                        (i, covers, breaks)
                    })
                    .collect();
                rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
                for (n, (i, covers, breaks)) in rows.into_iter().take(8).enumerate() {
                    let args = self.sweep_res[i].args.clone();
                    ui.push_id(n, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{covers} / {blocked}")).color(p.accent),
                            );
                            if breaks > 0 {
                                caption(
                                    ui,
                                    &format!("{} {breaks}", t!(self.s, "ломает:", "breaks:")),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if small_btn(
                                        ui,
                                        t!(self.s, "Сделать основной", "Use as main"),
                                        true,
                                    ) {
                                        self.s.legacy_mut().tls_strategy = args.clone();
                                    }
                                },
                            );
                        });
                        ui.add(
                            egui::Label::new(RichText::new(&args).monospace().color(p.text2))
                                .wrap(true),
                        );
                        ui.collapsing(t!(self.s, "Что делает", "What it does"), |ui| {
                            for line in explain::describe(&args, en) {
                                caption(ui, &format!("• {line}"));
                            }
                        });
                    });
                }
            });
        }

        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "QUIC (HTTP/3)", "QUIC (HTTP/3)"));
            if let Some(q) = sweep::best_quic(&self.sweep_qbase, &self.sweep_quic) {
                ui.add(egui::Label::new(RichText::new(&q).monospace().color(p.text2)).wrap(true));
                if small_btn(
                    ui,
                    t!(self.s, "Использовать для QUIC", "Use for QUIC"),
                    true,
                ) {
                    self.s.legacy_mut().quic_strategy = q;
                }
            } else {
                muted(ui, t!(self.s, "Проверка QUIC не выполнялась или curl не поддерживает HTTP/3. Можно взять стандартное правило из config.default zapret2 (не проверено на вашей сети)", "The QUIC test did not run or curl lacks HTTP/3. You can take the standard rule from zapret2 config.default (untested on your network)"));
                if small_btn(
                    ui,
                    t!(self.s, "Стандартное правило QUIC", "Standard QUIC rule"),
                    true,
                ) {
                    self.s.legacy_mut().quic_strategy =
                        "--payload=quic_initial --lua-desync=fake:blob=fake_default_quic:repeats=6"
                            .into();
                }
            }
        });

        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Выбранные параметры", "Selected parameters"));
            field_label(
                ui,
                t!(
                    self.s,
                    "HTTPS, основная стратегия (аргументы winws2)",
                    "HTTPS, main strategy (winws2 arguments)"
                ),
            );
            ui.add(
                TextEdit::multiline(&mut self.s.legacy_mut().tls_strategy)
                    .font(TextStyle::Monospace)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            field_label(ui, t!(self.s, "QUIC (необязательно)", "QUIC (optional)"));
            ui.add(
                TextEdit::multiline(&mut self.s.legacy_mut().quic_strategy)
                    .font(TextStyle::Monospace)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            let mut remove = None;
            for (i, e) in self.s.legacy().tls_extra.iter().enumerate() {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            t!(self.s, "Дополнительная", "Extra"),
                            i + 1
                        ))
                        .color(p.accent),
                    );
                    caption(ui, &e.hosts.replace('\n', ", "));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_btn(ui, t!(self.s, "Убрать", "Remove"), true) {
                            remove = Some(i);
                        }
                    });
                });
                ui.add(
                    egui::Label::new(RichText::new(&e.args).monospace().color(p.text2)).wrap(true),
                );
            }
            if let Some(i) = remove {
                self.s.legacy_mut().tls_extra.remove(i);
            }
            ui.add_space(4.0);
            caption(
                ui,
                t!(
                    self.s,
                    "Можно вставить свою стратегию вручную, без слова winws2",
                    "You can paste your own strategy, without the word winws2"
                ),
            );
        });
    }
}
