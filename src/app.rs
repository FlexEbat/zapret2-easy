use crate::model::storage::{self, LoadError};
use crate::model::validate::ErrorCode;
use crate::model::Config;
use crate::parse;
use crate::runner::{self, Msg, Runner, Task};
use crate::settings::{AppSettings, Extra};
use crate::sweep::{self, Plan, SweepRes};
use crate::theme::{self, pal};
use crate::tray::{Tray, TrayCmd};
use crate::ui::widgets::*;
use crate::ui::{page_name, Page, PAGES};
use crate::{cmds, domains, i18n, t};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Stroke, ViewportCommand};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Info,
    Ok,
    Err,
    Cmd,
}

#[derive(Default, Clone)]
pub(crate) struct Status {
    pub(crate) known: bool,
    pub(crate) installed: bool,
    pub(crate) conf: bool,
    pub(crate) service: String,
    pub(crate) version: String,
}

type CheckRow = (String, bool, u64);

pub struct App {
    pub(crate) s: AppSettings,
    pub(crate) cfg: Config,
    pub(crate) save_blocked: bool,
    pub(crate) page: Page,
    pub(crate) settings: crate::ui::page_settings::State,
    pub(crate) runner: Runner,
    pub(crate) log: Vec<(Kind, String)>,
    pub(crate) sweep_domains: Vec<String>,
    pub(crate) sweep_base: Vec<bool>,
    pub(crate) sweep_qbase: Vec<bool>,
    pub(crate) sweep_res: Vec<SweepRes>,
    pub(crate) sweep_quic: Vec<SweepRes>,
    pub(crate) sweep_prog: (usize, usize),
    pub(crate) plan: Option<Plan>,
    pub(crate) debug_trial: bool,
    pub(crate) status: Status,
    pub(crate) admin: bool,
    pub(crate) trial: bool,
    pub(crate) probe_after: bool,
    pub(crate) tray: Option<Tray>,
    pub(crate) quit: bool,
    pub(crate) applied_light: bool,
    applied_en: bool,
    pub(crate) check_cur: Vec<CheckRow>,
    pub(crate) check_prev: Vec<CheckRow>,
    /// The new version found by the last check: tag, program address, `SHA256SUMS` address.
    pub(crate) update_info: Option<(String, String, String)>,
    pub(crate) update_msg: String,
    pub(crate) list_buf: Vec<String>,
    pub(crate) diag_path: Option<String>,
}

/// The log line for an install folder that the shared rules reject.
pub(crate) fn folder_error(code: ErrorCode, en: bool) -> String {
    let reason = match code {
        ErrorCode::ContainsSpace => crate::i18n::tr(
            en,
            "в пути нет места пробелам",
            "the path must not contain spaces",
        ),
        ErrorCode::ControlCharacter => crate::i18n::tr(
            en,
            "в пути есть управляющий символ",
            "the path has a control character",
        ),
        _ => crate::i18n::tr(en, "укажите папку", "enter a folder"),
    };
    format!(
        "{}: {reason}",
        crate::i18n::tr(
            en,
            "Папка установки не подходит",
            "The install folder is not valid"
        )
    )
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let loaded = storage::load(&storage::data_dir());
        let (s, cfg, save_blocked, too_new, reset) = match loaded {
            Ok(l) => (l.app, l.cfg, false, None, l.reset),
            Err(LoadError::TooNew(v)) => (
                AppSettings::default(),
                Config::default(),
                true,
                Some(v),
                Vec::new(),
            ),
            Err(_) => (
                AppSettings::default(),
                Config::default(),
                false,
                None,
                Vec::new(),
            ),
        };
        theme::apply(&cc.egui_ctx, s.light);
        let tray = if s.tray {
            Tray::new(&cc.egui_ctx, s.en)
        } else {
            None
        };
        let mut app = Self {
            applied_light: s.light,
            applied_en: s.en,
            s,
            cfg,
            save_blocked,
            page: Page::Overview,
            settings: Default::default(),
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
        for name in reset {
            let msg = format!(
                "{} {name}",
                t!(
                    app.s,
                    "В файле настроек недопустимое значение, взято значение по умолчанию:",
                    "The settings file has an invalid value, the default is used for:"
                )
            );
            app.push(Kind::Err, msg);
        }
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

    pub(crate) fn persist(&self) {
        if !self.save_blocked {
            let _ = storage::save(&storage::data_dir(), &self.s, &self.cfg);
        }
    }

    pub(crate) fn push(&mut self, kind: Kind, text: impl Into<String>) {
        self.log.push((kind, text.into()));
        if self.log.len() > 4000 {
            self.log.drain(..1000);
        }
    }

    /// Starts `task` with a script that depends on the install folder. An invalid folder is
    /// reported in the log and nothing runs.
    pub(crate) fn start_checked(
        &mut self,
        task: Task,
        script: Result<String, ErrorCode>,
        ctx: &egui::Context,
    ) {
        match script {
            Ok(script) => self.start(task, script, ctx),
            Err(code) => {
                let text = folder_error(code, self.s.en);
                self.push(Kind::Err, text);
            }
        }
    }

    pub(crate) fn probe(&mut self, ctx: &egui::Context) {
        if !self.runner.is_busy() {
            if let Ok(script) = cmds::probe(&self.s) {
                self.runner.run_ps(Task::Probe, &script, ctx);
            }
        }
    }

    pub(crate) fn start(&mut self, task: Task, script: String, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        self.persist();
        let title = task.title(self.s.en);
        self.push(Kind::Cmd, format!("> {title}"));
        let script = i18n::localize(self.s.en, script);
        self.runner.run_ps(task, &script, ctx);
    }

    pub(crate) fn start_ssh(&mut self, script: String, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        self.persist();
        self.push(Kind::Cmd, format!("> {}", cmds::ow_ssh(&self.s)));
        let args = cmds::ssh_args(&self.s);
        self.runner.run_ssh(Task::Ssh, &args, script, ctx);
    }

    pub(crate) fn check_domains(&self) -> Vec<String> {
        domains::sample(&self.s.domains, 16)
    }

    pub(crate) fn drain(&mut self, ctx: &egui::Context) {
        let en = self.s.en;
        while let Ok(msg) = self.runner.rx.try_recv() {
            match msg {
                Msg::Line(Task::Probe, line) => {
                    if let Some(probe) = parse::parse_probe(&line) {
                        self.status = Status {
                            known: true,
                            installed: probe.installed,
                            conf: probe.conf,
                            service: probe.service,
                            version: probe.version,
                        };
                    }
                }
                Msg::Line(Task::SiteCheck, line) => {
                    if let Some(parse::CheckLine {
                        domain: d, ok, ms, ..
                    }) = parse::parse_check(&line)
                    {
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
                        let sums = it.next().unwrap_or("").to_string();
                        let cur = env!("CARGO_PKG_VERSION");
                        self.update_info = None;
                        self.update_msg = if tag == "none" {
                            t!(
                                self.s,
                                "Релизов на GitHub пока нет",
                                "No releases on GitHub yet"
                            )
                            .into()
                        } else if cmds::version_newer(&tag, cur)
                            && !url.is_empty()
                            && !sums.is_empty()
                        {
                            self.update_info = Some((tag.clone(), url, sums));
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
                        || low.starts_with(i18n::tr(self.s.en, "готово", "done"))
                        || low.starts_with("done")
                    {
                        Kind::Ok
                    } else if low.contains("error")
                        || low.contains("exception")
                        || low.contains(i18n::tr(self.s.en, "ошибк", "error"))
                        || low.contains(i18n::tr(self.s.en, "не удалось", "error"))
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

    pub(crate) fn merge_list(&mut self, incoming: &str) {
        let (out, r) = domains::merge(&self.s.legacy().hosts, incoming, domains::LIMIT);
        self.s.legacy_mut().hosts = out;
        self.report(&r);
    }

    pub(crate) fn report(&mut self, r: &domains::Report) {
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

    pub(crate) fn on_sweep_line(&mut self, line: &str) {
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

    pub(crate) fn start_sweep(&mut self, ctx: &egui::Context) {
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

    pub(crate) fn apply_plan(&mut self) {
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

    pub(crate) fn save_conf(&mut self) {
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

    pub(crate) fn set_tray(&mut self, ctx: &egui::Context) {
        if self.s.tray {
            self.tray = Tray::new(ctx, self.s.en);
            if self.tray.is_none() {
                self.s.tray = false;
                self.push(
                    Kind::Err,
                    crate::tray::failure_text(crate::tray::SUPPORTED, self.s.en).to_string(),
                );
            }
        } else {
            self.tray = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.s.light != self.applied_light {
            theme::apply(ctx, self.s.light);
            self.applied_light = self.s.light;
            self.persist();
        }
        if self.s.en != self.applied_en {
            self.applied_en = self.s.en;
            self.persist();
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
        let close = ctx.input(|i| i.viewport().close_requested());
        if close
            && crate::tray::close_action(self.tray.is_some(), self.quit)
                == crate::tray::CloseAction::HideToTray
        {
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
                            Page::Application => self.page_application(ui, ctx),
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
