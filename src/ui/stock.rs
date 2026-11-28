// src/ui/stock.rs
//! Módulo Stock: alta, edición, eliminación y búsqueda rápida de elementos.

use eframe::egui::{
    self, Button, Frame, Key as EKey, Margin, RichText, Stroke, TextEdit, Ui, Vec2,
};

use crate::domain::finance::FinanceEntry;
use crate::domain::format::{format_money, format_quantity};
use crate::domain::orders;
use crate::domain::replenish::{self, DraftError as RepError, ReplenishDraft};
use crate::domain::settings::Density;
use crate::domain::stock::{self, DESCRIPTION_MAX, DraftError, NAME_MAX, StockDraft};
use crate::domain::{Settings, StockItem, ViewMode};
use crate::i18n::{Key, Lang};
use crate::storage::ImageError;
use crate::ui::icons::{self, Icon};
use crate::ui::images::{self, Media};
use crate::ui::{theme, widgets};

struct FormState {
    draft: StockDraft,
    /// Número original del elemento que se edita (`None` = alta).
    editing: Option<u32>,
    errors: Vec<DraftError>,
    focus_name: bool,
    image_error: Option<ImageError>,
}

struct RepState {
    draft: ReplenishDraft,
    errors: Vec<RepError>,
}

fn rep_error_key(e: RepError) -> Key {
    match e {
        RepError::Item => Key::ErrRepItem,
        RepError::Quantity => Key::ErrRepQty,
        RepError::UnitPrice => Key::ErrRepPrice,
        RepError::Expense => Key::ErrRepExpense,
        RepError::Date => Key::ErrFinDate,
    }
}

enum FormAction {
    None,
    Save,
    Cancel,
}

#[derive(Default)]
pub struct StockView {
    search: String,
    form: Option<FormState>,
    replenish: Option<RepState>,
    pending_delete: Option<u32>,
}

fn error_key(e: DraftError) -> Key {
    match e {
        DraftError::Number => Key::ErrNumber,
        DraftError::NumberTaken => Key::ErrNumberTaken,
        DraftError::Name => Key::ErrName,
        DraftError::Quantity => Key::ErrQuantity,
        DraftError::Price => Key::ErrPrice,
        DraftError::MinStock => Key::ErrMinStock,
    }
}

impl StockView {
    /// Dibuja el módulo. Devuelve `true` si los datos cambiaron (hay que guardar).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        media: &mut Media,
        mode: &mut ViewMode,
        items: &mut Vec<StockItem>,
        finance_entries: &mut Vec<FinanceEntry>,
    ) -> bool {
        let mut changed = false;
        let nf = &settings.number_format;

        widgets::section_title(ui, lang.t(Key::SecStock));

        // --- Barra de herramientas: búsqueda + alta
        let mut open_new = false;
        let mut open_replenish = false;
        let mut mode_changed = false;
        ui.horizontal(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            ui.add(icons::image(Icon::Search, tint, 16.0));
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(lang.t(Key::StockSearchHint))
                    .desired_width(300.0),
            );
            if !self.search.is_empty()
                && icons::button(ui, Icon::Close, lang.t(Key::StockClearSearch)).clicked()
            {
                self.search.clear();
            }
            ui.add_space(12.0);
            mode_changed = images::view_selector(ui, lang, mode);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tint = ui.visuals().widgets.inactive.fg_stroke.color;
                let btn = Button::image_and_text(
                    icons::image(Icon::Plus, tint, 16.0),
                    lang.t(Key::StockNew),
                );
                if ui.add(btn).clicked() {
                    open_new = true;
                }
                let btn = Button::image_and_text(
                    icons::image(Icon::Plus, tint, 16.0),
                    lang.t(Key::StockReplenish),
                );
                if ui.add(btn).clicked() {
                    open_replenish = true;
                }
            });
        });
        changed |= mode_changed;
        if open_replenish {
            self.pending_delete = None;
            self.form = None;
            self.replenish = Some(RepState {
                draft: ReplenishDraft::blank(&orders::iso_date(chrono::Local::now().date_naive())),
                errors: Vec::new(),
            });
        }
        if open_new {
            self.replenish = None;
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: StockDraft::blank(items),
                editing: None,
                errors: Vec::new(),
                focus_name: true,
                image_error: None,
            });
        }
        ui.add_space(6.0);

        // --- Reposición de stock
        if let Some(mut rep) = self.replenish.take() {
            match replenish_ui(ui, lang, settings, items, &mut rep) {
                FormAction::None => self.replenish = Some(rep),
                FormAction::Cancel => {}
                FormAction::Save => match rep.draft.build(items, nf) {
                    Ok(r) => {
                        let name = items
                            .iter()
                            .find(|i| i.number == r.item_number)
                            .map(|i| i.name.clone())
                            .unwrap_or_default();
                        let text = lang.tf(
                            Key::RepDescription,
                            &[&name, &format_quantity(r.quantity, nf)],
                        );
                        replenish::apply(items, finance_entries, &r, text);
                        changed = true;
                    }
                    Err(errors) => {
                        rep.errors = errors;
                        self.replenish = Some(rep);
                    }
                },
            }
            ui.add_space(6.0);
        }

        // --- Formulario de alta / edición
        if let Some(mut form) = self.form.take() {
            let action = form_ui(ui, lang, &mut form, &settings.currency.symbol, media);
            match action {
                FormAction::None => self.form = Some(form),
                FormAction::Cancel => {}
                FormAction::Save => match form.draft.build(items, form.editing, nf) {
                    Ok(item) => {
                        stock::upsert(items, form.editing, item);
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
        if let Some(number) = self.pending_delete {
            let label = items
                .iter()
                .find(|i| i.number == number)
                .map(|i| format!("«{}» (#{})", i.name, i.number));
            match label {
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
                                    lang.tf(Key::StockDeleteConfirm, &[&label])
                                ))
                                .strong(),
                            );
                            ui.horizontal(|ui| {
                                confirm = ui.button(lang.t(Key::BtnDelete)).clicked();
                                cancel = ui.button(lang.t(Key::BtnCancel)).clicked();
                            });
                        });
                    if confirm {
                        if stock::remove(items, number) {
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
        let visible: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, it)| stock::matches(it, &self.search))
            .map(|(i, _)| i)
            .collect();

        if items.is_empty() {
            widgets::note(ui, lang.t(Key::StockEmpty));
            return changed;
        }
        widgets::note(
            ui,
            &lang.tf(
                Key::StockCount,
                &[&visible.len().to_string(), &items.len().to_string()],
            ),
        );
        if visible.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::StockNoResults));
            return changed;
        }

        let cols = &settings.columns;
        let mut edit_req: Option<usize> = None;
        let mut delete_req: Option<u32> = None;

        match *mode {
            ViewMode::Detail => {
                egui::ScrollArea::both()
                    .id_salt("stock_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("stock_grid")
                            .striped(true)
                            .min_col_width(60.0)
                            .show(ui, |ui| {
                                let right = egui::Layout::right_to_left(egui::Align::Center);
                                let head = |ui: &mut Ui, k: Key| {
                                    ui.strong(lang.t(k));
                                };
                                let head_r = |ui: &mut Ui, k: Key| {
                                    ui.with_layout(right, |ui| {
                                        ui.strong(lang.t(k));
                                    });
                                };

                                head(ui, Key::ImgColPhoto);
                                if cols.code {
                                    head_r(ui, Key::StockColNumber);
                                }
                                head(ui, Key::StockColName);
                                head(ui, Key::StockColDescription);
                                head_r(ui, Key::StockColQuantity);
                                if cols.unit_cost {
                                    head_r(ui, Key::StockColPrice);
                                }
                                if cols.min_stock {
                                    head_r(ui, Key::StockColMin);
                                }
                                head(ui, Key::StockColActions);
                                ui.end_row();

                                for &idx in &visible {
                                    let it = &items[idx];
                                    let num = |ui: &mut Ui, text: String| {
                                        ui.with_layout(right, |ui| {
                                            ui.label(text);
                                        });
                                    };
                                    media.show(ui, &it.image, Vec2::splat(thumb_side(settings)));
                                    if cols.code {
                                        num(ui, it.number.to_string());
                                    }
                                    truncated(ui, &it.name, 180.0);
                                    truncated(ui, &it.description, 220.0);
                                    num(ui, format_quantity(it.quantity, nf));
                                    if cols.unit_cost {
                                        num(
                                            ui,
                                            format_money(it.unit_price, &settings.currency, nf),
                                        );
                                    }
                                    if cols.min_stock {
                                        num(ui, format_quantity(it.min_stock, nf));
                                    }
                                    ui.horizontal(|ui| {
                                        if icons::button(ui, Icon::Edit, lang.t(Key::BtnEdit))
                                            .clicked()
                                        {
                                            edit_req = Some(idx);
                                        }
                                        if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete))
                                            .clicked()
                                        {
                                            delete_req = Some(it.number);
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
            }
            ViewMode::Tiles => {
                let photo_h = match settings.density {
                    Density::Compact => 110.0,
                    Density::Spacious => 150.0,
                };
                egui::ScrollArea::vertical()
                    .id_salt("stock_tiles_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        images::tile_grid(ui, visible.len(), |ui, pos, inner| {
                            let idx = visible[pos];
                            let it = &items[idx];
                            media.show(ui, &it.image, Vec2::new(inner, photo_h));
                            ui.add_space(4.0);
                            let title = if cols.code {
                                format!("#{} {}", it.number, it.name)
                            } else {
                                it.name.clone()
                            };
                            line(ui, RichText::new(title).strong(), &it.name);
                            if !it.description.is_empty() {
                                line(
                                    ui,
                                    RichText::new(&it.description).color(theme::weak_text(ui)),
                                    &it.description,
                                );
                            }
                            let q = format!(
                                "{}: {}",
                                lang.t(Key::StockColQuantity),
                                format_quantity(it.quantity, nf)
                            );
                            line(ui, RichText::new(&q), &q);
                            if cols.unit_cost {
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::StockColPrice),
                                    format_money(it.unit_price, &settings.currency, nf)
                                );
                                line(ui, RichText::new(&t), &t);
                            }
                            if cols.min_stock {
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::StockColMin),
                                    format_quantity(it.min_stock, nf)
                                );
                                line(ui, RichText::new(&t), &t);
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if icons::button(ui, Icon::Edit, lang.t(Key::BtnEdit)).clicked() {
                                    edit_req = Some(idx);
                                }
                                if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete)).clicked()
                                {
                                    delete_req = Some(it.number);
                                }
                            });
                        });
                    });
            }
        }

        if let Some(idx) = edit_req {
            let it = &items[idx];
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: StockDraft::from_item(it, nf),
                editing: Some(it.number),
                errors: Vec::new(),
                focus_name: true,
                image_error: None,
            });
        }
        if let Some(n) = delete_req {
            self.form = None;
            self.pending_delete = Some(n);
        }
        changed
    }
}

/// Lado de la miniatura en la vista Detalle según la densidad.
fn thumb_side(settings: &Settings) -> f32 {
    match settings.density {
        Density::Compact => 26.0,
        Density::Spacious => 36.0,
    }
}

/// Línea de una sola fila dentro de una tarjeta, con el texto completo en el tooltip.
fn line(ui: &mut Ui, text: RichText, full: &str) {
    ui.add(egui::Label::new(text).truncate())
        .on_hover_text(full);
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

fn field(
    ui: &mut Ui,
    label: &str,
    text: &mut String,
    width: f32,
    limit: usize,
    focus: bool,
) -> bool {
    ui.label(label);
    let resp = ui.add(
        TextEdit::singleline(text)
            .desired_width(width)
            .char_limit(limit),
    );
    if focus {
        resp.request_focus();
    }
    ui.end_row();
    resp.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter))
}

fn form_ui(
    ui: &mut Ui,
    lang: Lang,
    f: &mut FormState,
    symbol: &str,
    media: &mut Media,
) -> FormAction {
    let mut action = FormAction::None;
    let focus_name = std::mem::take(&mut f.focus_name);

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if f.editing.is_some() {
                Key::StockFormEdit
            } else {
                Key::StockFormNew
            };
            ui.label(RichText::new(lang.t(title)).strong());
            ui.separator();

            let price_label = if symbol.is_empty() {
                lang.t(Key::StockColPrice).to_owned()
            } else {
                format!("{} ({symbol})", lang.t(Key::StockColPrice))
            };

            images::image_editor(ui, lang, media, &mut f.draft.image, &mut f.image_error);
            ui.add_space(6.0);

            let mut enter = false;
            egui::Grid::new("stock_form").num_columns(2).show(ui, |ui| {
                let d = &mut f.draft;
                enter |= field(
                    ui,
                    lang.t(Key::StockColNumber),
                    &mut d.number,
                    120.0,
                    10,
                    false,
                );
                enter |= field(
                    ui,
                    lang.t(Key::StockColName),
                    &mut d.name,
                    360.0,
                    NAME_MAX,
                    focus_name,
                );
                enter |= field(
                    ui,
                    lang.t(Key::StockColDescription),
                    &mut d.description,
                    360.0,
                    DESCRIPTION_MAX,
                    false,
                );
                enter |= field(
                    ui,
                    lang.t(Key::StockColQuantity),
                    &mut d.quantity,
                    140.0,
                    20,
                    false,
                );
                enter |= field(ui, &price_label, &mut d.unit_price, 140.0, 20, false);
                enter |= field(
                    ui,
                    lang.t(Key::StockColMin),
                    &mut d.min_stock,
                    140.0,
                    20,
                    false,
                );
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

/// Formulario «Reponer elemento»: buscar por número o nombre, sumar cantidad, actualizar el
/// precio unitario y registrar el gasto.
fn replenish_ui(
    ui: &mut Ui,
    lang: Lang,
    settings: &Settings,
    items: &[StockItem],
    f: &mut RepState,
) -> FormAction {
    let mut action = FormAction::None;
    let nf = &settings.number_format;
    let cur = &settings.currency;

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(lang.t(Key::RepTitle)).strong());
            ui.separator();

            let chosen = items.iter().find(|i| i.number == f.draft.item_number);
            match chosen {
                None => {
                    ui.label(lang.t(Key::RepPick));
                    let r = ui.add(
                        TextEdit::singleline(&mut f.draft.filter)
                            .hint_text(lang.t(Key::RepSearchHint))
                            .desired_width(320.0),
                    );
                    if f.draft.item_number == 0 && f.draft.filter.is_empty() {
                        r.request_focus();
                    }
                    let matching: Vec<&StockItem> = items
                        .iter()
                        .filter(|i| {
                            stock::matches(i, &f.draft.filter)
                                || i.number.to_string() == f.draft.filter.trim()
                        })
                        .collect();
                    if matching.is_empty() {
                        widgets::note(ui, lang.t(Key::RepNoMatches));
                    }
                    let mut pick: Option<&StockItem> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("rep_pick_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for it in matching.iter().take(50) {
                                let text = format!(
                                    "#{} {} — {}",
                                    it.number,
                                    it.name,
                                    format_quantity(it.quantity, nf)
                                );
                                if ui.selectable_label(false, text).clicked() {
                                    pick = Some(it);
                                }
                            }
                        });
                    if let Some(it) = pick {
                        f.draft.pick(it, nf);
                        f.draft.filter.clear();
                    }
                }
                Some(it) => {
                    ui.label(RichText::new(format!("#{} {}", it.number, it.name)).strong());
                    ui.label(lang.tf(Key::RepCurrentQty, &[&format_quantity(it.quantity, nf)]));
                    if ui.button(lang.t(Key::RepChange)).clicked() {
                        f.draft.clear_item();
                    }
                    ui.add_space(4.0);
                    let money_label = |k: Key| {
                        if cur.symbol.is_empty() {
                            lang.t(k).to_owned()
                        } else {
                            format!("{} ({})", lang.t(k), cur.symbol)
                        }
                    };
                    let mut enter = false;
                    egui::Grid::new("rep_form").num_columns(2).show(ui, |ui| {
                        let d = &mut f.draft;
                        ui.label(lang.t(Key::RepAddQty));
                        let r = ui.add(
                            TextEdit::singleline(&mut d.quantity)
                                .desired_width(140.0)
                                .char_limit(20),
                        );
                        if r.changed() {
                            d.sync(nf);
                        }
                        enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                        ui.end_row();

                        ui.label(money_label(Key::RepUnitPrice));
                        let r = ui.add(
                            TextEdit::singleline(&mut d.unit_price)
                                .desired_width(140.0)
                                .char_limit(20),
                        );
                        if r.changed() {
                            d.sync(nf);
                        }
                        enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                        ui.end_row();

                        ui.label(money_label(Key::RepExpense));
                        let r = ui.add(
                            TextEdit::singleline(&mut d.expense)
                                .desired_width(140.0)
                                .char_limit(20),
                        );
                        if r.changed() {
                            d.expense_manual = !d.expense.trim().is_empty();
                            d.sync(nf);
                        }
                        enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                        ui.end_row();

                        ui.label(lang.t(Key::RepDate));
                        let r = ui.add(
                            TextEdit::singleline(&mut d.date)
                                .hint_text(lang.t(Key::FinDayHint))
                                .desired_width(120.0)
                                .char_limit(10),
                        );
                        enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                        ui.end_row();
                    });
                    widgets::note(ui, lang.t(Key::RepExpenseHint));
                    if enter {
                        action = FormAction::Save;
                    }
                }
            }

            for e in &f.errors {
                ui.label(RichText::new(format!("[!] {}", lang.t(rep_error_key(*e)))).strong());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if chosen.is_some() && ui.button(lang.t(Key::RepConfirm)).clicked() {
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
