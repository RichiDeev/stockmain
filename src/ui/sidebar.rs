// src/ui/sidebar.rs
//! Menú lateral plegable. Cada ítem es una zona clickeable de ancho completo.
//!
//! * En `Inicio` (expandido) sólo se ve `Inicio` y `Configuración`: los módulos ya están
//!   en el dashboard y no se duplican.
//! * Dentro de un módulo o de Configuración se listan todos los módulos.
//! * Plegado muestra siempre todos los ítems como iconos (con tooltip).
//! * `Configuración` queda abajo a la izquierda.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Margin, Panel, RichText, Sense, Ui, Vec2,
};

use crate::domain::settings::Density;
use crate::i18n::{Key, Lang};
use crate::ui::icons::{self, Icon};
use crate::ui::{Route, Section};

const WIDTH_EXPANDED: f32 = 228.0;
const WIDTH_COLLAPSED: f32 = 56.0;
const PAD: f32 = 8.0;

#[derive(Default)]
pub struct Sidebar {
    pub collapsed: bool,
}

impl Sidebar {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        route: Route,
        density: Density,
    ) -> Option<Route> {
        let mut next = None;
        let collapsed = self.collapsed;
        let width = if collapsed {
            WIDTH_COLLAPSED
        } else {
            WIDTH_EXPANDED
        };
        let item_h = match density {
            Density::Compact => 30.0,
            Density::Spacious => 38.0,
        };
        let show_modules = collapsed || route != Route::Home;

        Panel::left("nav")
            .resizable(false)
            .exact_size(width)
            .frame(
                Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(Margin::same(PAD as i8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                // Cabecera: nombre + botón de plegado.
                let (tip, icon) = if collapsed {
                    (lang.t(Key::SidebarExpand), Icon::PanelOpen)
                } else {
                    (lang.t(Key::SidebarCollapse), Icon::PanelClose)
                };
                if collapsed {
                    ui.vertical_centered(|ui| {
                        if icons::button(ui, icon, tip).clicked() {
                            self.collapsed = !self.collapsed;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang.t(Key::AppName)).size(20.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, icon, tip).clicked() {
                                self.collapsed = !self.collapsed;
                            }
                        });
                    });
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                if nav_item(
                    ui,
                    Icon::Home,
                    lang.t(Key::NavHome),
                    route == Route::Home,
                    collapsed,
                    item_h,
                )
                .clicked()
                {
                    next = Some(Route::Home);
                }

                if show_modules {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    for sec in Section::ALL {
                        let selected = route == Route::Section(sec);
                        if nav_item(
                            ui,
                            sec.icon(),
                            lang.t(sec.title()),
                            selected,
                            collapsed,
                            item_h,
                        )
                        .clicked()
                        {
                            next = Some(Route::Section(sec));
                        }
                    }
                }

                // Configuración abajo.
                let reserved = item_h + 12.0;
                ui.add_space((ui.available_height() - reserved).max(0.0));
                ui.separator();
                if nav_item(
                    ui,
                    Icon::Settings,
                    lang.t(Key::NavSettings),
                    route == Route::Settings,
                    collapsed,
                    item_h,
                )
                .clicked()
                {
                    next = Some(Route::Settings);
                }
            });
        next
    }
}

/// Ítem de menú: toda la fila (ancho disponible) es clickeable.
fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    collapsed: bool,
    height: f32,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let v = ui.visuals();
    let (fill, fg) = if selected {
        (v.selection.bg_fill, v.selection.stroke.color)
    } else if resp.is_pointer_button_down_on() {
        (v.widgets.active.bg_fill, v.widgets.active.fg_stroke.color)
    } else if resp.hovered() || resp.has_focus() {
        (v.widgets.hovered.bg_fill, v.widgets.hovered.fg_stroke.color)
    } else {
        (Color32::TRANSPARENT, v.widgets.inactive.fg_stroke.color)
    };

    ui.painter().rect_filled(rect, 0.0, fill);

    let icon_size = 18.0;
    let icon_x = if collapsed {
        rect.center().x - icon_size / 2.0
    } else {
        rect.left() + 12.0
    };
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(icon_x, rect.center().y - icon_size / 2.0),
        Vec2::splat(icon_size),
    );
    icons::paint(ui, icon, icon_rect, fg);

    if !collapsed {
        ui.painter().text(
            egui::pos2(icon_rect.right() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.0),
            fg,
        );
    }

    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed {
        resp.on_hover_text(label)
    } else {
        resp
    }
}
