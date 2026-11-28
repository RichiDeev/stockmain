//! Tema monocromático: sólo grises, líneas rectas, sin acentos de color.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Vec2, Visuals};

use crate::domain::settings::{Density, Theme};

const fn g(v: u8) -> Color32 {
    Color32::from_gray(v)
}

struct Palette {
    window: Color32,
    panel: Color32,
    extreme: Color32,
    faint: Color32,
    text: Color32,
    text_weak: Color32,
    text_strong: Color32,
    line: Color32,
    line_strong: Color32,
    inactive: Color32,
    hovered: Color32,
    active: Color32,
    selected: Color32,
    selected_text: Color32,
}

const LIGHT: Palette = Palette {
    window: g(244),
    panel: g(236),
    extreme: g(255),
    faint: g(240),
    text: g(40),
    text_weak: g(110),
    text_strong: g(10),
    line: g(200),
    line_strong: g(90),
    inactive: g(226),
    hovered: g(212),
    active: g(190),
    selected: g(60),
    selected_text: g(250),
};

const DARK: Palette = Palette {
    window: g(28),
    panel: g(36),
    extreme: g(18),
    faint: g(32),
    text: g(214),
    text_weak: g(140),
    text_strong: g(245),
    line: g(70),
    line_strong: g(170),
    inactive: g(50),
    hovered: g(66),
    active: g(86),
    selected: g(205),
    selected_text: g(20),
};

pub fn apply(ctx: &egui::Context, theme: Theme, density: Density) {
    let (p, base) = match theme {
        Theme::Light => (&LIGHT, Visuals::light()),
        Theme::Dark => (&DARK, Visuals::dark()),
    };
    let mut v = base;
    let zero = CornerRadius::ZERO;

    v.dark_mode = theme == Theme::Dark;
    v.weak_text_color = Some(p.text_weak);
    v.window_fill = p.window;
    v.panel_fill = p.panel;
    v.extreme_bg_color = p.extreme;
    v.faint_bg_color = p.faint;
    v.code_bg_color = p.faint;
    v.hyperlink_color = p.text_strong;
    v.warn_fg_color = p.text_strong;
    v.error_fg_color = p.text_strong;
    v.window_corner_radius = zero;
    v.menu_corner_radius = zero;
    v.window_stroke = Stroke::new(1.0, p.line_strong);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, p.selected_text);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);

    w.inactive.bg_fill = p.inactive;
    w.inactive.weak_bg_fill = p.inactive;
    w.inactive.bg_stroke = Stroke::new(1.0, p.line);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);

    w.hovered.bg_fill = p.hovered;
    w.hovered.weak_bg_fill = p.hovered;
    w.hovered.bg_stroke = Stroke::new(1.0, p.line_strong);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text_strong);

    w.active.bg_fill = p.active;
    w.active.weak_bg_fill = p.active;
    w.active.bg_stroke = Stroke::new(1.0, p.text_strong);
    w.active.fg_stroke = Stroke::new(2.0, p.text_strong);

    w.open.bg_fill = p.active;
    w.open.weak_bg_fill = p.active;
    w.open.bg_stroke = Stroke::new(1.0, p.line_strong);
    w.open.fg_stroke = Stroke::new(1.0, p.text_strong);

    for ws in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        ws.corner_radius = zero;
        ws.expansion = 0.0;
    }

    ctx.set_visuals(v);

    ctx.global_style_mut(|s| {
        let (item, pad, interact_h, indent) = match density {
            Density::Compact => (Vec2::new(6.0, 3.0), Vec2::new(6.0, 2.0), 20.0, 14.0),
            Density::Spacious => (Vec2::new(10.0, 8.0), Vec2::new(10.0, 5.0), 28.0, 20.0),
        };
        s.spacing.item_spacing = item;
        s.spacing.button_padding = pad;
        s.spacing.interact_size.y = interact_h;
        s.spacing.indent = indent;
        s.spacing.menu_margin = egui::Margin::same(4);
    });
}

/// Gris secundario del tema vigente (para notas y etiquetas débiles).
pub fn weak_text(ui: &egui::Ui) -> Color32 {
    ui.visuals().weak_text_color()
}

/// Gris de líneas/bordes del tema vigente.
pub fn line_color(ui: &egui::Ui) -> Color32 {
    ui.visuals().widgets.noninteractive.bg_stroke.color
}

/// Borde fuerte (banners, tarjetas destacadas).
pub fn strong_line(ui: &egui::Ui) -> Color32 {
    ui.visuals().widgets.hovered.bg_stroke.color
}
