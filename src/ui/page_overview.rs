use crate::app::App;
use crate::runner::{self};
use crate::t;
use crate::theme::pal;
use crate::ui::widgets::*;
use eframe::egui::{self, RichText, Ui, ViewportCommand};

impl App {
    pub(crate) fn win_free(&self) -> bool {
        cfg!(windows) && !self.runner.is_busy()
    }

    pub(crate) fn page_overview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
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
                    if st.installed {
                        let version = if st.version.is_empty() {
                            t!(self.s, "неизвестна", "unknown")
                        } else {
                            st.version.as_str()
                        };
                        status_row(
                            ui,
                            t!(self.s, "Версия zapret2:", "zapret2 version:"),
                            version,
                            p.text2,
                        );
                    }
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
}
