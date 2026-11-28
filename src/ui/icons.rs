// src/ui/icons.rs
//! Iconos SVG minimalistas estilo Lucide (trazo 1.75), tintados con el color del tema.
//! Los SVG se dibujan en blanco y se tiñen con `Image::tint`.

use eframe::egui::{Color32, CursorIcon, Image, Rect, Response, Sense, Ui, Vec2};

macro_rules! svg {
    ($body:expr) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        )
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Stock,
    Products,
    Finance,
    Orders,
    Calculator,
    Suppliers,
    Settings,
    PanelClose,
    PanelOpen,
    Plus,
    Edit,
    Trash,
    Search,
    Close,
}

impl Icon {
    fn uri(self) -> &'static str {
        match self {
            Icon::Home => "bytes://stockmain/icon-home.svg",
            Icon::Stock => "bytes://stockmain/icon-stock.svg",
            Icon::Products => "bytes://stockmain/icon-products.svg",
            Icon::Finance => "bytes://stockmain/icon-finance.svg",
            Icon::Orders => "bytes://stockmain/icon-orders.svg",
            Icon::Calculator => "bytes://stockmain/icon-calculator.svg",
            Icon::Suppliers => "bytes://stockmain/icon-suppliers.svg",
            Icon::Settings => "bytes://stockmain/icon-settings.svg",
            Icon::PanelClose => "bytes://stockmain/icon-panel-close.svg",
            Icon::PanelOpen => "bytes://stockmain/icon-panel-open.svg",
            Icon::Plus => "bytes://stockmain/icon-plus.svg",
            Icon::Edit => "bytes://stockmain/icon-edit.svg",
            Icon::Trash => "bytes://stockmain/icon-trash.svg",
            Icon::Search => "bytes://stockmain/icon-search.svg",
            Icon::Close => "bytes://stockmain/icon-close.svg",
        }
    }

    fn svg(self) -> &'static str {
        match self {
            Icon::Home => svg!(
                r#"<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M10 21v-6h4v6"/>"#
            ),
            Icon::Stock => svg!(
                r#"<path d="M21 8 12 3 3 8v8l9 5 9-5z"/><path d="m3 8 9 5 9-5"/><path d="M12 13v8"/>"#
            ),
            Icon::Products => svg!(
                r#"<path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4z"/><path d="M3 6h18"/><path d="M16 10a4 4 0 0 1-8 0"/>"#
            ),
            Icon::Finance => svg!(r#"<path d="m22 7-8.5 8.5-5-5L2 17"/><path d="M16 7h6v6"/>"#),
            Icon::Orders => svg!(
                r#"<rect x="8" y="2" width="8" height="4" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M12 11h4"/><path d="M12 16h4"/><path d="M8 11h.01"/><path d="M8 16h.01"/>"#
            ),
            Icon::Calculator => svg!(
                r#"<rect x="4" y="2" width="16" height="20" rx="2"/><path d="M8 6h8"/><path d="M8 10h.01"/><path d="M12 10h.01"/><path d="M16 10h.01"/><path d="M8 14h.01"/><path d="M12 14h.01"/><path d="M16 14h.01"/><path d="M8 18h.01"/><path d="M12 18h.01"/><path d="M16 18h.01"/>"#
            ),
            Icon::Suppliers => svg!(
                r#"<path d="M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2"/><path d="M15 18H9"/><path d="M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14"/><circle cx="17" cy="18" r="2"/><circle cx="7" cy="18" r="2"/>"#
            ),
            Icon::Settings => svg!(
                r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#
            ),
            Icon::PanelClose => svg!(
                r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/><path d="m16 15-3-3 3-3"/>"#
            ),
            Icon::PanelOpen => svg!(
                r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/><path d="m14 9 3 3-3 3"/>"#
            ),
            Icon::Plus => svg!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
            Icon::Edit => svg!(
                r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4Z"/>"#
            ),
            Icon::Trash => svg!(
                r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>"#
            ),
            Icon::Search => svg!(r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#),
            Icon::Close => svg!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
        }
    }
}

/// Imagen del icono, tintada con `tint` y de `size` x `size` píxeles lógicos.
pub fn image(icon: Icon, tint: Color32, size: f32) -> Image<'static> {
    Image::from_bytes(icon.uri(), icon.svg().as_bytes())
        .tint(tint)
        .fit_to_exact_size(Vec2::splat(size))
}

/// Dibuja el icono dentro de `rect`.
pub fn paint(ui: &Ui, icon: Icon, rect: Rect, tint: Color32) {
    image(icon, tint, rect.width().min(rect.height())).paint_at(ui, rect);
}

/// Botón cuadrado sólo con icono (fondo plano, resalta al pasar el mouse).
pub fn button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let side = ui.spacing().interact_size.y.max(24.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let v = ui.visuals();
    let (fill, fg) = if resp.is_pointer_button_down_on() {
        (v.widgets.active.bg_fill, v.widgets.active.fg_stroke.color)
    } else if resp.hovered() || resp.has_focus() {
        (v.widgets.hovered.bg_fill, v.widgets.hovered.fg_stroke.color)
    } else {
        (Color32::TRANSPARENT, v.widgets.inactive.fg_stroke.color)
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    paint(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
        fg,
    );
    resp.on_hover_text(tooltip)
        .on_hover_cursor(CursorIcon::PointingHand)
}
