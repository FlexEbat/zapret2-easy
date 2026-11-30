use crate::i18n;
use crate::theme::pal;
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Frame, Margin, RichText, Rounding, Sense, Stroke, Ui,
};

// ------------------------------------------------------------------ widgets

pub(crate) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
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

pub(crate) fn btn(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> bool {
    let p = pal();
    let b = if primary {
        Button::new(RichText::new(text).color(p.bg_deep)).fill(p.text)
    } else {
        Button::new(text)
    };
    ui.add_enabled(enabled, b.min_size(egui::vec2(0.0, 36.0)))
        .clicked()
}

pub(crate) fn small_btn(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, Button::new(text).min_size(egui::vec2(0.0, 28.0)))
        .clicked()
}

pub(crate) fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(pal().text2));
}

pub(crate) fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(pal().muted));
}

pub(crate) fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(pal().text2));
}

pub(crate) fn h2(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0));
    ui.add_space(8.0);
}

pub(crate) fn header(ui: &mut Ui, title: &str, sub: &str) {
    let p = pal();
    ui.label(RichText::new(title).size(24.0).color(p.text));
    ui.add_space(4.0);
    ui.label(RichText::new(sub).color(p.text2));
    ui.add_space(24.0);
}

pub(crate) fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 20.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

pub(crate) fn status_row(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        dot(ui, color);
        ui.label(RichText::new(label).color(pal().text2));
        ui.label(RichText::new(value).color(pal().text));
    });
}

pub(crate) fn nav_item(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    dot: Option<Color32>,
) -> egui::Response {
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
pub(crate) fn code_block(ui: &mut Ui, title: &str, text: &str, run_label: Option<&str>) -> bool {
    let p = pal();
    let mut run = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if small_btn(
                ui,
                &format!("Copy / {}", crate::i18n::tr(false, "Копировать", "Copy")),
                true,
            ) {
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

pub(crate) fn flow_diagram(ui: &mut Ui, en: bool) {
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
