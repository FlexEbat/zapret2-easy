//! Тема: нейтральная палитра с одним акцентом, тёмная и светлая. Отступы по сетке 4 px.

use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};
use std::sync::atomic::{AtomicBool, Ordering};

static LIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg_deep: Color32,
    pub bg: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub muted: Color32,
    pub hair: Color32,
    pub accent: Color32,
    pub ok: Color32,
    pub err: Color32,
    pub warn: Color32,
    pub light: bool,
}

pub fn pal() -> Pal {
    if LIGHT.load(Ordering::Relaxed) {
        Pal {
            bg_deep: Color32::from_rgb(0xec, 0xee, 0xf2),
            bg: Color32::from_rgb(0xf6, 0xf7, 0xf9),
            card: Color32::WHITE,
            raised: Color32::from_rgb(0xea, 0xed, 0xf2),
            text: Color32::from_rgb(0x14, 0x16, 0x1c),
            text2: Color32::from_rgb(0x4a, 0x50, 0x60),
            muted: Color32::from_rgb(0x6f, 0x77, 0x8a),
            hair: Color32::from_rgba_unmultiplied(0, 0, 0, 26),
            accent: Color32::from_rgb(0x1a, 0x85, 0x7a),
            ok: Color32::from_rgb(0x1a, 0x93, 0x5c),
            err: Color32::from_rgb(0xcf, 0x2f, 0x35),
            warn: Color32::from_rgb(0xb0, 0x70, 0x0c),
            light: true,
        }
    } else {
        Pal {
            bg_deep: Color32::from_rgb(0x07, 0x08, 0x0d),
            bg: Color32::from_rgb(0x0b, 0x0d, 0x14),
            card: Color32::from_rgb(0x11, 0x14, 0x1c),
            raised: Color32::from_rgb(0x1a, 0x1e, 0x28),
            text: Color32::from_rgb(0xee, 0xf0, 0xf5),
            text2: Color32::from_rgb(0xa3, 0xa9, 0xb8),
            muted: Color32::from_rgb(0x7a, 0x82, 0x96),
            hair: Color32::from_rgba_unmultiplied(238, 240, 245, 20),
            accent: Color32::from_rgb(0x4f, 0xc3, 0xb5),
            ok: Color32::from_rgb(0x4c, 0xc3, 0x8a),
            err: Color32::from_rgb(0xe5, 0x48, 0x4d),
            warn: Color32::from_rgb(0xd9, 0xa4, 0x41),
            light: false,
        }
    }
}

pub fn apply(ctx: &egui::Context, light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
    let p = pal();
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.bg_deep;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0, p.hair);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 60);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;

    let r = Rounding::same(8.0);
    let hover = if light { Color32::from_rgb(0xdf, 0xe3, 0xea) } else { Color32::from_rgb(0x23, 0x28, 0x34) };
    let active = if light { Color32::from_rgb(0xd3, 0xd8, 0xe1) } else { Color32::from_rgb(0x2b, 0x31, 0x3f) };
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.hair);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text2);
    for (w, fill) in [(&mut v.widgets.inactive, p.raised), (&mut v.widgets.hovered, hover), (&mut v.widgets.active, active)] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, p.hair);
        w.fg_stroke = Stroke::new(1.0, p.text);
    }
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
