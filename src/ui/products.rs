// src/ui/products.rs
//! Módulo Productos: alta, edición, eliminación y búsqueda; insumos tomados de Stock
//! con cantidad por unidad, costo automático, precio de venta y margen.

use eframe::egui::{
    self, Button, ComboBox, Frame, Key as EKey, Margin, Response, RichText, Stroke, TextEdit, Ui,
    Vec2,
};

use crate::domain::format::{format_money, format_number, format_quantity};
use crate::domain::products::{self, DraftError, PricingMode, Product, ProductDraft};
use crate::domain::settings::Density;
use crate::domain::stock::{self, DESCRIPTION_MAX, NAME_MAX, parse_amount};
use crate::domain::{Settings, StockItem, ViewMode};
use crate::i18n::{Key, Lang};
use crate::storage::ImageError;
use crate::ui::icons::{self, Icon};
use crate::ui::images::{self, Media};
use crate::ui::{theme, widgets};

struct FormState {
    draft: ProductDraft,
    /// Número original del producto que se edita (`None` = alta).
    editing: Option<u32>,
    errors: Vec<DraftError>,
    focus_name: bool,
    picker_filter: String,
    image_error: Option<ImageError>,
}

enum FormAction {
    None,
    Save,
    Cancel,
}

#[derive(Default)]
pub struct ProductsView {
    search: String,
    form: Option<FormState>,
    pending_delete: Option<u32>,
}

fn error_key(e: DraftError) -> Key {
    match e {
        DraftError::Number => Key::ErrProdNumber,
        DraftError::NumberTaken => Key::ErrProdNumberTaken,
        DraftError::Name => Key::ErrName,
        DraftError::Price => Key::ErrPrice,
        DraftError::Margin => Key::ErrMargin,
        DraftError::SupplyQuantity => Key::ErrSupplyQuantity,
        DraftError::SupplyMissing => Key::ErrSupplyMissing,
        DraftError::DiscountQuantity => Key::ErrProdDiscountQty,
        DraftError::DiscountPercent => Key::ErrProdDiscountPct,
        DraftError::DiscountDuplicate => Key::ErrProdDiscountDup,
    }
}

impl ProductsView {
    /// Dibuja el módulo. Devuelve `true` si los datos cambiaron (hay que guardar).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        stock: &[StockItem],
        media: &mut Media,
        mode: &mut ViewMode,
        items: &mut Vec<Product>,
    ) -> bool {
        let mut changed = false;
        let nf = &settings.number_format;
        let cur = &settings.currency;

        widgets::section_title(ui, lang.t(Key::SecProducts));

        // --- Barra de herramientas: búsqueda + alta
        let mut open_new = false;
        let mut mode_changed = false;
        ui.horizontal(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            ui.add(icons::image(Icon::Search, tint, 16.0));
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(lang.t(Key::ProdSearchHint))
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
                    lang.t(Key::ProdNew),
                );
                if ui.add(btn).clicked() {
                    open_new = true;
                }
            });
        });
        changed |= mode_changed;
        if open_new {
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: ProductDraft::blank(items),
                editing: None,
                errors: Vec::new(),
                focus_name: true,
                picker_filter: String::new(),
                image_error: None,
            });
        }
        ui.add_space(6.0);

        // --- Formulario de alta / edición
        if let Some(mut form) = self.form.take() {
            let action = form_ui(ui, lang, &mut form, settings, stock, media);
            match action {
                FormAction::None => self.form = Some(form),
                FormAction::Cancel => {}
                FormAction::Save => {
                    match form
                        .draft
                        .build(items, form.editing, stock, nf, cur.decimals)
                    {
                        Ok(product) => {
                            products::upsert(items, form.editing, product);
                            changed = true;
                        }
                        Err(errors) => {
                            form.errors = errors;
                            self.form = Some(form);
                        }
                    }
                }
            }
            ui.add_space(6.0);
        }

        // --- Confirmación de eliminación
        if let Some(number) = self.pending_delete {
            let label = items
                .iter()
                .find(|p| p.number == number)
                .map(|p| format!("«{}» (#{})", p.name, p.number));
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
                                    lang.tf(Key::ProdDeleteConfirm, &[&label])
                                ))
                                .strong(),
                            );
                            ui.horizontal(|ui| {
                                confirm = ui.button(lang.t(Key::BtnDelete)).clicked();
                                cancel = ui.button(lang.t(Key::BtnCancel)).clicked();
                            });
                        });
                    if confirm {
                        if products::remove(items, number) {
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
            .filter(|(_, p)| products::matches(p, &self.search))
            .map(|(i, _)| i)
            .collect();

        if items.is_empty() {
            widgets::note(ui, lang.t(Key::ProdEmpty));
            return changed;
        }
        widgets::note(
            ui,
            &lang.tf(
                Key::ProdCount,
                &[&visible.len().to_string(), &items.len().to_string()],
            ),
        );
        if visible.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::ProdNoResults));
            return changed;
        }

        let cols = &settings.columns;
        let mut edit_req: Option<usize> = None;
        let mut delete_req: Option<u32> = None;

        match *mode {
            ViewMode::Detail => {
                let thumb = match settings.density {
                    Density::Compact => 26.0,
                    Density::Spacious => 36.0,
                };
                egui::ScrollArea::both()
                    .id_salt("products_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("products_grid")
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
                                    head_r(ui, Key::ProdColNumber);
                                }
                                head(ui, Key::ProdColName);
                                head(ui, Key::ProdColDescription);
                                head_r(ui, Key::ProdColSupplies);
                                if cols.supplies_cost {
                                    head_r(ui, Key::ProdColCost);
                                }
                                if cols.price {
                                    head_r(ui, Key::ProdColPrice);
                                    head_r(ui, Key::ProdColMargin);
                                }
                                head(ui, Key::StockColActions);
                                ui.end_row();

                                for &idx in &visible {
                                    let p = &items[idx];
                                    let cost = p.cost(stock);
                                    let num = |ui: &mut Ui, text: String| -> Response {
                                        ui.with_layout(right, |ui| ui.label(text)).inner
                                    };

                                    media.show(ui, &p.image, Vec2::splat(thumb));
                                    if cols.code {
                                        num(ui, p.number.to_string());
                                    }
                                    truncated(ui, &p.name, 180.0);
                                    truncated(ui, &p.description, 220.0);

                                    let tip = supplies_tooltip(p, stock, lang, nf);
                                    let r = num(ui, p.supplies.len().to_string());
                                    if !tip.is_empty() {
                                        r.on_hover_text(tip);
                                    }

                                    if cols.supplies_cost {
                                        let money = format_money(cost.total, cur, nf);
                                        if cost.missing > 0 {
                                            num(ui, format!("[!] {money}"))
                                                .on_hover_text(lang.t(Key::ProdMissingWarn));
                                        } else {
                                            num(ui, money);
                                        }
                                    }
                                    if cols.price {
                                        num(ui, format_money(p.sale_price, cur, nf));
                                        num(ui, margin_text(cost.total, p.sale_price, nf));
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
                                            delete_req = Some(p.number);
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
                    .id_salt("products_tiles_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        images::tile_grid(ui, visible.len(), |ui, pos, inner| {
                            let idx = visible[pos];
                            let p = &items[idx];
                            let cost = p.cost(stock);
                            media.show(ui, &p.image, Vec2::new(inner, photo_h));
                            ui.add_space(4.0);
                            let title = if cols.code {
                                format!("#{} {}", p.number, p.name)
                            } else {
                                p.name.clone()
                            };
                            line(ui, RichText::new(title).strong(), &p.name);
                            if !p.description.is_empty() {
                                line(
                                    ui,
                                    RichText::new(&p.description).color(theme::weak_text(ui)),
                                    &p.description,
                                );
                            }
                            let t =
                                format!("{}: {}", lang.t(Key::ProdColSupplies), p.supplies.len());
                            line(ui, RichText::new(&t), &supplies_tooltip(p, stock, lang, nf));
                            if cols.supplies_cost {
                                let prefix = if cost.missing > 0 { "[!] " } else { "" };
                                let t = format!(
                                    "{}: {prefix}{}",
                                    lang.t(Key::ProdColCost),
                                    format_money(cost.total, cur, nf)
                                );
                                line(ui, RichText::new(&t), &t);
                            }
                            if cols.price {
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::ProdColPrice),
                                    format_money(p.sale_price, cur, nf)
                                );
                                line(ui, RichText::new(&t).strong(), &t);
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::ProdColMargin),
                                    margin_text(cost.total, p.sale_price, nf)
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
                                    delete_req = Some(p.number);
                                }
                            });
                        });
                    });
            }
        }

        if let Some(idx) = edit_req {
            let p = &items[idx];
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: ProductDraft::from_product(p, stock, nf, cur.decimals),
                editing: Some(p.number),
                errors: Vec::new(),
                focus_name: true,
                picker_filter: String::new(),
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

fn margin_text(cost: f64, price: f64, nf: &crate::domain::settings::NumberFormat) -> String {
    products::margin_percent(cost, price)
        .map(|m| format!("{} %", format_number(m, 1, nf)))
        .unwrap_or_else(|| "-".to_owned())
}

/// Línea de una sola fila dentro de una tarjeta, con el texto completo en el tooltip.
fn line(ui: &mut Ui, text: RichText, full: &str) {
    ui.add(egui::Label::new(text).truncate())
        .on_hover_text(full);
}

fn supplies_tooltip(
    p: &Product,
    stock: &[StockItem],
    lang: Lang,
    nf: &crate::domain::settings::NumberFormat,
) -> String {
    p.supplies
        .iter()
        .map(|s| match stock.iter().find(|i| i.number == s.item_number) {
            Some(it) => format!("{} × {}", it.name, format_quantity(s.quantity, nf)),
            None => format!(
                "[!] {}",
                lang.tf(Key::ProdSupplyDeleted, &[&s.item_number.to_string()])
            ),
        })
        .collect::<Vec<_>>()
        .join("\n")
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

fn text_field(ui: &mut Ui, text: &mut String, width: f32, limit: usize) -> Response {
    ui.add(
        TextEdit::singleline(text)
            .desired_width(width)
            .char_limit(limit),
    )
}

fn submitted(ui: &Ui, r: &Response) -> bool {
    r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter))
}

fn form_ui(
    ui: &mut Ui,
    lang: Lang,
    f: &mut FormState,
    settings: &Settings,
    stock_items: &[StockItem],
    media: &mut Media,
) -> FormAction {
    let nf = &settings.number_format;
    let cur = &settings.currency;
    let mut action = FormAction::None;
    let focus_name = std::mem::take(&mut f.focus_name);

    // Precio y margen siempre coherentes entre sí.
    f.draft.sync(stock_items, nf, cur.decimals);

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if f.editing.is_some() {
                Key::ProdFormEdit
            } else {
                Key::ProdFormNew
            };
            ui.label(RichText::new(lang.t(title)).strong());
            ui.separator();

            let mut enter = false;

            images::image_editor(ui, lang, media, &mut f.draft.image, &mut f.image_error);
            ui.add_space(6.0);

            // --- Datos básicos
            egui::Grid::new("prod_form").num_columns(2).show(ui, |ui| {
                let d = &mut f.draft;
                ui.label(lang.t(Key::ProdColNumber));
                let r = text_field(ui, &mut d.number, 120.0, 10);
                enter |= submitted(ui, &r);
                ui.end_row();

                ui.label(lang.t(Key::ProdColName));
                let r = text_field(ui, &mut d.name, 360.0, NAME_MAX);
                if focus_name {
                    r.request_focus();
                }
                enter |= submitted(ui, &r);
                ui.end_row();

                ui.label(lang.t(Key::ProdColDescription));
                let r = text_field(ui, &mut d.description, 360.0, DESCRIPTION_MAX);
                enter |= submitted(ui, &r);
                ui.end_row();
            });

            // --- Insumos
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t(Key::ProdSuppliesTitle)).strong());
            if f.draft.supplies.is_empty() {
                widgets::note(ui, lang.t(Key::ProdNoSuppliesYet));
            } else {
                let mut remove_idx: Option<usize> = None;
                egui::Grid::new("prod_supplies")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong(lang.t(Key::ProdSupplyName));
                        ui.strong(lang.t(Key::ProdSupplyQty));
                        ui.strong(lang.t(Key::ProdSupplyUnitPrice));
                        ui.strong(lang.t(Key::ProdSupplySubtotal));
                        ui.label("");
                        ui.end_row();

                        for (i, s) in f.draft.supplies.iter_mut().enumerate() {
                            let item = stock_items.iter().find(|x| x.number == s.item_number);
                            match item {
                                Some(it) => {
                                    ui.label(format!("#{} {}", it.number, it.name));
                                }
                                None => {
                                    ui.label(
                                        RichText::new(format!(
                                            "[!] {}",
                                            lang.tf(
                                                Key::ProdSupplyDeleted,
                                                &[&s.item_number.to_string()]
                                            )
                                        ))
                                        .strong(),
                                    );
                                }
                            }
                            let r = text_field(ui, &mut s.quantity, 90.0, 20);
                            enter |= submitted(ui, &r);

                            match item {
                                Some(it) => {
                                    ui.label(format_money(it.unit_price, cur, nf));
                                    let sub = parse_amount(&s.quantity, nf)
                                        .map(|q| format_money(q * it.unit_price, cur, nf))
                                        .unwrap_or_else(|| "-".to_owned());
                                    ui.label(sub);
                                }
                                None => {
                                    ui.label("-");
                                    ui.label("-");
                                }
                            }
                            if icons::button(ui, Icon::Close, lang.t(Key::ProdSupplyRemove))
                                .clicked()
                            {
                                remove_idx = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                if let Some(i) = remove_idx {
                    f.draft.supplies.remove(i);
                }
            }

            // Selector de insumos existentes en Stock.
            ui.add_space(4.0);
            let available: Vec<&StockItem> = stock_items
                .iter()
                .filter(|it| !f.draft.has_supply(it.number))
                .collect();
            if stock_items.is_empty() {
                widgets::note(ui, lang.t(Key::ProdNoStock));
            } else if available.is_empty() {
                widgets::note(ui, lang.t(Key::ProdAllUsed));
            } else {
                let mut add: Option<u32> = None;
                ComboBox::from_id_salt("prod_add_supply")
                    .selected_text(lang.t(Key::ProdAddSupply))
                    .width(360.0)
                    .show_ui(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut f.picker_filter)
                                .hint_text(lang.t(Key::ProdPickerFilter))
                                .desired_width(300.0),
                        );
                        let mut shown = 0;
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for it in available
                                    .iter()
                                    .filter(|it| stock::matches(it, &f.picker_filter))
                                {
                                    let text = format!(
                                        "#{} {} — {}",
                                        it.number,
                                        it.name,
                                        format_money(it.unit_price, cur, nf)
                                    );
                                    if ui.selectable_label(false, text).clicked() {
                                        add = Some(it.number);
                                        ui.close();
                                    }
                                    shown += 1;
                                }
                            });
                        if shown == 0 {
                            widgets::note(ui, lang.t(Key::ProdNoMatches));
                        }
                    });
                if let Some(n) = add {
                    f.draft.add_supply(n);
                    f.picker_filter.clear();
                }
            }

            // --- Costo, precio y margen
            ui.add_space(8.0);
            let cost = f.draft.cost(stock_items, nf);
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    lang.t(Key::ProdCostTotal),
                    format_money(cost.total, cur, nf)
                ))
                .strong(),
            );
            if cost.missing > 0 {
                ui.label(RichText::new(format!("[!] {}", lang.t(Key::ProdMissingWarn))).strong());
            }
            widgets::note(ui, lang.t(Key::ProdPricingHint));

            let price_label = if cur.symbol.is_empty() {
                lang.t(Key::ProdSalePrice).to_owned()
            } else {
                format!("{} ({})", lang.t(Key::ProdSalePrice), cur.symbol)
            };
            egui::Grid::new("prod_pricing")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(price_label);
                    let r = text_field(ui, &mut f.draft.sale_price, 140.0, 20);
                    if r.changed() {
                        f.draft.mode = PricingMode::Price;
                    }
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::ProdMargin));
                    let r = text_field(ui, &mut f.draft.margin, 140.0, 20);
                    if r.changed() {
                        f.draft.mode = PricingMode::Margin;
                    }
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::ProdProfit));
                    let profit = parse_amount(&f.draft.sale_price, nf)
                        .map(|price| format_money(price - cost.total, cur, nf))
                        .unwrap_or_else(|| "-".to_owned());
                    ui.label(profit);
                    ui.end_row();
                });

            // --- Descuentos por cantidad
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t(Key::ProdDiscountsTitle)).strong());
            widgets::note(ui, lang.t(Key::ProdDiscountsHint));
            if f.draft.discounts.is_empty() {
                widgets::note(ui, lang.t(Key::ProdNoDiscounts));
            } else {
                let mut remove_rule: Option<usize> = None;
                egui::Grid::new("prod_discounts")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong(lang.t(Key::ProdDiscountMin));
                        ui.strong(lang.t(Key::ProdDiscountPercent));
                        ui.label("");
                        ui.end_row();
                        for (i, d) in f.draft.discounts.iter_mut().enumerate() {
                            let r = text_field(ui, &mut d.min_quantity, 110.0, 20);
                            enter |= submitted(ui, &r);
                            let r = text_field(ui, &mut d.percent, 90.0, 20);
                            enter |= submitted(ui, &r);
                            if icons::button(ui, Icon::Close, lang.t(Key::ProdDiscountRemove))
                                .clicked()
                            {
                                remove_rule = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                if let Some(i) = remove_rule {
                    f.draft.discounts.remove(i);
                }
            }
            if f.draft.discounts.len() < crate::domain::products::MAX_DISCOUNTS
                && ui.button(lang.t(Key::ProdDiscountAdd)).clicked()
            {
                f.draft.discounts.push(Default::default());
            }

            for e in &f.errors {
                ui.label(RichText::new(format!("[!] {}", lang.t(error_key(*e)))).strong());
            }

            ui.add_space(4.0);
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
