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

// ------------------------------------------------------------- settings rows

use crate::catalog::{self, Def, Kind, Level, Risk};
use crate::model::compile_win::value_text;
use crate::model::validate::{validate, ErrorCode};
use crate::model::Value;
use crate::ui::page_settings::{glossary_terms_in, highlight, level_name, RowState};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Checkbox, ComboBox, TextEdit};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalloutKind {
    Info,
    Warning,
}

/// A short label. Always text, never color alone.
pub(crate) fn badge(ui: &mut Ui, text: &str, color: Color32) {
    Frame::none()
        .stroke(Stroke::new(1.0_f32, color))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(color));
        });
}

pub(crate) fn callout(ui: &mut Ui, kind: CalloutKind, text: &str) {
    let p = pal();
    let (word, color) = match kind {
        CalloutKind::Info => ("i", p.accent),
        CalloutKind::Warning => ("!", p.warn),
    };
    Frame::none()
        .fill(p.raised)
        .stroke(Stroke::new(1.0_f32, color))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(word).strong().color(color));
                ui.label(RichText::new(text).color(p.text));
            });
        });
}

/// A text field with a clear button. Returns true when the text changed.
pub(crate) fn search_box(ui: &mut Ui, text: &mut String, hint: &str, clear: &str) -> bool {
    let before = text.clone();
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(text)
                .hint_text(hint)
                .desired_width(260.0),
        );
        if !text.is_empty() && small_btn(ui, clear, true) {
            text.clear();
        }
    });
    *text != before
}

/// Basic, Advanced, Expert. Returns true when the choice changed.
pub(crate) fn level_switch(
    ui: &mut Ui,
    level: &mut crate::settings::ScreenLevel,
    en: bool,
) -> bool {
    use crate::settings::ScreenLevel as L;
    let before = *level;
    ui.horizontal(|ui| {
        for (value, l) in [
            (L::Basic, Level::Basic),
            (L::Advanced, Level::Advanced),
            (L::Expert, Level::Expert),
        ] {
            ui.selectable_value(level, value, level_name(l, en));
        }
    });
    *level != before
}

/// Text with the words of the query marked.
pub(crate) fn highlighted(ui: &mut Ui, text: &str, query: &str, size: f32, color: Color32) {
    let p = pal();
    let mut job = LayoutJob::default();
    for (piece, hit) in highlight(text, query) {
        let mut format = TextFormat {
            font_id: FontId::proportional(size),
            color,
            ..Default::default()
        };
        if hit {
            format.background =
                Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 70);
        }
        job.append(&piece, 0.0, format);
    }
    job.wrap.max_width = ui.available_width();
    ui.label(job);
}

/// The short explanation of a technical word, on hover and on keyboard focus.
pub(crate) fn glossary_hint(ui: &mut Ui, term: &str, en: bool) {
    let Some(text) = catalog::glossary(term) else {
        return;
    };
    let tip = if en { text.en } else { text.ru };
    let resp = ui.add(
        Button::new(RichText::new(term.to_uppercase()).size(12.0)).min_size(egui::vec2(24.0, 24.0)),
    );
    resp.on_hover_text(tip);
}

pub(crate) enum RowEvent {
    Nothing,
    Changed,
    Reset,
    /// Open the setting with this id.
    Open(&'static str),
}

pub(crate) struct RowView<'a> {
    pub def: &'a Def,
    pub state: &'a RowState,
    pub dimmed: bool,
    pub en: bool,
    pub show_flag: bool,
    pub query: &'a str,
}

/// What the person typed and the error it earned; kept while the text is not valid.
pub(crate) type Typed = Option<(String, Option<ErrorCode>)>;

fn pick(t: catalog::Text, en: bool) -> &'static str {
    if en {
        t.en
    } else {
        t.ru
    }
}

/// One setting: title with badges, control, plain sentence, the fold, the option name, reset.
pub(crate) fn setting_row(
    ui: &mut Ui,
    v: &RowView,
    value: &mut Option<Value>,
    typed: &mut Typed,
) -> RowEvent {
    let p = pal();
    let (def, en) = (v.def, v.en);
    let mut event = RowEvent::Nothing;
    Frame::none()
        .fill(p.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, p.hair))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_enabled_ui(!v.dimmed, |ui| {
                ui.horizontal_wrapped(|ui| {
                    highlighted(ui, pick(def.title, en), v.query, 15.0, p.text);
                    if def.risk != Risk::Safe {
                        let word = match def.risk {
                            Risk::Careful => i18n::tr(en, "Осторожно", "Careful"),
                            _ => i18n::tr(en, "Опасно", "Dangerous"),
                        };
                        badge(
                            ui,
                            word,
                            if def.risk == Risk::Careful {
                                p.warn
                            } else {
                                p.err
                            },
                        );
                    }
                    match (def.on.windows, def.on.router) {
                        (true, false) => badge(ui, "Windows", p.muted),
                        (false, true) => badge(ui, i18n::tr(en, "Роутер", "Router"), p.muted),
                        _ => {}
                    }
                    if v.state.above_level {
                        badge(ui, level_name(def.level, en), p.muted);
                    }
                });
                if v.state.above_level && v.state.set {
                    caption(
                        ui,
                        &format!(
                            "{} {}",
                            i18n::tr(en, "Задано на уровне", "Set at"),
                            level_name(def.level, en)
                        ),
                    );
                }
                ui.add_space(4.0);
                if let RowEvent::Changed = control(ui, v, value, typed) {
                    event = RowEvent::Changed;
                }
                highlighted(ui, pick(def.plain, en), v.query, 13.0, p.text2);
                for missing in &v.state.missing {
                    let name = catalog::get(missing).map_or(*missing, |d| pick(d.title, en));
                    ui.add_space(4.0);
                    callout(
                        ui,
                        CalloutKind::Warning,
                        &format!(
                            "{}: {name}",
                            i18n::tr(en, "Нужна другая настройка", "Needs another setting")
                        ),
                    );
                    if small_btn(
                        ui,
                        i18n::tr(en, "Открыть эту настройку", "Open that setting"),
                        true,
                    ) {
                        event = RowEvent::Open(missing);
                    }
                }
                more_fold(ui, v);
                if v.show_flag {
                    if let Some(name) = def.flag.or(def.var) {
                        ui.label(RichText::new(name).monospace().size(12.0).color(p.muted));
                    }
                }
                if value.is_some() && small_btn(ui, i18n::tr(en, "Сбросить", "Reset"), true)
                {
                    *value = None;
                    *typed = None;
                    event = RowEvent::Reset;
                }
            });
            if v.dimmed {
                caption(
                    ui,
                    i18n::tr(
                        en,
                        "Эта настройка не работает на выбранной системе",
                        "This setting does not work on the chosen system",
                    ),
                );
            }
        });
    ui.add_space(8.0);
    event
}

fn control(ui: &mut Ui, v: &RowView, value: &mut Option<Value>, typed: &mut Typed) -> RowEvent {
    let (def, en) = (v.def, v.en);
    let label = pick(def.title, en);
    match def.kind {
        Kind::Flag => {
            let mut on = value.is_some();
            let word = if on {
                i18n::tr(en, "Включено", "On")
            } else {
                i18n::tr(en, "Выключено", "Off")
            };
            if ui
                .add(Checkbox::new(&mut on, word))
                .on_hover_text(label)
                .changed()
            {
                *value = on.then_some(Value::Flag(true));
                return RowEvent::Changed;
            }
        }
        Kind::Bool01 => {
            let mut on = match value {
                Some(Value::Int(n)) => *n == 1,
                _ => def.default == Some("1"),
            };
            let word = if on {
                i18n::tr(en, "Включено", "On")
            } else {
                i18n::tr(en, "Выключено", "Off")
            };
            if ui
                .add(Checkbox::new(&mut on, word))
                .on_hover_text(label)
                .changed()
            {
                *value = Some(Value::Int(i64::from(on)));
                return RowEvent::Changed;
            }
        }
        Kind::Choice(choices) => {
            let current = match value {
                Some(Value::Text(t)) => t.clone(),
                _ => def.default.unwrap_or("").to_string(),
            };
            let mut picked = None;
            ComboBox::from_id_source(("choice", def.id))
                .selected_text(current.as_str())
                .show_ui(ui, |ui| {
                    for c in choices {
                        if ui.selectable_label(current == *c, *c).clicked() {
                            picked = Some(c.to_string());
                        }
                    }
                });
            if let Some(c) = picked {
                *value = Some(Value::Text(c));
                return RowEvent::Changed;
            }
        }
        Kind::ChoiceList(choices) => {
            let mut chosen: Vec<String> = match value {
                Some(Value::List(items)) => items.clone(),
                _ => Vec::new(),
            };
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for c in choices {
                    let mut on = chosen.iter().any(|x| x == c);
                    if ui.checkbox(&mut on, *c).changed() {
                        changed = true;
                        chosen.retain(|x| x != c);
                        if on {
                            chosen.push(c.to_string());
                        }
                    }
                }
            });
            if changed {
                chosen.sort_by_key(|x| choices.iter().position(|c| c == x));
                *value = (!chosen.is_empty()).then_some(Value::List(chosen));
                return RowEvent::Changed;
            }
        }
        _ => return text_control(ui, v, value, typed),
    }
    RowEvent::Nothing
}

fn text_control(
    ui: &mut Ui,
    v: &RowView,
    value: &mut Option<Value>,
    typed: &mut Typed,
) -> RowEvent {
    let (def, en) = (v.def, v.en);
    let id = ui.make_persistent_id(("setting", def.id));
    let focused = ui.memory(|m| m.has_focus(id));
    let current = value.as_ref().map(value_text).unwrap_or_default();
    // Keep the field in step with the configuration unless the person is typing or has an error.
    if !focused && typed.as_ref().is_none_or_error_free() {
        *typed = Some((current, None));
    }
    let buffer = typed.get_or_insert_with(|| (String::new(), None));
    let mut event = RowEvent::Nothing;
    ui.horizontal(|ui| {
        let hint = def.default.unwrap_or("");
        let resp = ui.add(
            TextEdit::singleline(&mut buffer.0)
                .id(id)
                .hint_text(hint)
                .desired_width(320.0),
        );
        if let Kind::Int { min, max } = def.kind {
            caption(
                ui,
                &format!(
                    "{} {min} {} {max}",
                    i18n::tr(en, "от", "from"),
                    i18n::tr(en, "до", "to")
                ),
            );
        }
        if resp.changed() && apply_typed(def, buffer, value) {
            event = RowEvent::Changed;
        }
    });
    if let Some(code) = buffer.1 {
        let t = catalog::error_text(code);
        ui.label(RichText::new(pick(t, en)).color(pal().err));
    }
    event
}

/// Applies what was typed: a valid text becomes the value, an empty text removes it, and an
/// invalid text keeps what was typed, records the error and leaves the value alone.
/// Returns true when the value changed.
pub(crate) fn apply_typed(
    def: &Def,
    typed: &mut (String, Option<ErrorCode>),
    value: &mut Option<Value>,
) -> bool {
    match validate(def, &typed.0) {
        Ok(val) => {
            *value = Some(val);
            typed.1 = None;
            true
        }
        Err(ErrorCode::Required) => {
            *value = None;
            typed.1 = None;
            true
        }
        Err(code) => {
            typed.1 = Some(code);
            false
        }
    }
}

trait ErrorFree {
    fn is_none_or_error_free(&self) -> bool;
}

impl ErrorFree for Option<&(String, Option<ErrorCode>)> {
    fn is_none_or_error_free(&self) -> bool {
        self.map_or(true, |(_, e)| e.is_none())
    }
}

fn more_fold(ui: &mut Ui, v: &RowView) {
    let (def, en) = (v.def, v.en);
    egui::CollapsingHeader::new(i18n::tr(en, "Подробнее", "More"))
        .id_source(("more", def.id))
        .show(ui, |ui| {
            let default = def.default.unwrap_or(i18n::tr(en, "не задано", "not set"));
            ui.label(format!(
                "{}: {default}",
                i18n::tr(en, "По умолчанию", "Default")
            ));
            match def.risk {
                Risk::Safe => {}
                Risk::Careful => {
                    ui.label(i18n::tr(
                        en,
                        "Может нарушить работу некоторых сайтов.",
                        "Can break some sites.",
                    ));
                }
                Risk::Dangerous => {
                    ui.label(i18n::tr(
                        en,
                        "Может отключить интернет. Запомните прежнее значение, чтобы вернуть его.",
                        "Can cut internet access. Note the old value so you can bring it back.",
                    ));
                }
            }
            for (heading, ids) in [
                (i18n::tr(en, "Нужны настройки", "Needs"), def.requires),
                (i18n::tr(en, "Исключает", "Excludes"), def.conflicts),
            ] {
                if ids.is_empty() {
                    continue;
                }
                let names: Vec<&str> = ids
                    .iter()
                    .map(|id| catalog::get(id).map_or(*id, |d| pick(d.title, en)))
                    .collect();
                ui.label(format!("{heading}: {}", names.join(", ")));
            }
            let text = format!("{} {}", pick(def.title, en), pick(def.plain, en));
            let terms = glossary_terms_in(&text);
            if !terms.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(i18n::tr(en, "Слова:", "Words:"));
                    for term in terms {
                        glossary_hint(ui, term, en);
                    }
                });
            }
        });
}
