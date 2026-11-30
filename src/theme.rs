//! Theme: a neutral palette with one accent, dark and light. Spacing follows a 4 px grid.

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
    pub border: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub ok: Color32,
    pub err: Color32,
    pub warn: Color32,
}

pub fn pal() -> Pal {
    palette(LIGHT.load(Ordering::Relaxed))
}

/// The palette of one theme. Text pairs reach 4.5 to 1 and control borders 3 to 1 (tested below).
pub fn palette(light: bool) -> Pal {
    if light {
        Pal {
            bg_deep: Color32::from_rgb(0xec, 0xee, 0xf2),
            bg: Color32::from_rgb(0xf6, 0xf7, 0xf9),
            card: Color32::WHITE,
            raised: Color32::from_rgb(0xea, 0xed, 0xf2),
            text: Color32::from_rgb(0x14, 0x16, 0x1c),
            text2: Color32::from_rgb(0x4a, 0x50, 0x60),
            muted: Color32::from_rgb(0x61, 0x69, 0x7c),
            hair: Color32::from_rgba_unmultiplied(0, 0, 0, 26),
            accent: Color32::from_rgb(0x0c, 0x77, 0x6c),
            border: Color32::from_rgb(0x6c, 0x72, 0x7f),
            hover: Color32::from_rgb(0xdf, 0xe3, 0xea),
            active: Color32::from_rgb(0xd3, 0xd8, 0xe1),
            ok: Color32::from_rgb(0x00, 0x79, 0x42),
            err: Color32::from_rgb(0xc9, 0x29, 0x2f),
            warn: Color32::from_rgb(0x9a, 0x5a, 0x00),
        }
    } else {
        Pal {
            bg_deep: Color32::from_rgb(0x07, 0x08, 0x0d),
            bg: Color32::from_rgb(0x0b, 0x0d, 0x14),
            card: Color32::from_rgb(0x11, 0x14, 0x1c),
            raised: Color32::from_rgb(0x1a, 0x1e, 0x28),
            text: Color32::from_rgb(0xee, 0xf0, 0xf5),
            text2: Color32::from_rgb(0xa3, 0xa9, 0xb8),
            muted: Color32::from_rgb(0x80, 0x88, 0x9c),
            hair: Color32::from_rgba_unmultiplied(238, 240, 245, 20),
            accent: Color32::from_rgb(0x4f, 0xc3, 0xb5),
            border: Color32::from_rgb(0x74, 0x7b, 0x8f),
            hover: Color32::from_rgb(0x23, 0x28, 0x34),
            active: Color32::from_rgb(0x2b, 0x31, 0x3f),
            ok: Color32::from_rgb(0x4c, 0xc3, 0x8a),
            err: Color32::from_rgb(0xed, 0x50, 0x55),
            warn: Color32::from_rgb(0xd9, 0xa4, 0x41),
        }
    }
}

pub fn apply(ctx: &egui::Context, light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
    let p = pal();
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.bg_deep;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.hair);
    v.selection.bg_fill =
        Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 60);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.hyperlink_color = p.accent;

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
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.hair);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text2);
    for (w, fill) in [
        (&mut v.widgets.inactive, p.raised),
        (&mut v.widgets.hovered, p.hover),
        (&mut v.widgets.active, p.active),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, p.border);
        w.fg_stroke = Stroke::new(1.0_f32, p.text);
    }
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.interact_size.y = 36.0;
    style.spacing.window_margin = egui::Margin::same(16.0);
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(24.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio of two opaque colors.
    pub fn contrast(a: Color32, b: Color32) -> f64 {
        fn lin(c: u8) -> f64 {
            let c = f64::from(c) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        fn lum(c: Color32) -> f64 {
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        }
        let (hi, lo) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn s0a_12_text_pairs_reach_4_5_to_1_in_both_themes() {
        for light in [false, true] {
            let p = palette(light);
            let surfaces = [p.bg_deep, p.bg, p.card, p.raised];
            let texts = [
                ("text", p.text),
                ("text2", p.text2),
                ("muted", p.muted),
                ("accent", p.accent),
                ("ok", p.ok),
                ("err", p.err),
                ("warn", p.warn),
            ];
            for (name, fg) in texts {
                for bg in surfaces {
                    let ratio = contrast(fg, bg);
                    assert!(ratio >= 4.5, "light={light} {name} on {bg:?}: {ratio:.2}");
                }
            }
            let primary = contrast(p.bg_deep, p.text);
            assert!(
                primary >= 4.5,
                "light={light} primary button label: {primary:.2}"
            );
        }
    }

    #[test]
    fn s0a_12_control_borders_reach_3_to_1_in_both_themes() {
        for light in [false, true] {
            let p = palette(light);
            for bg in [p.bg_deep, p.bg, p.card, p.raised, p.hover, p.active] {
                let ratio = contrast(p.border, bg);
                assert!(ratio >= 3.0, "light={light} border on {bg:?}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn s0a_12_contrast_of_black_on_white_is_21() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    }
}
