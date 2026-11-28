// src/ui/home.rs
//! Dashboard: acceso directo a los apartados del negocio y a la configuración.

use eframe::egui::{self, Align2, FontId, Sense, Stroke, Ui, Vec2};

use crate::domain::settings::Density;
use crate::i18n::{Key, Lang};
use crate::ui::icons::{self, Icon};
use crate::ui::{Route, Section, theme, widgets};

const GAP: f32 = 12.0;
const MIN_CARD_WIDTH: f32 = 220.0;

/// Cantidades que se muestran en las tarjetas.
pub struct Summary {
    pub stock_items: usize,
    pub products: usize,
    pub orders: usize,
    /// Ganancia neta del mes ya formateada con la moneda del usuario.
    pub month_net: String,
    pub suppliers: usize,
    pub scenarios: usize,
}

/// Muestra el dashboard y devuelve la pantalla elegida, si se hizo clic en una tarjeta.
pub fn show(ui: &mut Ui, lang: Lang, density: Density, summary: &Summary) -> Option<Route> {
    widgets::section_title(ui, lang.t(Key::HomeTitle));
    widgets::note(ui, lang.t(Key::HomeSubtitle));
    ui.add_space(12.0);

    let mut chosen = None;
    let height = match density {
        Density::Compact => 84.0,
        Density::Spacious => 112.0,
    };

    // Configuración vive en el menú lateral (abajo a la izquierda): no se duplica acá.
    let items: Vec<(Route, Icon, Key, Key, Option<String>)> = Section::ALL
        .iter()
        .map(|&s| {
            let badge = match s {
                Section::Stock => {
                    Some(lang.tf(Key::HomeCountStock, &[&summary.stock_items.to_string()]))
                }
                Section::Products => {
                    Some(lang.tf(Key::HomeCountProducts, &[&summary.products.to_string()]))
                }
                Section::Orders => {
                    Some(lang.tf(Key::HomeCountOrders, &[&summary.orders.to_string()]))
                }
                Section::Finance => Some(lang.tf(Key::HomeFinanceMonth, &[&summary.month_net])),
                Section::Suppliers => {
                    Some(lang.tf(Key::HomeCountSuppliers, &[&summary.suppliers.to_string()]))
                }
                Section::Calculator => {
                    Some(lang.tf(Key::HomeCountScenarios, &[&summary.scenarios.to_string()]))
                }
            };
            (
                Route::Section(s),
                s.icon(),
                s.title(),
                s.description(),
                badge,
            )
        })
        .collect();

    let avail = ui.available_width();
    let cols = (((avail + GAP) / (MIN_CARD_WIDTH + GAP)).floor() as usize).clamp(1, 3);
    let width = ((avail - GAP * (cols as f32 - 1.0)) / cols as f32).max(120.0);

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for row in items.chunks(cols) {
            ui.horizontal(|ui| {
                for (route, icon, title, desc, badge) in row {
                    let size = Vec2::new(width, height);
                    if card(ui, lang, size, *icon, *title, *desc, badge.as_deref()) {
                        chosen = Some(*route);
                    }
                }
            });
        }
    });
    chosen
}

fn card(
    ui: &mut Ui,
    lang: Lang,
    size: Vec2,
    icon: Icon,
    title: Key,
    desc: Key,
    badge: Option<&str>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let visuals = ui.visuals();
    let (fill, stroke) = if resp.is_pointer_button_down_on() {
        (
            visuals.widgets.active.bg_fill,
            visuals.widgets.active.bg_stroke,
        )
    } else if resp.hovered() || resp.has_focus() {
        (
            visuals.widgets.hovered.bg_fill,
            Stroke::new(2.0, theme::strong_line(ui)),
        )
    } else {
        (
            visuals.extreme_bg_color,
            Stroke::new(1.0, theme::line_color(ui)),
        )
    };
    let text_color = visuals.widgets.inactive.fg_stroke.color;
    let weak = visuals.weak_text_color();

    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, fill);
    p.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);

    let pad = 14.0;
    let galley = p.layout(
        lang.t(desc).to_owned(),
        FontId::proportional(13.0),
        weak,
        rect.width() - pad * 2.0,
    );
    let icon_size = 22.0;
    icons::paint(
        ui,
        icon,
        egui::Rect::from_min_size(rect.left_top() + Vec2::splat(pad), Vec2::splat(icon_size)),
        text_color,
    );
    p.text(
        rect.left_top() + Vec2::new(pad + icon_size + 10.0, pad),
        Align2::LEFT_TOP,
        lang.t(title),
        FontId::proportional(18.0),
        text_color,
    );
    if let Some(text) = badge {
        p.text(
            rect.right_top() + Vec2::new(-pad, pad + 2.0),
            Align2::RIGHT_TOP,
            text,
            FontId::proportional(13.0),
            weak,
        );
    }
    p.galley(
        rect.left_bottom() + Vec2::new(pad, -pad - galley.size().y),
        galley,
        weak,
    );

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
