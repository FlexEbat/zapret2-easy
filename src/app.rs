use crate::model::storage::{self, LoadError};
use crate::model::Config;
use crate::parse;
use crate::runner::{self, Msg, Runner, Task};
use crate::settings::{AppSettings, Extra};
use crate::sweep::{self, Plan, SweepRes};
use crate::theme::{self, pal};
use crate::tray::{Tray, TrayCmd};
use crate::{cmds, domains, explain, i18n, t};
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Frame, Margin, RichText, Rounding, ScrollArea, Sense,
    Stroke, TextEdit, TextStyle, Ui, ViewportCommand,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Download,
    Strategy,
    Launch,
    Check,
    Autostart,
    Update,
    Remove,
    OpenWrt,
    Settings,
}

const PAGES: [Page; 10] = [
    Page::Overview,
    Page::Download,
    Page::Strategy,
    Page::Launch,
    Page::Check,
    Page::Autostart,
    Page::Update,
    Page::Remove,
    Page::OpenWrt,
    Page::Settings,
];

fn page_name(p: Page, en: bool) -> &'static str {
    let (ru, e) = match p {
        Page::Overview => ("Обзор", "Overview"),
        Page::Download => ("Загрузка", "Download"),
        Page::Strategy => ("Подбор стратегий", "Strategy sweep"),
        Page::Launch => ("Конфигурация", "Configuration"),
        Page::Check => ("Проверка сайтов", "Site check"),
        Page::Autostart => ("Автозапуск", "Autostart"),
        Page::Update => ("Обновление", "Update"),
        Page::Remove => ("Удаление", "Uninstall"),
        Page::OpenWrt => ("Роутер OpenWrt", "OpenWrt router"),
        Page::Settings => ("Настройки", "Settings"),
    };
    i18n::tr(en, ru, e)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Info,
    Ok,
    Err,
    Cmd,
}

#[derive(Default, Clone)]
struct Status {
    known: bool,
    installed: bool,
    conf: bool,
    service: String,
    version: String,
}

type CheckRow = (String, bool, u64);

pub struct App {
    s: AppSettings,
    cfg: Config,
    save_blocked: bool,
    page: Page,
    runner: Runner,
    log: Vec<(Kind, String)>,
    sweep_domains: Vec<String>,
    sweep_base: Vec<bool>,
    sweep_qbase: Vec<bool>,
    sweep_res: Vec<SweepRes>,
    sweep_quic: Vec<SweepRes>,
    sweep_prog: (usize, usize),
    plan: Option<Plan>,
    debug_trial: bool,
    status: Status,
    admin: bool,
    trial: bool,
    probe_after: bool,
    tray: Option<Tray>,
    quit: bool,
    applied_light: bool,
    check_cur: Vec<CheckRow>,
    check_prev: Vec<CheckRow>,
    update_info: Option<(String, String)>,
    update_msg: String,
    list_buf: Vec<String>,
    diag_path: Option<String>,
}

fn newer(tag: &str, cur: &str) -> bool {
    let v = |s: &str| -> Vec<u32> {
        s.trim_start_matches('v')
            .split('.')
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    v(tag) > v(cur)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let loaded = storage::load(&storage::data_dir());
        let (s, cfg, save_blocked, too_new) = match loaded {
            Ok((s, cfg)) => (s, cfg, false, None),
            Err(LoadError::TooNew(v)) => (AppSettings::default(), Config::default(), true, Some(v)),
            Err(_) => (AppSettings::default(), Config::default(), false, None),
        };
        theme::apply(&cc.egui_ctx, s.light);
        let tray = if s.tray {
            Tray::new(&cc.egui_ctx, s.en)
        } else {
            None
        };
        let mut app = Self {
            applied_light: s.light,
            s,
            cfg,
            save_blocked,
            page: Page::Overview,
            runner: Runner::new(),
            log: Vec::new(),
            sweep_domains: Vec::new(),
            sweep_base: Vec::new(),
            sweep_qbase: Vec::new(),
            sweep_res: Vec::new(),
            sweep_quic: Vec::new(),
            sweep_prog: (0, 0),
            plan: None,
            debug_trial: false,
            status: Status::default(),
            admin: runner::is_admin(),
            trial: false,
            probe_after: false,
            tray,
            quit: false,
            check_cur: Vec::new(),
            check_prev: Vec::new(),
            update_info: None,
            update_msg: String::new(),
            list_buf: Vec::new(),
            diag_path: None,
        };
        app.push(
            Kind::Info,
            t!(
                app.s,
                "Готово к работе. Выберите шаг слева",
                "Ready. Pick a step on the left"
            ),
        );
        if let Some(v) = too_new {
            let msg = format!(
                "{} {v}",
                t!(
                    app.s,
                    "Файл настроек создан более новой версией программы (схема",
                    "The settings file was written by a newer program version (schema"
                )
            );
            app.push(Kind::Err, format!("{msg})"));
        }
        if cfg!(windows) {
            app.probe(&cc.egui_ctx);
        }
        app
    }

    fn persist(&self) {
        if !self.save_blocked {
            let _ = storage::save(&storage::data_dir(), &self.s, &self.cfg);
        }
    }

    fn push(&mut self, kind: Kind, text: impl Into<String>) {
        self.log.push((kind, text.into()));
        if self.log.len() > 4000 {
            self.log.drain(..1000);
        }
    }

    fn probe(&mut self, ctx: &egui::Context) {
        if !self.runner.is_busy() {
            self.runner.run_ps(Task::Probe, &cmds::probe(&self.s), ctx);
        }
    }

    fn start(&mut self, task: Task, script: String, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        self.persist();
        let title = task.title(self.s.en);
        self.push(Kind::Cmd, format!("> {title}"));
        let script = i18n::localize(self.s.en, script);
        self.runner.run_ps(task, &script, ctx);
    }

    fn start_ssh(&mut self, script: String, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        self.persist();
        self.push(Kind::Cmd, format!("> {}", cmds::ow_ssh(&self.s)));
        let args = cmds::ssh_args(&self.s);
        self.runner.run_ssh(Task::Ssh, &args, script, ctx);
    }

    fn check_domains(&self) -> Vec<String> {
        domains::sample(&self.s.domains, 16)
    }

    fn drain(&mut self, ctx: &egui::Context) {
        let en = self.s.en;
        while let Ok(msg) = self.runner.rx.try_recv() {
            match msg {
                Msg::Line(Task::Probe, line) => {
                    if let Some(rest) = line.trim().strip_prefix("installed=") {
                        let mut st = Status {
                            known: true,
                            ..Default::default()
                        };
                        for part in format!("installed={rest}").split(';') {
                            match part.split_once('=') {
                                Some(("installed", v)) => st.installed = v == "True",
                                Some(("conf", v)) => st.conf = v == "True",
                                Some(("service", v)) => st.service = v.to_string(),
                                Some(("version", v)) => st.version = v.to_string(),
                                _ => {}
                            }
                        }
                        self.status = st;
                    }
                }
                Msg::Line(Task::SiteCheck, line) => {
                    if let Some((d, ok, ms)) = parse::parse_check(&line) {
                        let text = if ok {
                            format!(
                                "{d}: {} {ms} {}",
                                t!(self.s, "доступен,", "reachable,"),
                                t!(self.s, "мс", "ms")
                            )
                        } else {
                            format!("{d}: {}", t!(self.s, "не открывается", "unreachable"))
                        };
                        self.push(if ok { Kind::Ok } else { Kind::Err }, text);
                        self.check_cur.push((d, ok, ms));
                    }
                }
                Msg::Line(Task::SelfCheck, line) => {
                    if let Some(rest) = line.trim().strip_prefix("LATEST|") {
                        let mut it = rest.split('|');
                        let tag = it.next().unwrap_or("none").to_string();
                        let url = it.next().unwrap_or("").to_string();
                        let cur = env!("CARGO_PKG_VERSION");
                        self.update_info = None;
                        self.update_msg = if tag == "none" {
                            t!(
                                self.s,
                                "Релизов на GitHub пока нет",
                                "No releases on GitHub yet"
                            )
                            .into()
                        } else if newer(&tag, cur) && !url.is_empty() {
                            self.update_info = Some((tag.clone(), url));
                            format!(
                                "{} {tag}",
                                t!(self.s, "Доступна версия", "New version available:")
                            )
                        } else {
                            t!(
                                self.s,
                                "Установлена последняя версия",
                                "You have the latest version"
                            )
                            .into()
                        };
                    }
                }
                Msg::Line(Task::SelfUpdate, line) => {
                    if line.trim() == "RESTART" {
                        self.quit = true;
                    } else {
                        self.push(Kind::Info, line);
                    }
                }
                Msg::Line(Task::ImportUrl, line) => {
                    if let Some(d) = line.trim().strip_prefix("LIST|") {
                        self.list_buf.push(d.to_string());
                    }
                }
                Msg::Line(Task::Diagnostics, line) => {
                    if let Some(p) = line.trim().strip_prefix("DIAG|") {
                        self.diag_path = Some(p.to_string());
                        self.push(
                            Kind::Ok,
                            format!(
                                "{} {p}",
                                t!(self.s, "Диагностика сохранена:", "Diagnostics saved:")
                            ),
                        );
                    } else {
                        self.push(Kind::Info, line);
                    }
                }
                Msg::Line(Task::Sweep, line) => self.on_sweep_line(&line),
                Msg::Line(_, line) => {
                    let low = line.to_lowercase();
                    let kind = if line.starts_with("!!!!!")
                        || low.starts_with("  ok")
                        || low.starts_with("готово")
                        || low.starts_with("done")
                    {
                        Kind::Ok
                    } else if low.contains("error")
                        || low.contains("exception")
                        || low.contains("ошибк")
                        || low.contains("не удалось")
                        || low.contains("throw")
                    {
                        Kind::Err
                    } else {
                        Kind::Info
                    };
                    self.push(kind, line);
                }
                Msg::Done(task, ok) => {
                    self.runner.busy = None;
                    match task {
                        Task::Probe => continue,
                        Task::Trial => self.trial = false,
                        Task::Sweep => {
                            let plan = sweep::build_plan(
                                &self.sweep_domains,
                                &self.sweep_base,
                                &self.sweep_res,
                            );
                            if let Some(g) = &plan.general {
                                let msg = format!(
                                    "{} {} {} {}",
                                    t!(
                                        self.s,
                                        "Основная стратегия открывает",
                                        "The main strategy unblocks"
                                    ),
                                    g.covers.len(),
                                    t!(self.s, "из", "of"),
                                    plan.blocked.len()
                                );
                                self.push(Kind::Ok, msg);
                            }
                            self.plan = Some(plan);
                        }
                        Task::ImportUrl => {
                            let incoming = std::mem::take(&mut self.list_buf).join("\n");
                            self.merge_list(&incoming);
                        }
                        Task::SelfUpdate if self.quit => {
                            ctx.send_viewport_cmd(ViewportCommand::Close)
                        }
                        _ => {}
                    }
                    let title = task.title(en);
                    self.push(
                        if ok { Kind::Ok } else { Kind::Err },
                        format!(
                            "{title}: {}",
                            if ok {
                                t!(self.s, "завершено", "finished")
                            } else {
                                t!(
                                    self.s,
                                    "остановлено или завершилось с ошибкой",
                                    "stopped or failed"
                                )
                            }
                        ),
                    );
                    if cfg!(windows) {
                        self.probe_after = true;
                    }
                }
            }
        }
        if self.probe_after && !self.runner.is_busy() {
            self.probe_after = false;
            self.probe(ctx);
        }
    }

    fn merge_list(&mut self, incoming: &str) {
        let (out, r) = domains::merge(&self.s.legacy().hosts, incoming, domains::LIMIT);
        self.s.legacy_mut().hosts = out;
        self.report(&r);
    }

    fn report(&mut self, r: &domains::Report) {
        let msg = format!(
            "{} {}; {} {}; {} {}; {} {}",
            t!(self.s, "В списке:", "In list:"),
            r.kept,
            t!(self.s, "дублей убрано:", "duplicates removed:"),
            r.dupes,
            t!(self.s, "не доменов:", "invalid:"),
            r.invalid,
            t!(self.s, "сверх лимита:", "over limit:"),
            r.trimmed
        );
        self.push(Kind::Info, msg);
    }

    fn on_sweep_line(&mut self, line: &str) {
        let mut it = line.splitn(4, '|');
        match it.next().unwrap_or("") {
            "BASE" => self.sweep_base = sweep::parse_bits(it.next().unwrap_or("")),
            "QBASE" => self.sweep_qbase = sweep::parse_bits(it.next().unwrap_or("")),
            "PROG" => {
                let d = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let t = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                self.sweep_prog = (d, t);
            }
            "RES" => {
                let kind = it.next().unwrap_or("");
                let bits = sweep::parse_bits(it.next().unwrap_or(""));
                let args = it.next().unwrap_or("").to_string();
                if bits.len() == self.sweep_domains.len() {
                    let r = SweepRes {
                        args: args.clone(),
                        ok: bits,
                    };
                    let n = (0..self.sweep_domains.len())
                        .filter(|&i| !self.sweep_base.get(i).copied().unwrap_or(true) && r.ok[i])
                        .count();
                    if kind == "quic" {
                        self.sweep_quic.push(r);
                    } else {
                        self.sweep_res.push(r);
                    }
                    let short: String = args.chars().take(110).collect();
                    self.push(Kind::Ok, format!("+{n}  {short}"));
                }
            }
            "INFO" => {
                let code = it.next().unwrap_or("");
                let (kind, text) = match code {
                    "BASELINE" => (Kind::Info, t!(self.s, "Проверяю сайты без обхода", "Testing the sites without bypass").to_string()),
                    "STOPSVC" => (Kind::Info, t!(self.s, "Служба winws2 остановлена на время подбора", "The winws2 service is stopped during the sweep").to_string()),
                    "STARTSVC" => (Kind::Info, t!(self.s, "Служба winws2 запущена снова", "The winws2 service is started again").to_string()),
                    "NOBLOCK" => (Kind::Ok, t!(self.s, "Все сайты открываются без обхода, подбирать нечего", "All sites open without bypass, nothing to unblock").to_string()),
                    "NOHTTP3" => (Kind::Info, t!(self.s, "curl не поддерживает HTTP/3, проверка QUIC пропущена", "curl has no HTTP/3 support, the QUIC test is skipped").to_string()),
                    "PERFECT" => (Kind::Ok, t!(self.s, "Найдена стратегия, открывающая все закрытые сайты. Подбор остановлен", "Found a strategy that unblocks every blocked site. Sweep stopped").to_string()),
                    "WINWSFAIL" => (Kind::Err, t!(self.s, "winws2 не запускается: нужны права администратора и целые файлы комплекта", "winws2 does not start: administrator rights and intact bundle files are required").to_string()),
                    other => (Kind::Info, other.to_string()),
                };
                self.push(kind, text);
            }
            _ => {}
        }
    }

    fn start_sweep(&mut self, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        let (list, _) = domains::clean(&self.s.domains, domains::LIMIT);
        let list: Vec<String> = list.lines().map(str::to_string).collect();
        if list.is_empty() {
            self.push(
                Kind::Err,
                t!(
                    self.s,
                    "Список доменов для проверки пуст",
                    "The list of domains to test is empty"
                ),
            );
            return;
        }
        let level = self.s.scan_level.min(3);
        let tls = sweep::tls_candidates(level);
        let quic = if self.s.test_http3 {
            sweep::quic_candidates(level)
        } else {
            Vec::new()
        };
        self.sweep_domains = list.clone();
        self.sweep_base.clear();
        self.sweep_qbase.clear();
        self.sweep_res.clear();
        self.sweep_quic.clear();
        self.sweep_prog = (0, tls.len() + quic.len());
        self.plan = None;
        self.persist();
        let title = Task::Sweep.title(self.s.en);
        self.push(
            Kind::Cmd,
            format!(
                "> {title}: {} {}, {} {}",
                list.len(),
                t!(self.s, "доменов", "domains"),
                tls.len(),
                t!(self.s, "стратегий", "strategies")
            ),
        );
        self.runner.run_sweep(
            sweep::Params {
                s: self.s.clone(),
                domains: list,
                tls,
                quic,
                stop_early: level < 3,
            },
            ctx,
        );
    }

    fn apply_plan(&mut self) {
        let Some(plan) = self.plan.clone() else {
            return;
        };
        if let Some(g) = &plan.general {
            self.s.legacy_mut().tls_strategy = g.args.clone();
        }
        self.s.legacy_mut().tls_extra = plan
            .specifics
            .iter()
            .map(|sp| Extra {
                args: sp.args.clone(),
                hosts: sp.domains.join("\n"),
            })
            .collect();
        self.s.legacy_mut().use_hostlist = false;
        if let Some(q) = sweep::best_quic(&self.sweep_qbase, &self.sweep_quic) {
            self.s.legacy_mut().quic_strategy = q;
        }
        self.persist();
        self.push(Kind::Ok, t!(self.s, "План применён: основная стратегия для всего трафика и дополнительные для отдельных доменов", "Plan applied: a main strategy for all traffic plus extra ones for specific domains"));
    }

    fn save_conf(&mut self) {
        match cmds::build_conf(&self.s) {
            None => self.push(
                Kind::Err,
                t!(
                    self.s,
                    "Нет стратегий: запустите подбор или вставьте свою",
                    "No strategy: run the sweep or paste your own"
                ),
            ),
            Some(c) => {
                let mut res = std::fs::create_dir_all(
                    std::path::Path::new(&cmds::conf_path(&self.s))
                        .parent()
                        .unwrap_or(std::path::Path::new(".")),
                )
                .and_then(|_| std::fs::write(cmds::conf_path(&self.s), &c.conf));
                for (path, text) in &c.files {
                    if res.is_ok() {
                        res = std::fs::write(path, text);
                    }
                }
                match res {
                    Ok(_) => {
                        self.push(
                            Kind::Ok,
                            format!(
                                "{} {}",
                                t!(self.s, "Сохранено:", "Saved:"),
                                cmds::conf_path(&self.s)
                            ),
                        );
                        self.persist();
                        self.status.conf = true;
                    }
                    Err(e) => self.push(
                        Kind::Err,
                        format!(
                            "{} {e}",
                            t!(self.s, "Не удалось сохранить:", "Could not save:")
                        ),
                    ),
                }
            }
        }
    }

    fn set_tray(&mut self, ctx: &egui::Context) {
        if self.s.tray {
            self.tray = Tray::new(ctx, self.s.en);
            if self.tray.is_none() {
                self.s.tray = false;
                self.push(
                    Kind::Err,
                    t!(
                        self.s,
                        "Значок в трее доступен только в Windows-сборке",
                        "The tray icon is only available in the Windows build"
                    ),
                );
            }
        } else {
            self.tray = None;
        }
    }
}

// ------------------------------------------------------------------ widgets

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    Frame::none()
        .fill(p.card)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0_f32, p.hair))
        .inner_margin(Margin::same(20.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn btn(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> bool {
    let p = pal();
    let b = if primary {
        Button::new(RichText::new(text).color(p.bg_deep)).fill(p.text)
    } else {
        Button::new(text)
    };
    ui.add_enabled(enabled, b.min_size(egui::vec2(0.0, 36.0)))
        .clicked()
}

fn small_btn(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, Button::new(text).min_size(egui::vec2(0.0, 28.0)))
        .clicked()
}

fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(pal().text2));
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(pal().muted));
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(pal().text2));
}

fn h2(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0));
    ui.add_space(8.0);
}

fn header(ui: &mut Ui, title: &str, sub: &str) {
    let p = pal();
    ui.label(RichText::new(title).size(24.0).color(p.text));
    ui.add_space(4.0);
    ui.label(RichText::new(sub).color(p.text2));
    ui.add_space(24.0);
}

fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 20.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn status_row(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        dot(ui, color);
        ui.label(RichText::new(label).color(pal().text2));
        ui.label(RichText::new(value).color(pal().text));
    });
}

fn nav_item(ui: &mut Ui, label: &str, selected: bool, dot: Option<Color32>) -> egui::Response {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            Rounding::same(8.0),
            p.raised,
            Stroke::new(1.0_f32, p.hair),
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, Rounding::same(8.0), p.raised);
    }
    painter.text(
        rect.left_center() + egui::vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.0, egui::FontFamily::Proportional),
        if selected { p.text } else { p.text2 },
    );
    if let Some(c) = dot {
        painter.circle_filled(rect.right_center() - egui::vec2(14.0, 0.0), 3.5, c);
    }
    resp
}

/// A block with a command. Returns true when the run button is pressed (if it is available).
fn code_block(ui: &mut Ui, title: &str, text: &str, run_label: Option<&str>) -> bool {
    let p = pal();
    let mut run = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if small_btn(ui, "Copy / Копировать", true) {
                ui.output_mut(|o| o.copied_text = text.to_string());
            }
            if let Some(l) = run_label {
                run = small_btn(ui, l, true);
            }
        });
    });
    Frame::none()
        .fill(p.bg_deep)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::new(1.0_f32, p.hair))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(text.trim_end()).monospace().color(p.text2))
                    .wrap(true),
            );
        });
    run
}

fn flow_diagram(ui: &mut Ui, en: bool) {
    let p = pal();
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 96.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let gap = 56.0;
    let nw = ((w - 3.0 * gap) / 4.0).max(80.0);
    let labels = [
        (
            i18n::tr(en, "Компьютер", "Computer"),
            i18n::tr(en, "ваши запросы", "your requests"),
        ),
        ("Zapret 2", i18n::tr(en, "меняет пакеты", "alters packets")),
        (
            i18n::tr(en, "DPI провайдера", "ISP DPI"),
            i18n::tr(en, "не узнаёт трафик", "misses the traffic"),
        ),
        (
            i18n::tr(en, "Сайт", "Website"),
            i18n::tr(en, "открывается", "opens"),
        ),
    ];
    let y0 = rect.top() + 4.0;
    for (i, (name, sub)) in labels.iter().enumerate() {
        let x = rect.left() + i as f32 * (nw + gap);
        let r = egui::Rect::from_min_size(egui::pos2(x, y0), egui::vec2(nw, 56.0));
        let key = i == 1;
        painter.rect(
            r,
            Rounding::same(12.0),
            if key {
                Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 28)
            } else {
                p.raised
            },
            Stroke::new(1.0_f32, if key { p.accent } else { p.hair }),
        );
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            *name,
            FontId::proportional(15.0),
            if key { p.accent } else { p.text },
        );
        painter.text(
            egui::pos2(r.center().x, r.bottom() + 16.0),
            Align2::CENTER_CENTER,
            *sub,
            FontId::proportional(12.0),
            p.muted,
        );
        if i < 3 {
            let a = egui::pos2(r.right() + 12.0, r.center().y);
            let b = egui::pos2(r.right() + gap - 12.0, r.center().y);
            let st = Stroke::new(1.5_f32, p.muted);
            painter.line_segment([a, b], st);
            painter.line_segment([b, b + egui::vec2(-6.0, -4.0)], st);
            painter.line_segment([b, b + egui::vec2(-6.0, 4.0)], st);
        }
    }
}

// ------------------------------------------------------------------ pages

impl App {
    fn win_free(&self) -> bool {
        cfg!(windows) && !self.runner.is_busy()
    }

    fn page_overview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        header(
            ui,
            "Zapret 2",
            t!(
                self.s,
                "Установка из официального репозитория bol-van без сторонних сборок",
                "Installs from the official bol-van repository, no third-party builds"
            ),
        );
        card(ui, |ui| {
            flow_diagram(ui, self.s.en);
            ui.add_space(8.0);
            muted(ui, t!(self.s, "Программа меняет обработку пакетов, чтобы обойти распознавание DPI. VPN-туннеля и смены IP нет, сервер и подписка не нужны", "It changes how packets are handled to evade DPI detection. No VPN tunnel, no IP change, no server or subscription"));
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Состояние", "Status"));
            if !cfg!(windows) {
                muted(ui, t!(self.s, "Управление Windows-установкой доступно только в Windows. Вкладка OpenWrt работает везде", "Windows installation is only available on Windows. The OpenWrt page works everywhere"));
            } else {
                let (a, c) = if self.admin {
                    (t!(self.s, "есть", "yes"), p.ok)
                } else {
                    (t!(self.s, "нет", "no"), p.warn)
                };
                status_row(
                    ui,
                    t!(self.s, "Права администратора:", "Administrator rights:"),
                    a,
                    c,
                );
                if !self.status.known {
                    status_row(
                        ui,
                        t!(self.s, "Комплект:", "Bundle:"),
                        t!(self.s, "проверяется", "checking"),
                        p.muted,
                    );
                } else {
                    let st = &self.status;
                    status_row(
                        ui,
                        t!(self.s, "Комплект:", "Bundle:"),
                        if st.installed {
                            t!(self.s, "установлен", "installed")
                        } else {
                            t!(self.s, "не установлен", "not installed")
                        },
                        if st.installed { p.ok } else { p.muted },
                    );
                    status_row(
                        ui,
                        t!(self.s, "Конфигурация:", "Configuration:"),
                        if st.conf {
                            t!(self.s, "сохранена", "saved")
                        } else {
                            t!(self.s, "нет", "none")
                        },
                        if st.conf { p.ok } else { p.muted },
                    );
                    let (txt, c) = match st.service.as_str() {
                        "Running" => (t!(self.s, "работает", "running"), p.ok),
                        "Stopped" => (t!(self.s, "остановлена", "stopped"), p.warn),
                        _ => (t!(self.s, "не установлена", "not installed"), p.muted),
                    };
                    status_row(ui, t!(self.s, "Служба winws2:", "Service winws2:"), txt, c);
                }
                if !self.admin {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if btn(
                            ui,
                            t!(
                                self.s,
                                "Перезапустить от администратора",
                                "Restart as administrator"
                            ),
                            true,
                            true,
                        ) {
                            runner::relaunch_as_admin();
                            self.quit = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        caption(
                            ui,
                            t!(
                                self.s,
                                "Нужно для драйвера WinDivert и службы",
                                "Needed for the WinDivert driver and the service"
                            ),
                        );
                    });
                }
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Порядок работы", "Workflow"));
            let steps = [
                (t!(self.s, "Скачайте официальный релиз zapret2 с проверкой контрольных сумм", "Download the official zapret2 release with checksum verification")),
                (t!(self.s, "Запустите подбор: приложение проверит широкий набор сайтов и соберёт план из минимума стратегий", "Run the sweep: the app tests a broad set of sites and builds a plan from the fewest strategies")),
                (t!(self.s, "Сохраните конфигурацию и проверьте сайты", "Save the configuration and check your sites")),
                (t!(self.s, "При желании включите автозапуск службой winws2", "Optionally enable autostart through the winws2 service")),
            ];
            for (i, text) in steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new((i + 1).to_string())
                            .monospace()
                            .color(p.accent),
                    );
                    ui.label(RichText::new(*text).color(p.text2));
                });
            }
        });
        ui.add_space(16.0);
        muted(ui, t!(self.s, "Стратегия зависит от провайдера и может перестать работать. При полной блокировке IP или доступе только по белому списку способ не поможет", "A strategy depends on your ISP and may stop working. It will not help against full IP blocking or allow-list-only access"));
    }

    fn page_download(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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
                    self.start(Task::Download, sc, ctx);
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

    fn page_strategy(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_launch(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_check(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_autostart(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_update(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_remove(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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
                self.start(Task::Uninstall, sc, ctx);
            }
        });
    }

    fn page_openwrt(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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

    fn page_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(
            ui,
            t!(self.s, "Настройки", "Settings"),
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
                ui.selectable_value(&mut self.s.en, false, "Русский");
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
                        Ok((mut imported, cfg)) => {
                            imported.cfg_path = path;
                            self.s = imported;
                            self.cfg = cfg;
                            self.persist();
                            self.push(
                                Kind::Ok,
                                t!(self.s, "Настройки загружены", "Settings imported"),
                            );
                        }
                        Err(e) => self.push(
                            Kind::Err,
                            format!(
                                "{} {e}",
                                t!(self.s, "Не удалось импортировать:", "Import failed:")
                            ),
                        ),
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
                    let text = self
                        .log
                        .iter()
                        .map(|l| l.1.clone())
                        .collect::<Vec<_>>()
                        .join("\n");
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
                if let Some((tag, url)) = self.update_info.clone() {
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
                            let sc =
                                cmds::self_update(&url, &exe.to_string_lossy(), std::process::id());
                            self.start(Task::SelfUpdate, sc, ctx);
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

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.s.light != self.applied_light {
            theme::apply(ctx, self.s.light);
            self.applied_light = self.s.light;
        }
        self.drain(ctx);

        if let Some(tray) = &self.tray {
            let cmds_in: Vec<TrayCmd> = tray.rx.try_iter().collect();
            for c in cmds_in {
                match c {
                    TrayCmd::Start => self.start(Task::ServiceCtl, cmds::service_start(), ctx),
                    TrayCmd::Stop => self.start(Task::ServiceCtl, cmds::service_stop(), ctx),
                    TrayCmd::Quit => {
                        self.quit = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit && self.tray.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        let p = pal();
        egui::SidePanel::left("nav")
            .exact_width(248.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(p.bg_deep)
                    .inner_margin(Margin::same(16.0))
                    .stroke(Stroke::new(1.0_f32, p.hair)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    dot(
                        ui,
                        if self.status.service == "Running" {
                            p.ok
                        } else {
                            p.muted
                        },
                    );
                    ui.label(RichText::new("zapret2-easy").size(16.0));
                });
                ui.add_space(16.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for page in PAGES {
                    let d = match page {
                        Page::Download if self.status.installed => Some(p.ok),
                        Page::Launch if self.status.conf => Some(p.ok),
                        Page::Autostart if self.status.service == "Running" => Some(p.ok),
                        Page::Autostart if self.status.service == "Stopped" => Some(p.warn),
                        _ => None,
                    };
                    if page == Page::OpenWrt {
                        ui.add_space(14.0);
                    }
                    if nav_item(ui, page_name(page, self.s.en), self.page == page, d).clicked() {
                        self.page = page;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    caption(
                        ui,
                        &format!(
                            "v{}  ·  Zapret 2: bol-van, WinDivert: basil00",
                            env!("CARGO_PKG_VERSION")
                        ),
                    );
                });
            });

        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .min_height(120.0)
            .default_height(200.0)
            .frame(
                Frame::none()
                    .fill(p.bg_deep)
                    .inner_margin(Margin::symmetric(32.0, 12.0))
                    .stroke(Stroke::new(1.0_f32, p.hair)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t!(self.s, "Журнал", "Log")).color(p.text2));
                    if let Some(task) = self.runner.busy.filter(|t| *t != Task::Probe) {
                        dot(ui, p.accent);
                        caption(ui, task.title(self.s.en));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_btn(ui, t!(self.s, "Очистить", "Clear"), true) {
                            self.log.clear();
                        }
                        if self.runner.busy.map(|t| t != Task::Probe).unwrap_or(false)
                            && small_btn(ui, t!(self.s, "Остановить", "Stop"), true)
                        {
                            self.runner.stop();
                        }
                    });
                });
                ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show_rows(ui, 18.0, self.log.len(), |ui, range| {
                        for (kind, line) in &self.log[range] {
                            let c = match kind {
                                Kind::Info => p.text2,
                                Kind::Ok => p.ok,
                                Kind::Err => p.err,
                                Kind::Cmd => p.accent,
                            };
                            ui.label(RichText::new(line).monospace().color(c));
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(32.0, 24.0)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(960.0));
                        match self.page {
                            Page::Overview => self.page_overview(ui, ctx),
                            Page::Download => self.page_download(ui, ctx),
                            Page::Strategy => self.page_strategy(ui, ctx),
                            Page::Launch => self.page_launch(ui, ctx),
                            Page::Check => self.page_check(ui, ctx),
                            Page::Autostart => self.page_autostart(ui, ctx),
                            Page::Update => self.page_update(ui, ctx),
                            Page::Remove => self.page_remove(ui, ctx),
                            Page::OpenWrt => self.page_openwrt(ui, ctx),
                            Page::Settings => self.page_settings(ui, ctx),
                        }
                        ui.add_space(24.0);
                    });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
        self.runner.stop();
    }
}
