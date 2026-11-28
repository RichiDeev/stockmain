//! Piezas visuales reutilizables.

use eframe::egui::{self, RichText, Ui};

use crate::i18n::Lang;

/// Título de sección con línea inferior.
pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).strong().size(16.0));
    ui.separator();
}

/// Texto secundario (gris atenuado).
pub fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(super::theme::weak_text(ui)));
}

/// Fila de formulario: etiqueta + campo de texto. Devuelve `true` si cambió.
pub fn text_row(ui: &mut Ui, label: &str, value: &mut String, max_chars: usize) -> bool {
    ui.label(label);
    let resp = ui.add(
        egui::TextEdit::singleline(value)
            .char_limit(max_chars)
            .desired_width(320.0),
    );
    ui.end_row();
    resp.changed()
}

/// Fila de formulario: etiqueta + selector desplegable de opciones fijas.
pub fn combo_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    lang: Lang,
    id: &str,
    label: &str,
    value: &mut T,
    options: &[T],
    name: impl Fn(T) -> crate::i18n::Key,
) -> bool {
    let before = *value;
    ui.label(label);
    egui::ComboBox::from_id_salt(id)
        .selected_text(lang.t(name(*value)))
        .width(220.0)
        .show_ui(ui, |ui| {
            for &opt in options {
                ui.selectable_value(value, opt, lang.t(name(opt)));
            }
        });
    ui.end_row();
    *value != before
}

/// Fila de formulario: etiqueta + `DragValue` entero acotado.
pub fn int_row(ui: &mut Ui, label: &str, value: &mut u8, min: u8, max: u8) -> bool {
    ui.label(label);
    let changed = ui
        .add(egui::DragValue::new(value).range(min..=max))
        .changed();
    ui.end_row();
    changed
}
