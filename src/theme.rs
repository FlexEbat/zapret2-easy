//! Тема: нейтральная палитра «ink» с одним акцентом. Отступы по сетке 4 px.

use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

pub const BG_DEEP: Color32 = Color32::from_rgb(0x07, 0x08, 0x0d);
pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x14);
pub const CARD: Color32 = Color32::from_rgb(0x11, 0x14, 0x1c);
pub const RAISED: Color32 = Color32::from_rgb(0x1a, 0x1e, 0x28);
pub const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
pub const TEXT_2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
pub const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);
pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(19, 19, 20, 20);
/// Акцент: цвет индикатора связи. Закрашивает выделение, статус и ключевой узел схемы.
pub const ACCENT: Color32 = Color32::from_rgb(0x4f, 0xc3, 0xb5);
pub const OK: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x8a);
pub const ERR: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);
pub const WARN: Color32 = Color32::from_rgb(0xd9, 0xa4, 0x41);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = BG_DEEP;
    v.faint_bg_color = CARD;
    v.window_stroke = Stroke::new(1.0, HAIRLINE);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x4f, 0xc3, 0xb5, 60);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;

    let r = Rounding::same(8.0);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_2);
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x23, 0x28, 0x34);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x23, 0x28, 0x34);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(238, 240, 245, 40));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.bg_fill = Color32::from_rgb(0x2b, 0x31, 0x3f);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x2b, 0x31, 0x3f);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.interact_size.y = 36.0;
    style.spacing.window_margin = egui::Margin::same(16.0);
    style.text_styles = [
        (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}
