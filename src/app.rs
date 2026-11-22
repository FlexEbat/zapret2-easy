use crate::cmds;
use crate::parse::{self, Found, Proto};
use crate::runner::{self, Msg, Runner, Task};
use crate::settings::{Settings, SCAN_LEVELS};
use crate::theme::*;
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Frame, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit,
    TextStyle, Ui,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Download,
    Strategy,
    Launch,
    Autostart,
    Update,
    Remove,
    OpenWrt,
}

const PAGES: [(Page, &str); 8] = [
    (Page::Overview, "Обзор"),
    (Page::Download, "Загрузка"),
    (Page::Strategy, "Подбор стратегии"),
    (Page::Launch, "Конфигурация"),
    (Page::Autostart, "Автозапуск"),
    (Page::Update, "Обновление"),
    (Page::Remove, "Удаление"),
    (Page::OpenWrt, "Роутер OpenWrt"),
];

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
    service: String, // Running, Stopped, None
}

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
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply(&cc.egui_ctx);
        let mut app = Self {
            s: Settings::load(),
            page: Page::Overview,
            runner: Runner::new(),
            log: Vec::new(),
            found: Vec::new(),
            status: Status::default(),
            admin: runner::is_admin(),
            trial: false,
            probe_after: false,
        };
        app.push(Kind::Info, "Готово к работе. Выберите шаг слева");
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
        self.push(Kind::Cmd, format!("> {}", task.title()));
        self.runner.run_ps(task, &script, ctx);
    }

    fn drain(&mut self, ctx: &egui::Context) {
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
                Msg::Line(task, line) => {
                    if task == Task::Blockcheck {
                        if let Some(f) = parse::parse_line(&line) {
                            if !self.found.contains(&f) {
                                self.found.push(f);
                            }
                        }
                    }
                    let low = line.to_lowercase();
                    let kind = if line.starts_with("!!!!!") || low.starts_with("  ok") || low.starts_with("готово") {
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
                    if task == Task::Probe {
                        continue;
                    }
                    if task == Task::Trial {
                        self.trial = false;
                    }
                    self.push(
                        if ok { Kind::Ok } else { Kind::Err },
                        format!("{}: {}", task.title(), if ok { "завершено" } else { "остановлено или завершилось с ошибкой" }),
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

    fn save_conf(&mut self) {
        match cmds::build_conf(&self.s) {
            None => self.push(Kind::Err, "Нет стратегий: выберите результат blockcheck2 или вставьте свою"),
            Some((conf, hosts)) => {
                let _ = std::fs::create_dir_all(cmds::winws_dir(&self.s));
                let r1 = std::fs::write(cmds::conf_path(&self.s), conf);
                let r2 = std::fs::write(cmds::hosts_path(&self.s), hosts);
                match (r1, r2) {
                    (Ok(_), Ok(_)) => {
                        self.push(Kind::Ok, format!("Сохранено: {}", cmds::conf_path(&self.s)));
                        self.s.save();
                        self.status.conf = true;
                    }
                    (a, b) => {
                        let e = a.err().or(b.err()).map(|e| e.to_string()).unwrap_or_default();
                        self.push(Kind::Err, format!("Не удалось сохранить: {e}"));
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ виджеты

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(CARD)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0, HAIRLINE))
        .inner_margin(Margin::same(20.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn btn(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> bool {
    let b = if primary {
        Button::new(RichText::new(text).color(BG_DEEP)).fill(TEXT)
    } else {
        Button::new(text)
    };
    ui.add_enabled(enabled, b.min_size(egui::vec2(0.0, 36.0))).clicked()
}

fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(TEXT_2));
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(MUTED));
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(TEXT_2));
}

fn header(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).size(24.0).color(TEXT));
    ui.add_space(4.0);
    ui.label(RichText::new(sub).color(TEXT_2));
    ui.add_space(24.0);
}

fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 20.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn status_row(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        dot(ui, color);
        ui.label(RichText::new(label).color(TEXT_2));
        ui.label(RichText::new(value).color(TEXT));
    });
}

fn nav_item(ui: &mut Ui, label: &str, selected: bool, dot: Option<Color32>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect(rect, Rounding::same(8.0), RAISED, Stroke::new(1.0, HAIRLINE));
    } else if resp.hovered() {
        p.rect_filled(rect, Rounding::same(8.0), Color32::from_white_alpha(8));
    }
    p.text(
        rect.left_center() + egui::vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.0, egui::FontFamily::Proportional),
        if selected { TEXT } else { TEXT_2 },
    );
    if let Some(c) = dot {
        p.circle_filled(rect.right_center() - egui::vec2(14.0, 0.0), 3.5, c);
    }
    resp
}

fn code_block(ui: &mut Ui, title: &str, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(Button::new("Копировать").min_size(egui::vec2(0.0, 28.0))).clicked() {
                ui.output_mut(|o| o.copied_text = text.to_string());
            }
        });
    });
    Frame::none()
        .fill(BG_DEEP)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::new(1.0, HAIRLINE))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text.trim_end()).monospace().color(TEXT_2)).wrap(true));
        });
}

fn flow_diagram(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 96.0), Sense::hover());
    let p = ui.painter_at(rect);
    let gap = 56.0;
    let nw = ((w - 3.0 * gap) / 4.0).max(80.0);
    let labels = [("Компьютер", "ваши запросы"), ("Zapret 2", "меняет пакеты"), ("DPI провайдера", "не узнаёт трафик"), ("Сайт", "открывается")];
    let y0 = rect.top() + 4.0;
    for (i, (name, sub)) in labels.iter().enumerate() {
        let x = rect.left() + i as f32 * (nw + gap);
        let r = egui::Rect::from_min_size(egui::pos2(x, y0), egui::vec2(nw, 56.0));
        let key = i == 1;
        p.rect(
            r,
            Rounding::same(12.0),
            if key { Color32::from_rgba_unmultiplied(0x4f, 0xc3, 0xb5, 28) } else { RAISED },
            Stroke::new(1.0, if key { ACCENT } else { HAIRLINE }),
        );
        p.text(r.center(), Align2::CENTER_CENTER, *name, FontId::proportional(15.0), if key { ACCENT } else { TEXT });
        p.text(
            egui::pos2(r.center().x, r.bottom() + 16.0),
            Align2::CENTER_CENTER,
            *sub,
            FontId::proportional(12.0),
            MUTED,
        );
        if i < 3 {
            let a = egui::pos2(r.right() + 12.0, r.center().y);
            let b = egui::pos2(r.right() + gap - 12.0, r.center().y);
            let st = Stroke::new(1.5, MUTED);
            p.line_segment([a, b], st);
            p.line_segment([b, b + egui::vec2(-6.0, -4.0)], st);
            p.line_segment([b, b + egui::vec2(-6.0, 4.0)], st);
        }
    }
}

// ------------------------------------------------------------------ страницы

impl App {
    fn page_overview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Zapret 2 для Windows и OpenWrt", "Установка из официального репозитория bol-van без сторонних сборок");
        card(ui, |ui| {
            flow_diagram(ui);
            ui.add_space(8.0);
            muted(ui, "Программа меняет обработку пакетов, чтобы обойти распознавание DPI. VPN-туннеля и смены IP нет, сервер и подписка не нужны");
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(RichText::new("Состояние").size(16.0));
            ui.add_space(8.0);
            if !cfg!(windows) {
                muted(ui, "Управление Windows-установкой доступно только в Windows. Вкладка OpenWrt работает везде");
            } else {
                let (admin_txt, admin_c) = if self.admin { ("есть", OK) } else { ("нет", WARN) };
                status_row(ui, "Права администратора:", admin_txt, admin_c);
                if !self.status.known {
                    status_row(ui, "Комплект:", "проверяется", MUTED);
                } else {
                    status_row(ui, "Комплект:", if self.status.installed { "установлен" } else { "не установлен" }, if self.status.installed { OK } else { MUTED });
                    status_row(ui, "Конфигурация:", if self.status.conf { "сохранена" } else { "нет" }, if self.status.conf { OK } else { MUTED });
                    let (t, c) = match self.status.service.as_str() {
                        "Running" => ("работает", OK),
                        "Stopped" => ("остановлена", WARN),
                        _ => ("не установлена", MUTED),
                    };
                    status_row(ui, "Служба winws2:", t, c);
                }
                if !self.admin {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if btn(ui, "Перезапустить от администратора", true, true) {
                            runner::relaunch_as_admin();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        caption(ui, "Нужно для драйвера WinDivert и службы");
                    });
                }
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(RichText::new("Порядок работы").size(16.0));
            ui.add_space(8.0);
            for (n, t) in [
                ("1", "Скачайте официальный комплект zapret-win-bundle"),
                ("2", "Найдите стратегию для своего провайдера через blockcheck2"),
                ("3", "Сохраните конфигурацию и проверьте сайты в пробном запуске"),
                ("4", "При желании включите автозапуск службой winws2"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(n).monospace().color(ACCENT));
                    ui.label(RichText::new(t).color(TEXT_2));
                });
            }
        });
        ui.add_space(16.0);
        muted(ui, "Стратегия зависит от провайдера и может перестать работать. При полной блокировке IP или доступе только по белому списку способ не поможет");
    }

    fn page_download(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Загрузка комплекта", "Архив zapret-win-bundle из репозитория bol-van, загрузка встроенными средствами Windows");
        card(ui, |ui| {
            field_label(ui, "Папка установки");
            ui.add(TextEdit::singleline(&mut self.s.install_dir).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            caption(ui, "Источник: github.com/bol-van/zapret-win-bundle, ветка master. Нужен Windows 10/11 x64 и права администратора");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let enabled = cfg!(windows) && !self.runner.is_busy();
                if btn(ui, "Скачать и проверить", true, enabled) {
                    let sc = cmds::download(&self.s);
                    self.start(Task::Download, sc, ctx);
                }
                if self.status.installed {
                    caption(ui, "Комплект уже установлен, повторная загрузка перезапишет файлы");
                }
            });
        });
    }

    fn page_strategy(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Подбор стратегии", "Официальный blockcheck2 проверяет недоступный домен и показывает рабочие параметры");
        card(ui, |ui| {
            field_label(ui, "Домены для проверки (через пробел)");
            ui.add(TextEdit::singleline(&mut self.s.domains).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.s.test_tls12, "HTTPS (TCP 443)");
                ui.checkbox(&mut self.s.test_http3, "HTTP/3 (UDP 443, QUIC)");
                ui.add_space(16.0);
                field_label(ui, "Глубина");
                egui::ComboBox::from_id_source("scan")
                    .selected_text(SCAN_LEVELS[self.s.scan_level.min(3)].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, name)) in SCAN_LEVELS.iter().enumerate() {
                            ui.selectable_value(&mut self.s.scan_level, i, *name);
                        }
                    });
            });
            ui.add_space(8.0);
            caption(ui, "Остановите другие средства обхода DPI перед запуском. Проверка может занять несколько минут");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let free = cfg!(windows) && !self.runner.is_busy();
                if btn(ui, "Запустить blockcheck2", true, free) {
                    self.found.clear();
                    let sc = cmds::blockcheck(&self.s);
                    self.start(Task::Blockcheck, sc, ctx);
                }
                if btn(ui, "Остановить", false, self.runner.busy == Some(Task::Blockcheck)) {
                    self.runner.stop();
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(RichText::new("Найденные стратегии").size(16.0));
            ui.add_space(8.0);
            if self.found.is_empty() {
                muted(ui, "Пока пусто. Результаты появятся здесь по мере проверки");
            }
            let found = self.found.clone();
            for (i, f) in found.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(f.proto.label()).color(ACCENT));
                    caption(ui, &format!("{} · IPv{}", f.domain, f.ipv));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match f.proto {
                        Proto::Tls => {
                            if btn(ui, "Для HTTPS", false, true) {
                                self.s.tls_strategy = f.args.clone();
                            }
                        }
                        Proto::Quic => {
                            if btn(ui, "Для QUIC", false, true) {
                                self.s.quic_strategy = f.args.clone();
                            }
                        }
                        Proto::Http => {
                            caption(ui, "HTTP не используется");
                        }
                    });
                });
                ui.add(egui::Label::new(RichText::new(&f.args).monospace().color(TEXT_2)).wrap(true));
                if i + 1 < found.len() {
                    ui.separator();
                }
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(RichText::new("Выбранные параметры").size(16.0));
            ui.add_space(8.0);
            field_label(ui, "HTTPS, аргументы winws2");
            ui.add(TextEdit::multiline(&mut self.s.tls_strategy).font(TextStyle::Monospace).desired_rows(3).desired_width(f32::INFINITY));
            field_label(ui, "QUIC, аргументы winws2 (необязательно)");
            ui.add(TextEdit::multiline(&mut self.s.quic_strategy).font(TextStyle::Monospace).desired_rows(2).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            caption(ui, "Можно вставить результат blockcheck2 вручную, без слова winws2");
        });
    }

    fn page_launch(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Конфигурация и пробный запуск", "Файлы guide.conf и guide-hosts.txt можно править вручную");
        card(ui, |ui| {
            ui.checkbox(&mut self.s.use_hostlist, "Применять только к доменам из списка");
            if self.s.use_hostlist {
                field_label(ui, "Список доменов, по одному на строку");
                ui.add(TextEdit::multiline(&mut self.s.hosts).font(TextStyle::Monospace).desired_rows(8).desired_width(f32::INFINITY));
                let n = self.s.hosts.lines().filter(|l| !l.trim().is_empty()).count();
                caption(ui, &format!("Доменов: {n}. Рекомендуется до 100, поддомены учитываются автоматически"));
            }
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(RichText::new("Предпросмотр guide.conf").size(16.0));
            ui.add_space(8.0);
            let mut preview = cmds::build_conf(&self.s).map(|c| c.0.replace("\r\n", "\n")).unwrap_or_else(|| "Выберите стратегию на предыдущем шаге".into());
            ui.add(TextEdit::multiline(&mut preview).font(TextStyle::Monospace).desired_rows(8).desired_width(f32::INFINITY).interactive(false));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, "Сохранить конфигурацию", true, !self.s.tls_strategy.trim().is_empty() || !self.s.quic_strategy.trim().is_empty()) {
                    self.save_conf();
                }
                let can = cfg!(windows) && self.status.conf && !self.runner.is_busy();
                if btn(ui, "Пробный запуск", false, can) {
                    let exe = cmds::winws_exe(&self.s);
                    let cwd = cmds::winws_dir(&self.s);
                    let arg = format!("@{}", cmds::conf_path(&self.s));
                    self.push(Kind::Cmd, "> winws2.exe @guide.conf");
                    self.trial = true;
                    self.runner.run_program(Task::Trial, &exe, &[arg], Some(&cwd), ctx);
                }
                if btn(ui, "Остановить", false, self.trial) {
                    self.runner.stop();
                }
            });
            ui.add_space(4.0);
            caption(ui, "В пробном режиме откройте проверяемые сайты в браузере, затем нажмите «Остановить». Остановка работает как Ctrl+C");
        });
    }

    fn page_autostart(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Автозапуск вместе с Windows", "Служба winws2 с проверенной конфигурацией. Её можно остановить и включить вручную");
        card(ui, |ui| {
            let free = cfg!(windows) && !self.runner.is_busy();
            ui.horizontal(|ui| {
                if btn(ui, "Установить службу", true, free && self.status.conf) {
                    let sc = cmds::service_install(&self.s);
                    self.start(Task::ServiceInstall, sc, ctx);
                }
                if !self.status.conf {
                    caption(ui, "Сначала сохраните конфигурацию");
                }
            });
            ui.add_space(8.0);
            let has = self.status.service == "Running" || self.status.service == "Stopped";
            ui.horizontal(|ui| {
                if btn(ui, "Запустить", false, free && has && self.status.service == "Stopped") {
                    self.start(Task::ServiceCtl, cmds::service_start(), ctx);
                }
                if btn(ui, "Временно остановить", false, free && self.status.service == "Running") {
                    self.start(Task::ServiceCtl, cmds::service_stop(), ctx);
                }
                if btn(ui, "Включить автозапуск", false, free && has) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(true), ctx);
                }
                if btn(ui, "Отключить автозапуск", false, free && has) {
                    self.start(Task::ServiceCtl, cmds::service_autostart(false), ctx);
                }
            });
            ui.add_space(8.0);
            caption(ui, "Для ручной остановки в PowerShell: Stop-Service -Name 'winws2'");
        });
    }

    fn page_update(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Обновление с резервной копией", "Установленные файлы сравниваются с официальным архивом");
        card(ui, |ui| {
            muted(ui, "Если комплект изменился, программа остановит службу, сохранит копию папки zapret-winws и заменит файлы. guide.conf и список доменов останутся");
            ui.add_space(12.0);
            let can = cfg!(windows) && !self.runner.is_busy() && self.status.installed;
            if btn(ui, "Проверить и обновить", true, can) {
                let sc = cmds::update(&self.s);
                self.start(Task::Update, sc, ctx);
            }
        });
    }

    fn page_remove(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        header(ui, "Удаление Zapret 2", "Останавливает программу и убирает службу winws2");
        card(ui, |ui| {
            ui.checkbox(&mut self.s.remove_windivert, "Удалить драйвер WinDivert, если он не нужен другим программам");
            ui.checkbox(&mut self.s.remove_files, "Удалить папку установки");
            ui.add_space(12.0);
            let can = cfg!(windows) && !self.runner.is_busy();
            if ui
                .add_enabled(can, Button::new(RichText::new("Удалить").color(ERR)).min_size(egui::vec2(0.0, 36.0)))
                .clicked()
            {
                let sc = cmds::uninstall(&self.s);
                self.start(Task::Uninstall, sc, ctx);
            }
        });
    }

    fn page_openwrt(&mut self, ui: &mut Ui, _ctx: &egui::Context) {
        header(ui, "Роутер OpenWrt", "OpenWrt 22.03+ с firewall4 и nftables, доступ по SSH от root. Команды выполняются на роутере");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field_label(ui, "Адрес роутера");
                    ui.add(TextEdit::singleline(&mut self.s.ow_host).desired_width(180.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, "Порт SSH");
                    ui.add(TextEdit::singleline(&mut self.s.ow_port).desired_width(72.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, "Версия Zapret 2");
                    ui.add(TextEdit::singleline(&mut self.s.ow_version).desired_width(120.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, "Интерфейс LAN");
                    ui.add(TextEdit::singleline(&mut self.s.ow_lan).desired_width(96.0));
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn(ui, "Открыть SSH-терминал", true, true) {
                    runner::open_ssh_terminal(&cmds::ow_ssh(&self.s));
                }
                caption(ui, "Домены и стратегия берутся со страниц «Подбор стратегии» и «Конфигурация»");
            });
        });
        let blocks: [(&str, String); 7] = [
            ("1. Скачать официальный архив", cmds::ow_download(&self.s)),
            ("2. Подобрать стратегию", cmds::ow_blockcheck(&self.s)),
            ("3. Сохранить настройки и запустить установщик", cmds::ow_install(&self.s)),
            ("4. Управление службой", format!("{}{}{}{}", cmds::ow_service("start"), cmds::ow_service("stop"), cmds::ow_service("enable"), cmds::ow_service("disable"))),
            ("5. Обновление с сохранением config и списков", cmds::ow_update(&self.s)),
            ("6. Удаление", cmds::ow_uninstall()),
            ("Подключение", cmds::ow_ssh(&self.s)),
        ];
        for (title, text) in blocks {
            ui.add_space(16.0);
            card(ui, |ui| code_block(ui, title, &text));
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain(ctx);

        egui::SidePanel::left("nav")
            .exact_width(248.0)
            .resizable(false)
            .frame(Frame::none().fill(BG_DEEP).inner_margin(Margin::same(16.0)).stroke(Stroke::new(1.0, HAIRLINE)))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    dot(ui, if self.status.service == "Running" { OK } else { MUTED });
                    ui.label(RichText::new("zapret2-easy").size(16.0));
                });
                ui.add_space(16.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (page, name) in PAGES {
                    let d = match page {
                        Page::Download if self.status.installed => Some(OK),
                        Page::Launch if self.status.conf => Some(OK),
                        Page::Autostart if self.status.service == "Running" => Some(OK),
                        Page::Autostart if self.status.service == "Stopped" => Some(WARN),
                        _ => None,
                    };
                    if page == Page::OpenWrt {
                        ui.add_space(16.0);
                    }
                    if nav_item(ui, name, self.page == page, d).clicked() {
                        self.page = page;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    caption(ui, "Zapret 2 — bol-van, WinDivert — basil00");
                    caption(ui, "Руководство: denpiligrim.ru/guides/zapret2");
                });
            });

        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .min_height(120.0)
            .default_height(200.0)
            .frame(Frame::none().fill(BG_DEEP).inner_margin(Margin::symmetric(32.0, 12.0)).stroke(Stroke::new(1.0, HAIRLINE)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Журнал").color(TEXT_2));
                    if let Some(t) = self.runner.busy.filter(|t| *t != Task::Probe) {
                        dot(ui, ACCENT);
                        caption(ui, t.title());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(Button::new("Очистить").min_size(egui::vec2(0.0, 28.0))).clicked() {
                            self.log.clear();
                        }
                        if self.runner.busy.map(|t| t != Task::Probe).unwrap_or(false)
                            && ui.add(Button::new("Остановить").min_size(egui::vec2(0.0, 28.0))).clicked()
                        {
                            self.runner.stop();
                        }
                    });
                });
                let row_h = 18.0;
                ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show_rows(ui, row_h, self.log.len(), |ui, range| {
                    for (kind, line) in &self.log[range] {
                        let c = match kind {
                            Kind::Info => TEXT_2,
                            Kind::Ok => OK,
                            Kind::Err => ERR,
                            Kind::Cmd => ACCENT,
                        };
                        ui.label(RichText::new(line).monospace().color(c));
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(Margin::symmetric(32.0, 24.0)))
            .show(ctx, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(960.0));
                    match self.page {
                        Page::Overview => self.page_overview(ui, ctx),
                        Page::Download => self.page_download(ui, ctx),
                        Page::Strategy => self.page_strategy(ui, ctx),
                        Page::Launch => self.page_launch(ui, ctx),
                        Page::Autostart => self.page_autostart(ui, ctx),
                        Page::Update => self.page_update(ui, ctx),
                        Page::Remove => self.page_remove(ui, ctx),
                        Page::OpenWrt => self.page_openwrt(ui, ctx),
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
