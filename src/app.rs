use crate::parse::{self, Found, Proto};
use crate::runner::{self, Msg, Runner, Task};
use crate::settings::{Profile, Settings, SCAN_LEVELS};
use crate::theme::{self, pal};
use crate::tray::{Tray, TrayCmd};
use crate::{cmds, domains, explain, i18n, t};
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Frame, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, TextStyle,
    Ui, ViewportCommand,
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
        Page::Strategy => ("Подбор стратегии", "Find a strategy"),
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
}

type CheckRow = (String, bool, u64);

pub struct App {
    s: Settings,
    page: Page,
    runner: Runner,
    log: Vec<(Kind, String)>,
    found: Vec<Found>,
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
    let v = |s: &str| -> Vec<u32> { s.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    v(tag) > v(cur)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let s = Settings::load();
        theme::apply(&cc.egui_ctx, s.light);
        let tray = if s.tray { Tray::new(&cc.egui_ctx, s.en) } else { None };
        let mut app = Self {
            applied_light: s.light,
            s,
            page: Page::Overview,
            runner: Runner::new(),
            log: Vec::new(),
            found: Vec::new(),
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
        app.push(Kind::Info, t!(app.s, "Готово к работе. Выберите шаг слева", "Ready. Pick a step on the left"));
        if cfg!(windows) {
            app.probe(&cc.egui_ctx);
        }
        app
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
        self.s.save();
        let title = task.title(self.s.en);
        self.push(Kind::Cmd, format!("> {title}"));
        let script = i18n::localize(self.s.en, script);
        self.runner.run_ps(task, &script, ctx);
    }

    fn start_ssh(&mut self, script: String, ctx: &egui::Context) {
        if self.runner.is_busy() {
            return;
        }
        self.s.save();
        self.push(Kind::Cmd, format!("> {}", cmds::ow_ssh(&self.s)));
        let args = cmds::ssh_args(&self.s);
        self.runner.run_ssh(Task::Ssh, &args, script, ctx);
    }

    fn check_domains(&self) -> Vec<String> {
        let (list, _) = domains::clean(&self.s.hosts, domains::LIMIT);
        let src = if list.is_empty() { domains::clean(&self.s.domains, domains::LIMIT).0 } else { list };
        src.lines().take(12).map(str::to_string).collect()
    }

    fn drain(&mut self, ctx: &egui::Context) {
        let en = self.s.en;
        while let Ok(msg) = self.runner.rx.try_recv() {
            match msg {
                Msg::Line(Task::Probe, line) => {
                    if let Some(rest) = line.trim().strip_prefix("installed=") {
                        let mut st = Status { known: true, ..Default::default() };
                        for part in format!("installed={rest}").split(';') {
                            match part.split_once('=') {
                                Some(("installed", v)) => st.installed = v == "True",
                                Some(("conf", v)) => st.conf = v == "True",
                                Some(("service", v)) => st.service = v.to_string(),
                                _ => {}
                            }
                        }
                        self.status = st;
                    }
                }
                Msg::Line(Task::SiteCheck, line) => {
                    if let Some((d, ok, ms)) = parse::parse_check(&line) {
                        let text = if ok {
                            format!("{d}: {} {ms} {}", t!(self.s, "доступен,", "reachable,"), t!(self.s, "мс", "ms"))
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
                            t!(self.s, "Релизов на GitHub пока нет", "No releases on GitHub yet").into()
                        } else if newer(&tag, cur) && !url.is_empty() {
                            self.update_info = Some((tag.clone(), url));
                            format!("{} {tag}", t!(self.s, "Доступна версия", "New version available:"))
                        } else {
                            t!(self.s, "Установлена последняя версия", "You have the latest version").into()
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
                        self.push(Kind::Ok, format!("{} {p}", t!(self.s, "Диагностика сохранена:", "Diagnostics saved:")));
                    } else {
                        self.push(Kind::Info, line);
                    }
                }
                Msg::Line(task, line) => {
                    if task == Task::Blockcheck {
                        if let Some(f) = parse::parse_line(&line) {
                            if !self.found.contains(&f) {
                                self.found.push(f);
                            }
                        }
                    }
                    let low = line.to_lowercase();
                    let kind = if line.starts_with("!!!!!") || low.starts_with("  ok") || low.starts_with("готово") || low.starts_with("done") {
                        Kind::Ok
                    } else if low.contains("error") || low.contains("exception") || low.contains("ошибк") || low.contains("не удалось") || low.contains("throw") {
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
                        Task::ImportUrl => {
                            let incoming = std::mem::take(&mut self.list_buf).join("\n");
                            self.merge_list(&incoming);
                        }
                        Task::SelfUpdate if self.quit => ctx.send_viewport_cmd(ViewportCommand::Close),
                        _ => {}
                    }
                    let title = task.title(en);
                    self.push(
                        if ok { Kind::Ok } else { Kind::Err },
                        format!("{title}: {}", if ok { t!(self.s, "завершено", "finished") } else { t!(self.s, "остановлено или завершилось с ошибкой", "stopped or failed") }),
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
        let (out, r) = domains::merge(&self.s.hosts, incoming, domains::LIMIT);
        self.s.hosts = out;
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

    fn save_conf(&mut self) {
        match cmds::build_conf(&self.s) {
            None => self.push(Kind::Err, t!(self.s, "Нет стратегий: выберите результат blockcheck2 или вставьте свою", "No strategy: pick a blockcheck2 result or paste your own")),
            Some((conf, hosts)) => {
                let _ = std::fs::create_dir_all(cmds::winws_dir(&self.s));
                let r1 = std::fs::write(cmds::conf_path(&self.s), conf);
                let r2 = std::fs::write(cmds::hosts_path(&self.s), hosts);
                match (r1, r2) {
                    (Ok(_), Ok(_)) => {
                        self.push(Kind::Ok, format!("{} {}", t!(self.s, "Сохранено:", "Saved:"), cmds::conf_path(&self.s)));
                        self.s.save();
                        self.status.conf = true;
                    }
                    (a, b) => {
                        let e = a.err().or(b.err()).map(|e| e.to_string()).unwrap_or_default();
                        self.push(Kind::Err, format!("{} {e}", t!(self.s, "Не удалось сохранить:", "Could not save:")));
                    }
                }
            }
        }
    }

    fn set_tray(&mut self, ctx: &egui::Context) {
        if self.s.tray {
            self.tray = Tray::new(ctx, self.s.en);
            if self.tray.is_none() {
                self.s.tray = false;
                self.push(Kind::Err, t!(self.s, "Значок в трее доступен только в Windows-сборке", "The tray icon is only available in the Windows build"));
            }
        } else {
            self.tray = None;
        }
    }
}

// ------------------------------------------------------------------ виджеты

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    Frame::none()
        .fill(p.card)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0, p.hair))
        .inner_margin(Margin::same(20.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn btn(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> bool {
    let p = pal();
    let b = if primary { Button::new(RichText::new(text).color(p.bg_deep)).fill(p.text) } else { Button::new(text) };
    ui.add_enabled(enabled, b.min_size(egui::vec2(0.0, 36.0))).clicked()
}

fn small_btn(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, Button::new(text).min_size(egui::vec2(0.0, 28.0))).clicked()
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
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect(rect, Rounding::same(8.0), p.raised, Stroke::new(1.0, p.hair));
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

/// Блок с командой. Возвращает true, если нажали «Выполнить» (когда оно доступно).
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
        .stroke(Stroke::new(1.0, p.hair))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text.trim_end()).monospace().color(p.text2)).wrap(true));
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
        (i18n::tr(en, "Компьютер", "Computer"), i18n::tr(en, "ваши запросы", "your requests")),
        ("Zapret 2", i18n::tr(en, "меняет пакеты", "alters packets")),
        (i18n::tr(en, "DPI провайдера", "ISP DPI"), i18n::tr(en, "не узнаёт трафик", "misses the traffic")),
        (i18n::tr(en, "Сайт", "Website"), i18n::tr(en, "открывается", "opens")),
    ];
    let y0 = rect.top() + 4.0;
    for (i, (name, sub)) in labels.iter().enumerate() {
        let x = rect.left() + i as f32 * (nw + gap);
        let r = egui::Rect::from_min_size(egui::pos2(x, y0), egui::vec2(nw, 56.0));
        let key = i == 1;
        painter.rect(
            r,
            Rounding::same(12.0),
            if key { Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 28) } else { p.raised },
            Stroke::new(1.0, if key { p.accent } else { p.hair }),
        );
        painter.text(r.center(), Align2::CENTER_CENTER, *name, FontId::proportional(15.0), if key { p.accent } else { p.text });
        painter.text(egui::pos2(r.center().x, r.bottom() + 16.0), Align2::CENTER_CENTER, *sub, FontId::proportional(12.0), p.muted);
        if i < 3 {
            let a = egui::pos2(r.right() + 12.0, r.center().y);
            let b = egui::pos2(r.right() + gap - 12.0, r.center().y);
            let st = Stroke::new(1.5, p.muted);
            painter.line_segment([a, b], st);
            painter.line_segment([b, b + egui::vec2(-6.0, -4.0)], st);
            painter.line_segment([b, b + egui::vec2(-6.0, 4.0)], st);
        }
    }
}

// ------------------------------------------------------------------ страницы

impl App {
    fn win_free(&self) -> bool {
        cfg!(windows) && !self.runner.is_busy()
    }

    fn page_overview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        header(ui, "Zapret 2", t!(self.s, "Установка из официального репозитория bol-van без сторонних сборок", "Installs from the official bol-van repository, no third-party builds"));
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
                let (a, c) = if self.admin { (t!(self.s, "есть", "yes"), p.ok) } else { (t!(self.s, "нет", "no"), p.warn) };
                status_row(ui, t!(self.s, "Права администратора:", "Administrator rights:"), a, c);
                if !self.status.known {
                    status_row(ui, t!(self.s, "Комплект:", "Bundle:"), t!(self.s, "проверяется", "checking"), p.muted);
                } else {
                    let st = &self.status;
                    status_row(ui, t!(self.s, "Комплект:", "Bundle:"), if st.installed { t!(self.s, "установлен", "installed") } else { t!(self.s, "не установлен", "not installed") }, if st.installed { p.ok } else { p.muted });
                    status_row(ui, t!(self.s, "Конфигурация:", "Configuration:"), if st.conf { t!(self.s, "сохранена", "saved") } else { t!(self.s, "нет", "none") }, if st.conf { p.ok } else { p.muted });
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
                        if btn(ui, t!(self.s, "Перезапустить от администратора", "Restart as administrator"), true, true) {
                            runner::relaunch_as_admin();
                            self.quit = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        caption(ui, t!(self.s, "Нужно для драйвера WinDivert и службы", "Needed for the WinDivert driver and the service"));
                    });
                }
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Порядок работы", "Workflow"));
            let steps = [
                (t!(self.s, "Скачайте официальный комплект zapret-win-bundle", "Download the official zapret-win-bundle")),
                (t!(self.s, "Найдите стратегию для своего провайдера через blockcheck2", "Find a strategy for your ISP with blockcheck2")),
                (t!(self.s, "Сохраните конфигурацию и проверьте сайты", "Save the configuration and check your sites")),
                (t!(self.s, "При желании включите автозапуск службой winws2", "Optionally enable autostart through the winws2 service")),
            ];
            for (i, text) in steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new((i + 1).to_string()).monospace().color(p.accent));
                    ui.label(RichText::new(*text).color(p.text2));
                });
            }
        });
        ui.add_space(16.0);
        muted(ui, t!(self.s, "Стратегия зависит от провайдера и может перестать работать. При полной блокировке IP или доступе только по белому списку способ не поможет", "A strategy depends on your ISP and may stop working. It will not help against full IP blocking or allow-list-only access"));
    }

    fn page_download(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Загрузка комплекта", "Download the bundle"), t!(self.s, "Архив zapret-win-bundle из репозитория bol-van, загрузка встроенными средствами Windows", "zapret-win-bundle from the bol-van repository, downloaded with built-in Windows tools"));
        card(ui, |ui| {
            field_label(ui, t!(self.s, "Папка установки", "Install folder"));
            ui.add(TextEdit::singleline(&mut self.s.install_dir).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            caption(ui, t!(self.s, "Источник: github.com/bol-van/zapret-win-bundle, ветка master. Нужен Windows 10/11 x64 и права администратора", "Source: github.com/bol-van/zapret-win-bundle, master branch. Needs 64-bit Windows 10/11 and administrator rights"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Скачать и проверить", "Download and verify"), true, self.win_free()) {
                    let sc = cmds::download(&self.s);
                    self.start(Task::Download, sc, ctx);
                }
                if self.status.installed {
                    caption(ui, t!(self.s, "Комплект уже установлен, повторная загрузка перезапишет файлы", "Already installed; downloading again overwrites the files"));
                }
            });
        });
    }

    fn page_strategy(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        let en = self.s.en;
        header(ui, t!(self.s, "Подбор стратегии", "Find a strategy"), t!(self.s, "Официальный blockcheck2 проверяет недоступный домен и показывает рабочие параметры", "The official blockcheck2 tests a blocked domain and shows working parameters"));
        card(ui, |ui| {
            field_label(ui, t!(self.s, "Домены для проверки (через пробел)", "Domains to test (space separated)"));
            ui.add(TextEdit::singleline(&mut self.s.domains).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.s.test_tls12, "HTTPS (TCP 443)");
                ui.checkbox(&mut self.s.test_http3, "HTTP/3 (UDP 443, QUIC)");
                ui.add_space(16.0);
                field_label(ui, t!(self.s, "Глубина", "Depth"));
                let names_ru = ["Очень быстро", "Быстро", "Стандартно", "Полностью"];
                let names_en = ["Very quick", "Quick", "Standard", "Full"];
                let cur = self.s.scan_level.min(3);
                egui::ComboBox::from_id_source("scan").selected_text(if en { names_en[cur] } else { names_ru[cur] }).show_ui(ui, |ui| {
                    for i in 0..SCAN_LEVELS.len() {
                        ui.selectable_value(&mut self.s.scan_level, i, if en { names_en[i] } else { names_ru[i] });
                    }
                });
            });
            ui.add_space(8.0);
            caption(ui, t!(self.s, "Остановите другие средства обхода DPI перед запуском. Проверка может занять несколько минут", "Stop other DPI bypass tools first. The test can take several minutes"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Запустить blockcheck2", "Run blockcheck2"), true, self.win_free()) {
                    self.found.clear();
                    let sc = cmds::blockcheck(&self.s);
                    self.start(Task::Blockcheck, sc, ctx);
                }
                if btn(ui, t!(self.s, "Остановить", "Stop"), false, self.runner.busy == Some(Task::Blockcheck)) {
                    self.runner.stop();
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Найденные стратегии", "Strategies found"));
            let ranked = parse::rank(&self.found);
            if ranked.is_empty() {
                muted(ui, t!(self.s, "Пока пусто. Результаты появятся здесь по мере проверки", "Nothing yet. Results appear here as the test runs"));
            }
            let total = domains::clean(&self.s.domains, 1000).1.kept.max(1);
            for (i, r) in ranked.iter().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(r.proto.label()).color(p.accent));
                        caption(ui, &format!("{} {} {} {}", r.domains.len(), t!(self.s, "из", "of"), total, t!(self.s, "доменов", "domains")));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match r.proto {
                            Proto::Tls => {
                                if btn(ui, t!(self.s, "Для HTTPS", "Use for HTTPS"), false, true) {
                                    self.s.tls_strategy = r.args.clone();
                                }
                            }
                            Proto::Quic => {
                                if btn(ui, t!(self.s, "Для QUIC", "Use for QUIC"), false, true) {
                                    self.s.quic_strategy = r.args.clone();
                                }
                            }
                            Proto::Http => caption(ui, t!(self.s, "HTTP не используется", "HTTP is not used")),
                        });
                    });
                    ui.add(egui::Label::new(RichText::new(&r.args).monospace().color(p.text2)).wrap(true));
                    ui.collapsing(t!(self.s, "Что делает эта стратегия", "What this strategy does"), |ui| {
                        for line in explain::describe(&r.args, en) {
                            caption(ui, &format!("• {line}"));
                        }
                    });
                    if i + 1 < ranked.len() {
                        ui.separator();
                    }
                });
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Выбранные параметры", "Selected parameters"));
            field_label(ui, t!(self.s, "HTTPS, аргументы winws2", "HTTPS, winws2 arguments"));
            ui.add(TextEdit::multiline(&mut self.s.tls_strategy).font(TextStyle::Monospace).desired_rows(3).desired_width(f32::INFINITY));
            field_label(ui, t!(self.s, "QUIC, аргументы winws2 (необязательно)", "QUIC, winws2 arguments (optional)"));
            ui.add(TextEdit::multiline(&mut self.s.quic_strategy).font(TextStyle::Monospace).desired_rows(2).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            caption(ui, t!(self.s, "Можно вставить результат blockcheck2 вручную, без слова winws2", "You can paste a blockcheck2 result by hand, without the word winws2"));
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Профили стратегий", "Strategy profiles"));
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.s.profile_name).hint_text(t!(self.s, "Название, например «Дом»", "Name, e.g. Home")).desired_width(240.0));
                let can = !self.s.profile_name.trim().is_empty() && !self.s.tls_strategy.trim().is_empty();
                if btn(ui, t!(self.s, "Сохранить текущие", "Save current"), false, can) {
                    let name = self.s.profile_name.trim().to_string();
                    let prof = Profile { name: name.clone(), tls: self.s.tls_strategy.clone(), quic: self.s.quic_strategy.clone() };
                    match self.s.profiles.iter_mut().find(|x| x.name == name) {
                        Some(x) => *x = prof,
                        None => self.s.profiles.push(prof),
                    }
                    self.s.save();
                }
            });
            let mut apply = None;
            let mut remove = None;
            for (i, pr) in self.s.profiles.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&pr.name).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_btn(ui, t!(self.s, "Удалить", "Delete"), true) {
                            remove = Some(i);
                        }
                        if small_btn(ui, t!(self.s, "Применить", "Apply"), true) {
                            apply = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = apply {
                self.s.tls_strategy = self.s.profiles[i].tls.clone();
                self.s.quic_strategy = self.s.profiles[i].quic.clone();
            }
            if let Some(i) = remove {
                self.s.profiles.remove(i);
                self.s.save();
            }
            if self.s.profiles.is_empty() {
                caption(ui, t!(self.s, "Профили позволяют быстро переключаться между стратегиями, например дома и на работе", "Profiles let you switch quickly between strategies, e.g. home and office"));
            }
        });
    }

    fn page_launch(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Конфигурация и пробный запуск", "Configuration and trial run"), t!(self.s, "Файлы guide.conf и guide-hosts.txt можно править вручную", "guide.conf and guide-hosts.txt can be edited by hand"));
        card(ui, |ui| {
            ui.checkbox(&mut self.s.use_hostlist, t!(self.s, "Применять только к доменам из списка", "Apply only to the listed domains"));
            if self.s.use_hostlist {
                field_label(ui, t!(self.s, "Список доменов, по одному на строку", "Domain list, one per line"));
                ui.add(TextEdit::multiline(&mut self.s.hosts).font(TextStyle::Monospace).desired_rows(8).desired_width(f32::INFINITY));
                let n = self.s.hosts.lines().filter(|l| !l.trim().is_empty()).count();
                caption(ui, &format!("{} {n}. {} {}", t!(self.s, "Доменов:", "Domains:"), t!(self.s, "Рекомендуется до", "Recommended up to"), domains::LIMIT));
                ui.horizontal(|ui| {
                    if btn(ui, t!(self.s, "Очистить и убрать дубли", "Clean and deduplicate"), false, true) {
                        let (out, r) = domains::clean(&self.s.hosts, domains::LIMIT);
                        self.s.hosts = out;
                        self.report(&r);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.s.list_src).hint_text(t!(self.s, "Путь к файлу или ссылка на список", "File path or URL of a list")).desired_width(420.0));
                    let has = !self.s.list_src.trim().is_empty();
                    if btn(ui, t!(self.s, "Импорт", "Import"), false, has && !self.runner.is_busy()) {
                        let src = self.s.list_src.trim().to_string();
                        if src.starts_with("http://") || src.starts_with("https://") {
                            self.list_buf.clear();
                            self.start(Task::ImportUrl, cmds::import_url(&src), ctx);
                        } else {
                            match std::fs::read_to_string(&src) {
                                Ok(text) => self.merge_list(&text),
                                Err(e) => self.push(Kind::Err, format!("{} {e}", t!(self.s, "Не удалось прочитать файл:", "Could not read the file:"))),
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Предпросмотр guide.conf", "guide.conf preview"));
            let mut preview = cmds::build_conf(&self.s).map(|c| c.0.replace("\r\n", "\n")).unwrap_or_else(|| t!(self.s, "Выберите стратегию на предыдущем шаге", "Pick a strategy on the previous step").into());
            ui.add(TextEdit::multiline(&mut preview).font(TextStyle::Monospace).desired_rows(8).desired_width(f32::INFINITY).interactive(false));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let has = !self.s.tls_strategy.trim().is_empty() || !self.s.quic_strategy.trim().is_empty();
                if btn(ui, t!(self.s, "Сохранить конфигурацию", "Save configuration"), true, has) {
                    self.save_conf();
                }
                if btn(ui, t!(self.s, "Пробный запуск", "Trial run"), false, self.win_free() && self.status.conf) {
                    let exe = cmds::winws_exe(&self.s);
                    let cwd = cmds::winws_dir(&self.s);
                    let arg = format!("@{}", cmds::conf_path(&self.s));
                    self.push(Kind::Cmd, "> winws2.exe @guide.conf");
                    self.trial = true;
                    self.runner.run_program(Task::Trial, &exe, &[arg], Some(&cwd), ctx);
                }
                if btn(ui, t!(self.s, "Остановить", "Stop"), false, self.trial) {
                    self.runner.stop();
                }
            });
            ui.add_space(4.0);
            caption(ui, t!(self.s, "В пробном режиме откройте проверяемые сайты в браузере, затем нажмите «Остановить»", "In the trial run open your sites in a browser, then press Stop"));
        });
    }

    fn page_check(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        header(ui, t!(self.s, "Проверка сайтов", "Site check"), t!(self.s, "Проверяет, открываются ли домены из вашего списка, и сравнивает с прошлой проверкой", "Tests whether the domains from your list open and compares with the previous check"));
        let list = self.check_domains();
        card(ui, |ui| {
            caption(ui, &format!("{} {}", t!(self.s, "Будет проверено доменов:", "Domains to test:"), list.len()));
            ui.add_space(4.0);
            muted(ui, t!(self.s, "Совет: запустите проверку до включения Zapret и после, чтобы увидеть разницу", "Tip: run the check before enabling Zapret and after it to see the difference"));
            ui.add_space(8.0);
            if btn(ui, t!(self.s, "Проверить сайты", "Check sites"), true, self.win_free() && !list.is_empty()) {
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
                            caption(ui, &format!("{}: {}", t!(self.s, "раньше", "before"), if *pok { t!(self.s, "открывался", "opened") } else { t!(self.s, "не открывался", "failed") }));
                        }
                        caption(ui, &if *ok { format!("{ms} {}", t!(self.s, "мс", "ms")) } else { t!(self.s, "не открывается", "unreachable").to_string() });
                    });
                });
            }
            if !self.check_cur.is_empty() {
                ui.add_space(8.0);
                let ok_n = self.check_cur.iter().filter(|r| r.1).count();
                muted(ui, &format!("{} {ok_n} {} {}", t!(self.s, "Открывается:", "Reachable:"), t!(self.s, "из", "of"), self.check_cur.len()));
            }
            if !failed.is_empty() && !self.runner.is_busy() {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if btn(ui, t!(self.s, "Повторить подбор стратегии", "Search for a strategy again"), true, true) {
                        self.s.domains = failed.iter().take(3).cloned().collect::<Vec<_>>().join(" ");
                        self.page = Page::Strategy;
                    }
                    caption(ui, t!(self.s, "В проверку попадут недоступные домены. Провайдер мог изменить фильтрацию", "Unreachable domains will be tested. Your ISP may have changed filtering"));
                });
            }
        });
    }

    fn page_autostart(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Автозапуск вместе с Windows", "Start with Windows"), t!(self.s, "Служба winws2 с проверенной конфигурацией. Её можно остановить и включить вручную", "The winws2 service with your verified configuration. You can stop and start it manually"));
        card(ui, |ui| {
            let free = self.win_free();
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Установить службу", "Install the service"), true, free && self.status.conf) {
                    let sc = cmds::service_install(&self.s);
                    self.start(Task::ServiceInstall, sc, ctx);
                }
                if !self.status.conf {
                    caption(ui, t!(self.s, "Сначала сохраните конфигурацию", "Save the configuration first"));
                }
            });
            ui.add_space(8.0);
            let has = self.status.service == "Running" || self.status.service == "Stopped";
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Запустить", "Start"), false, free && has && self.status.service == "Stopped") {
                    self.start(Task::ServiceCtl, cmds::service_start(), ctx);
                }
                if btn(ui, t!(self.s, "Временно остановить", "Stop for now"), false, free && self.status.service == "Running") {
                    self.start(Task::ServiceCtl, cmds::service_stop(), ctx);
                }
                if btn(ui, t!(self.s, "Включить автозапуск", "Enable autostart"), false, free && has) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(true), ctx);
                }
                if btn(ui, t!(self.s, "Отключить автозапуск", "Disable autostart"), false, free && has) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(false), ctx);
                }
            });
        });
    }

    fn page_update(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Обновление с резервной копией", "Update with a backup"), t!(self.s, "Установленные файлы сравниваются с официальным архивом", "Installed files are compared with the official archive"));
        card(ui, |ui| {
            muted(ui, t!(self.s, "Если комплект изменился, программа остановит службу, сохранит копию папки zapret-winws и заменит файлы. guide.conf и список доменов останутся", "If the bundle changed, the service is stopped, the zapret-winws folder is backed up and files are replaced. guide.conf and the domain list are kept"));
            ui.add_space(12.0);
            if btn(ui, t!(self.s, "Проверить и обновить", "Check and update"), true, self.win_free() && self.status.installed) {
                let sc = cmds::update(&self.s);
                self.start(Task::Update, sc, ctx);
            }
        });
    }

    fn page_remove(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Удаление Zapret 2", "Uninstall Zapret 2"), t!(self.s, "Останавливает программу и убирает службу winws2", "Stops the program and removes the winws2 service"));
        card(ui, |ui| {
            ui.checkbox(&mut self.s.remove_windivert, t!(self.s, "Удалить драйвер WinDivert, если он не нужен другим программам", "Remove the WinDivert driver if no other program needs it"));
            ui.checkbox(&mut self.s.remove_files, t!(self.s, "Удалить папку установки", "Delete the install folder"));
            ui.add_space(12.0);
            let label = RichText::new(t!(self.s, "Удалить", "Uninstall")).color(pal().err);
            if ui.add_enabled(self.win_free(), Button::new(label).min_size(egui::vec2(0.0, 36.0))).clicked() {
                let sc = cmds::uninstall(&self.s);
                self.start(Task::Uninstall, sc, ctx);
            }
        });
    }

    fn page_openwrt(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Роутер OpenWrt", "OpenWrt router"), t!(self.s, "OpenWrt 22.03+ с firewall4 и nftables, доступ по SSH от root", "OpenWrt 22.03+ with firewall4 and nftables, SSH access as root"));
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
                if btn(ui, t!(self.s, "Открыть SSH-терминал", "Open SSH terminal"), true, true) {
                    runner::open_ssh_terminal(&cmds::ow_ssh(&self.s));
                }
                if btn(ui, t!(self.s, "Проверить подключение", "Test connection"), false, !self.runner.is_busy()) {
                    self.start_ssh(cmds::ow_check(), ctx);
                }
            });
            ui.add_space(4.0);
            caption(ui, t!(self.s, "Кнопки «Выполнить» работают по ключу SSH без пароля. Интерактивный установщик запускайте в терминале", "The Run buttons need SSH key login without a password. Run the interactive installer in a terminal"));
        });
        let run = t!(self.s, "Выполнить", "Run");
        let blocks: [(&str, String, bool); 5] = [
            (t!(self.s, "1. Скачать официальный архив", "1. Download the official archive"), cmds::ow_download(&self.s), true),
            (t!(self.s, "2. Подобрать стратегию", "2. Find a strategy"), cmds::ow_blockcheck(&self.s), true),
            (t!(self.s, "3. Сохранить настройки и запустить установщик (в терминале)", "3. Save settings and run the installer (in a terminal)"), cmds::ow_install(&self.s), false),
            (t!(self.s, "4. Обновление с сохранением config и списков (в терминале)", "4. Update keeping config and lists (in a terminal)"), cmds::ow_update(&self.s), false),
            (t!(self.s, "5. Удаление (в терминале)", "5. Uninstall (in a terminal)"), cmds::ow_uninstall(), false),
        ];
        for (title, text, runnable) in blocks {
            ui.add_space(16.0);
            let clicked = card(ui, |ui| code_block(ui, title, &text, if runnable { Some(run) } else { None }));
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
            code_block(ui, t!(self.s, "Подключение", "Connection"), &cmds::ow_ssh(&self.s), None);
        });
    }

    fn page_settings(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, t!(self.s, "Настройки", "Settings"), t!(self.s, "Язык, тема, значок в трее, перенос настроек, диагностика и обновление программы", "Language, theme, tray icon, settings transfer, diagnostics and app updates"));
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
            if ui.checkbox(&mut self.s.tray, t!(self.s, "Сворачивать в трей при закрытии окна (Windows)", "Minimize to the tray when the window is closed (Windows)")).changed() {
                self.set_tray(ctx);
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Перенос настроек", "Settings transfer"));
            field_label(ui, t!(self.s, "Файл настроек (JSON)", "Settings file (JSON)"));
            ui.add(TextEdit::singleline(&mut self.s.cfg_path).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Экспорт", "Export"), false, true) {
                    match self.s.export(&self.s.cfg_path.clone()) {
                        Ok(_) => self.push(Kind::Ok, format!("{} {}", t!(self.s, "Настройки сохранены:", "Settings exported:"), self.s.cfg_path)),
                        Err(e) => self.push(Kind::Err, format!("{} {e}", t!(self.s, "Не удалось экспортировать:", "Export failed:"))),
                    }
                }
                if btn(ui, t!(self.s, "Импорт", "Import"), false, true) {
                    let path = self.s.cfg_path.clone();
                    match Settings::import(&path) {
                        Ok(mut imported) => {
                            imported.cfg_path = path;
                            self.s = imported;
                            self.s.save();
                            self.push(Kind::Ok, t!(self.s, "Настройки загружены", "Settings imported"));
                        }
                        Err(e) => self.push(Kind::Err, format!("{} {e}", t!(self.s, "Не удалось импортировать:", "Import failed:"))),
                    }
                }
            });
            caption(ui, t!(self.s, "В файл попадают пути, списки доменов, стратегии и профили", "The file contains paths, domain lists, strategies and profiles"));
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Диагностика", "Diagnostics"));
            muted(ui, t!(self.s, "Собирает версию Windows, состояние службы и драйвера, guide.conf и журнал в один текстовый файл в «Документах». В файл попадут ваши домены, проверьте его перед отправкой", "Collects the Windows version, service and driver state, guide.conf and the log into one text file in Documents. It includes your domains, review it before sharing"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Собрать диагностику", "Collect diagnostics"), true, self.win_free()) {
                    let log_file = std::env::temp_dir().join("zapret2-easy-applog.txt");
                    let text = self.log.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join("\n");
                    let _ = std::fs::write(&log_file, text);
                    let sc = cmds::diagnostics(&self.s, &log_file.to_string_lossy());
                    self.start(Task::Diagnostics, sc, ctx);
                }
                if let Some(path) = self.diag_path.clone() {
                    if btn(ui, t!(self.s, "Показать в папке", "Show in folder"), false, cfg!(windows)) {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{path}")).spawn();
                    }
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            h2(ui, t!(self.s, "Обновление программы", "App update"));
            caption(ui, &format!("{} {}", t!(self.s, "Текущая версия:", "Current version:"), env!("CARGO_PKG_VERSION")));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, t!(self.s, "Проверить обновления", "Check for updates"), false, self.win_free()) {
                    self.start(Task::SelfCheck, cmds::self_check(), ctx);
                }
                if let Some((tag, url)) = self.update_info.clone() {
                    if btn(ui, &format!("{} {tag}", t!(self.s, "Установить и перезапустить:", "Install and restart:")), true, self.win_free()) {
                        if let Ok(exe) = std::env::current_exe() {
                            let sc = cmds::self_update(&url, &exe.to_string_lossy(), std::process::id());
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
            .frame(Frame::none().fill(p.bg_deep).inner_margin(Margin::same(16.0)).stroke(Stroke::new(1.0, p.hair)))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    dot(ui, if self.status.service == "Running" { p.ok } else { p.muted });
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
                    caption(ui, &format!("v{}  ·  Zapret 2: bol-van, WinDivert: basil00", env!("CARGO_PKG_VERSION")));
                });
            });

        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .min_height(120.0)
            .default_height(200.0)
            .frame(Frame::none().fill(p.bg_deep).inner_margin(Margin::symmetric(32.0, 12.0)).stroke(Stroke::new(1.0, p.hair)))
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
                        if self.runner.busy.map(|t| t != Task::Probe).unwrap_or(false) && small_btn(ui, t!(self.s, "Остановить", "Stop"), true) {
                            self.runner.stop();
                        }
                    });
                });
                ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show_rows(ui, 18.0, self.log.len(), |ui, range| {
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

        egui::CentralPanel::default().frame(Frame::none().fill(p.bg).inner_margin(Margin::symmetric(32.0, 24.0))).show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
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
        self.s.save();
        self.runner.stop();
    }
}
