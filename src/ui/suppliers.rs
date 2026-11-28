//! Módulo Proveedores: alta, edición, eliminación y búsqueda de proveedores con nombre,
//! link de página, descripción corta y teléfono o correo.

use eframe::egui::{
    self, Button, CursorIcon, Frame, Key as EKey, Margin, OpenUrl, Response, RichText, Sense,
    Stroke, TextEdit, Ui,
};

use crate::domain::Settings;
use crate::domain::suppliers::{
    self, CONTACT_MAX, DESCRIPTION_MAX, DraftError, NAME_MAX, Supplier, SupplierDraft, URL_MAX,
};
use crate::i18n::{Key, Lang};
use crate::ui::icons::{self, Icon};
use crate::ui::{theme, widgets};

struct FormState {
    draft: SupplierDraft,
    /// Id del proveedor que se edita (`None` = alta).
    editing: Option<u32>,
    errors: Vec<DraftError>,
    focus_name: bool,
}

enum FormAction {
    None,
    Save,
    Cancel,
}

#[derive(Default)]
pub struct SuppliersView {
    search: String,
    form: Option<FormState>,
    pending_delete: Option<u32>,
}

fn error_key(e: DraftError) -> Key {
    match e {
        DraftError::Name => Key::ErrSupName,
        DraftError::Url => Key::ErrSupUrl,
    }
}

/// Texto de una sola línea, recortado con "…" y completo en el tooltip.
fn truncated(ui: &mut Ui, text: &str, max_width: f32) {
    let resp = ui
        .scope(|ui| {
            ui.set_max_width(max_width);
            ui.add(egui::Label::new(text).truncate());
        })
        .response;
    if !text.is_empty() {
        resp.on_hover_text(text);
    }
}

/// Link clickeable: abre la página en el navegador (sólo http/https).
fn link(ui: &mut Ui, lang: Lang, url: &str, max_width: f32) {
    if url.is_empty() {
        ui.label("");
        return;
    }
    match suppliers::normalized_url(url) {
        Some(full) => {
            let resp = ui
                .scope(|ui| {
                    ui.set_max_width(max_width);
                    ui.add(
                        egui::Label::new(RichText::new(url).underline())
                            .truncate()
                            .sense(Sense::click()),
                    )
                })
                .inner
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("{}\n{full}", lang.t(Key::SupOpenLink)));
            if resp.clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(full));
            }
        }
        None => truncated(ui, url, max_width),
    }
}

impl SuppliersView {
    /// Dibuja el módulo. Devuelve `true` si los datos cambiaron (hay que guardar).
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        _settings: &Settings,
        items: &mut Vec<Supplier>,
    ) -> bool {
        let mut changed = false;

        widgets::section_title(ui, lang.t(Key::SecSuppliers));

        // --- Barra de herramientas
        let mut open_new = false;
        ui.horizontal(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            ui.add(icons::image(Icon::Search, tint, 16.0));
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(lang.t(Key::SupSearchHint))
                    .desired_width(300.0),
            );
            if !self.search.is_empty()
                && icons::button(ui, Icon::Close, lang.t(Key::StockClearSearch)).clicked()
            {
                self.search.clear();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tint = ui.visuals().widgets.inactive.fg_stroke.color;
                let btn = Button::image_and_text(
                    icons::image(Icon::Plus, tint, 16.0),
                    lang.t(Key::SupNew),
                );
                if ui.add(btn).clicked() {
                    open_new = true;
                }
            });
        });
        if open_new {
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: SupplierDraft::default(),
                editing: None,
                errors: Vec::new(),
                focus_name: true,
            });
        }
        ui.add_space(6.0);

        // --- Formulario de alta / edición
        if let Some(mut form) = self.form.take() {
            match form_ui(ui, lang, &mut form) {
                FormAction::None => self.form = Some(form),
                FormAction::Cancel => {}
                FormAction::Save => match form.draft.build() {
                    Ok(item) => {
                        suppliers::upsert(items, form.editing, item);
                        changed = true;
                    }
                    Err(errors) => {
                        form.errors = errors;
                        self.form = Some(form);
                    }
                },
            }
            ui.add_space(6.0);
        }

        // --- Confirmación de eliminación
        if let Some(id) = self.pending_delete {
            match items
                .iter()
                .find(|s| s.id == id)
                .map(|s| format!("«{}»", s.name))
            {
                None => self.pending_delete = None,
                Some(label) => {
                    let mut confirm = false;
                    let mut cancel = false;
                    Frame::new()
                        .stroke(Stroke::new(2.0, theme::strong_line(ui)))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "[!] {}",
                                    lang.tf(Key::SupDeleteConfirm, &[&label])
                                ))
                                .strong(),
                            );
                            ui.horizontal(|ui| {
                                confirm = ui.button(lang.t(Key::BtnDelete)).clicked();
                                cancel = ui.button(lang.t(Key::BtnCancel)).clicked();
                            });
                        });
                    if confirm {
                        if suppliers::remove(items, id) {
                            changed = true;
                        }
                        self.pending_delete = None;
                    } else if cancel {
                        self.pending_delete = None;
                    }
                    ui.add_space(6.0);
                }
            }
        }

        // --- Listado
        if items.is_empty() {
            widgets::note(ui, lang.t(Key::SupEmpty));
            return changed;
        }
        let mut visible: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, s)| suppliers::matches(s, &self.search))
            .map(|(i, _)| i)
            .collect();
        visible.sort_by_key(|&i| crate::domain::stock::fold(&items[i].name));
        widgets::note(
            ui,
            &lang.tf(
                Key::SupCount,
                &[&visible.len().to_string(), &items.len().to_string()],
            ),
        );
        if visible.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::SupNoResults));
            return changed;
        }

        let mut edit_req: Option<usize> = None;
        let mut delete_req: Option<u32> = None;
        egui::ScrollArea::both()
            .id_salt("suppliers_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("suppliers_grid")
                    .striped(true)
                    .min_col_width(60.0)
                    .show(ui, |ui| {
                        ui.strong(lang.t(Key::SupColName));
                        ui.strong(lang.t(Key::SupColLink));
                        ui.strong(lang.t(Key::SupColDescription));
                        ui.strong(lang.t(Key::SupColContact));
                        ui.strong(lang.t(Key::StockColActions));
                        ui.end_row();

                        for &idx in &visible {
                            let s = &items[idx];
                            truncated(ui, &s.name, 200.0);
                            link(ui, lang, &s.url, 220.0);
                            truncated(ui, &s.description, 260.0);
                            truncated(ui, &s.contact, 200.0);
                            ui.horizontal(|ui| {
                                if icons::button(ui, Icon::Edit, lang.t(Key::BtnEdit)).clicked() {
                                    edit_req = Some(idx);
                                }
                                if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete)).clicked()
                                {
                                    delete_req = Some(s.id);
                                }
                            });
                            ui.end_row();
                        }
                    });
            });

        if let Some(idx) = edit_req {
            let s = &items[idx];
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: SupplierDraft::from_supplier(s),
                editing: Some(s.id),
                errors: Vec::new(),
                focus_name: true,
            });
        }
        if let Some(id) = delete_req {
            self.form = None;
            self.pending_delete = Some(id);
        }
        changed
    }
}

fn field(ui: &mut Ui, text: &mut String, width: f32, limit: usize, hint: &str) -> Response {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width)
            .char_limit(limit),
    )
}

fn form_ui(ui: &mut Ui, lang: Lang, f: &mut FormState) -> FormAction {
    let mut action = FormAction::None;
    let focus_name = std::mem::take(&mut f.focus_name);

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if f.editing.is_some() {
                Key::SupFormEdit
            } else {
                Key::SupFormNew
            };
            ui.label(RichText::new(lang.t(title)).strong());
            ui.separator();

            let mut enter = false;
            egui::Grid::new("supplier_form")
                .num_columns(2)
                .show(ui, |ui| {
                    let d = &mut f.draft;
                    let submitted = |ui: &Ui, r: &Response| {
                        r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter))
                    };

                    ui.label(lang.t(Key::SupColName));
                    let r = field(ui, &mut d.name, 360.0, NAME_MAX, "");
                    if focus_name {
                        r.request_focus();
                    }
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::SupColLink));
                    let r = field(ui, &mut d.url, 360.0, URL_MAX, lang.t(Key::SupUrlHint));
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::SupColDescription));
                    let r = field(ui, &mut d.description, 360.0, DESCRIPTION_MAX, "");
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::SupColContact));
                    let r = field(ui, &mut d.contact, 360.0, CONTACT_MAX, "");
                    enter |= submitted(ui, &r);
                    ui.end_row();
                });

            for e in &f.errors {
                ui.label(RichText::new(format!("[!] {}", lang.t(error_key(*e)))).strong());
            }

            ui.horizontal(|ui| {
                if ui.button(lang.t(Key::BtnSave)).clicked() || enter {
                    action = FormAction::Save;
                }
                if ui.button(lang.t(Key::BtnCancel)).clicked() {
                    action = FormAction::Cancel;
                }
            });
            if ui.input(|i| i.key_pressed(EKey::Escape)) {
                action = FormAction::Cancel;
            }
        });
    action
}
