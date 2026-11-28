// src/ui/orders.rs
//! Módulo Pedidos: vista Detalle (planilla con celdas editables) y vista Mosaicos (tarjetas).
//! Cada pedido tiene cliente, fecha, estado y uno o más productos tomados de Productos;
//! el total se calcula solo (suma de líneas + ajuste).

use eframe::egui::{
    self, Align, Align2, Button, ComboBox, Frame, Key as EKey, Layout, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2,
};

use crate::domain::finance::FinanceEntry;
use crate::domain::format::{format_money, format_quantity};
use crate::domain::orders::{
    self, ColumnError, ColumnKind, DraftError, EditError, Field, MAX_CUSTOM_COLUMNS, Order,
    OrderDraft, OrderLayout, OrderStatus,
};
use crate::domain::products::{self, Product};
use crate::domain::settings::{Currency, NumberFormat};
use crate::domain::stock::StockItem;
use crate::domain::{Settings, ViewMode};
use crate::i18n::{Key, Lang};
use crate::ui::icons::{self, Icon};
use crate::ui::images;
use crate::ui::{theme, widgets};

const W_NUMBER: f32 = 80.0;
const W_CUSTOMER: f32 = 170.0;
const W_DATE: f32 = 100.0;
const W_PRODUCTS: f32 = 240.0;
const W_TOTAL: f32 = 120.0;
const W_STATUS: f32 = 200.0;
const W_CUSTOM: f32 = 130.0;
const MAX_TILE_LINES: usize = 6;

/// Celda de la planilla en edición.
struct Edit {
    number: u32,
    field: Field,
    buffer: String,
    focus: bool,
}

/// Formulario de alta / edición de un pedido.
struct FormState {
    draft: OrderDraft,
    /// Número original del pedido que se edita (`None` = alta).
    editing: Option<u32>,
    errors: Vec<DraftError>,
    focus_customer: bool,
    picker_filter: String,
}

enum FormAction {
    None,
    Save,
    Cancel,
}

/// Registro de la venta posterior de un pedido cancelado que quedó hecho.
struct ResellState {
    number: u32,
    amount: String,
    date: String,
    error: bool,
}

#[derive(Default)]
pub struct OrdersView {
    search: String,
    status_filter: Option<OrderStatus>,
    editing: Option<Edit>,
    form: Option<FormState>,
    pending_delete: Option<u32>,
    /// Pedido que se está por cancelar (se pregunta si el stock se recuperó).
    pending_cancel: Option<u32>,
    resell: Option<ResellState>,
    pending_column_delete: Option<u32>,
    show_columns: bool,
    new_column_name: String,
    new_column_kind: ColumnKind,
    message: Option<Key>,
}

pub fn status_key(s: OrderStatus) -> Key {
    match s {
        OrderStatus::Pending => Key::OrdStPending,
        OrderStatus::AwaitingConfirmation => Key::OrdStAwaiting,
        OrderStatus::Deposit => Key::OrdStDeposit,
        OrderStatus::Completed => Key::OrdStCompleted,
        OrderStatus::Cancelled => Key::OrdStCancelled,
    }
}

fn edit_error_key(e: EditError) -> Key {
    match e {
        EditError::Number => Key::ErrOrdNumber,
        EditError::NumberTaken => Key::ErrOrdNumberTaken,
        EditError::Date => Key::ErrOrdDate,
        EditError::Amount => Key::ErrOrdAmount,
        EditError::Column => Key::ErrOrdColumn,
    }
}

fn column_error_key(e: ColumnError) -> Key {
    match e {
        ColumnError::Name => Key::ErrOrdColName,
        ColumnError::NameTaken => Key::ErrOrdColTaken,
        ColumnError::Max => Key::ErrOrdColMax,
    }
}

fn draft_error_key(e: DraftError) -> Key {
    match e {
        DraftError::Number => Key::ErrOrdNumber,
        DraftError::NumberTaken => Key::ErrOrdNumberTaken,
        DraftError::Customer => Key::ErrOrdCustomer,
        DraftError::Date => Key::ErrOrdDate,
        DraftError::NoLines => Key::ErrOrdNoLines,
        DraftError::LineQuantity => Key::ErrOrdLineQty,
        DraftError::LineAmount => Key::ErrOrdLineAmount,
        DraftError::Adjustment => Key::ErrOrdAdjustment,
        DraftError::Deposit => Key::ErrOrdDeposit,
        DraftError::Extra => Key::ErrOrdExtra,
    }
}

fn today_iso() -> String {
    orders::iso_date(chrono::Local::now().date_naive())
}

// ------------------------------------------------------------------ celdas

enum CellOutcome {
    None,
    /// Se hizo clic: empezar a editar con este texto.
    Start(String),
    /// Se confirmó la edición con este texto.
    Commit(String),
}

/// Dibuja `text` dentro de `rect` (recortado) y devuelve `true` si no cabe completo.
fn paint_cell_text(ui: &Ui, rect: egui::Rect, text: &str, right: bool, weak: bool) -> bool {
    let painter = ui.painter_at(rect);
    let font = TextStyle::Body.resolve(ui.style());
    let color = if weak {
        theme::weak_text(ui)
    } else {
        ui.visuals().text_color()
    };
    let pad = 4.0;
    let (pos, anchor) = if right {
        (
            rect.right_center() - Vec2::new(pad, 0.0),
            Align2::RIGHT_CENTER,
        )
    } else {
        (
            rect.left_center() + Vec2::new(pad, 0.0),
            Align2::LEFT_CENTER,
        )
    };
    painter.text(pos, anchor, text, font, color).width() > rect.width() - pad * 2.0
}

/// Celda sin edición directa (productos, total): sólo texto con tooltip.
fn static_cell(ui: &mut Ui, text: &str, tip: &str, right: bool, width: f32) {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(width, ui.spacing().interact_size.y),
        Sense::hover(),
    );
    paint_cell_text(ui, rect, text, right, false);
    if !tip.is_empty() {
        resp.on_hover_text(tip);
    }
}

/// Celda editable: texto clickeable de ancho fijo, o campo de texto si se está editando.
#[allow(clippy::too_many_arguments)]
fn cell_ui(
    ui: &mut Ui,
    editing: &mut Option<Edit>,
    number: u32,
    field: Field,
    display: &str,
    initial: &str,
    right: bool,
    width: f32,
) -> CellOutcome {
    let height = ui.spacing().interact_size.y;
    let active = matches!(editing, Some(e) if e.number == number && e.field == field);

    if active && let Some(e) = editing.as_mut() {
        let resp = ui.add_sized(
            [width, height],
            TextEdit::singleline(&mut e.buffer).align(if right {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            }),
        );
        if std::mem::take(&mut e.focus) {
            resp.request_focus();
        }
        if ui.input(|i| i.key_pressed(EKey::Escape)) {
            *editing = None;
            return CellOutcome::None;
        }
        if resp.lost_focus() {
            let text = std::mem::take(&mut e.buffer);
            *editing = None;
            return CellOutcome::Commit(text);
        }
        return CellOutcome::None;
    }

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let truncated = paint_cell_text(ui, rect, display, right, false);
    if resp.hovered() || resp.has_focus() {
        ui.painter_at(rect).rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, theme::strong_line(ui)),
            StrokeKind::Inside,
        );
    }
    let resp = if truncated {
        resp.on_hover_text(display)
    } else {
        resp
    };
    if resp.clicked() {
        CellOutcome::Start(initial.to_owned())
    } else {
        CellOutcome::None
    }
}

fn header(ui: &mut Ui, text: &str, width: f32, right: bool) {
    let layout = if right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    ui.allocate_ui_with_layout(
        Vec2::new(width, ui.spacing().interact_size.y),
        layout,
        |ui| {
            ui.add(egui::Label::new(RichText::new(text).strong()).truncate());
        },
    );
}

/// Desplegable de estado. Devuelve el nuevo estado si cambió.
fn status_combo(
    ui: &mut Ui,
    lang: Lang,
    salt: impl std::hash::Hash + std::fmt::Debug,
    current: OrderStatus,
    width: f32,
) -> Option<OrderStatus> {
    let mut status = current;
    ComboBox::from_id_salt(salt)
        .selected_text(lang.t(status_key(current)))
        .width(width)
        .show_ui(ui, |ui| {
            for s in OrderStatus::ALL {
                ui.selectable_value(&mut status, s, lang.t(status_key(s)));
            }
        });
    (status != current).then_some(status)
}

/// Línea de una sola fila con el texto completo en el tooltip.
fn line(ui: &mut Ui, text: RichText, full: &str) {
    ui.add(egui::Label::new(text).truncate())
        .on_hover_text(full);
}

/// Fila "texto a la izquierda, importe a la derecha".
fn money_row(ui: &mut Ui, label: &str, amount: &str, strong: bool) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let mut a = RichText::new(amount);
        let mut l = RichText::new(label);
        if strong {
            a = a.strong();
            l = l.strong();
        }
        ui.label(a);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(l).truncate()).on_hover_text(label);
        });
    });
}

/// "2 × Torta" para listados.
fn line_label(quantity: f64, name: &str, nf: &NumberFormat) -> String {
    format!("{} × {}", format_quantity(quantity, nf), name)
}

fn lines_tooltip(o: &Order, cur: &Currency, nf: &NumberFormat) -> String {
    o.lines
        .iter()
        .map(|l| {
            format!(
                "{}  —  {}",
                line_label(l.quantity, &l.name, nf),
                format_money(l.final_price, cur, nf)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl OrdersView {
    /// Dibuja el módulo. Devuelve `true` si los datos cambiaron (hay que guardar).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        catalog: &[Product],
        stock: &mut [StockItem],
        finance_entries: &mut Vec<FinanceEntry>,
        mode: &mut ViewMode,
        items: &mut Vec<Order>,
        layout: &mut OrderLayout,
    ) -> bool {
        let mut changed = false;
        let nf = &settings.number_format;
        let cur = &settings.currency;

        widgets::section_title(ui, lang.t(Key::SecOrders));

        // --- Barra de herramientas
        let mut open_new = false;
        let mut mode_changed = false;
        ui.horizontal_wrapped(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            let btn =
                Button::image_and_text(icons::image(Icon::Plus, tint, 16.0), lang.t(Key::OrdNew));
            if ui.add(btn).clicked() {
                open_new = true;
            }
            ui.add_space(8.0);
            ui.add(icons::image(Icon::Search, tint, 16.0));
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(lang.t(Key::OrdSearchHint))
                    .desired_width(220.0),
            );
            if !self.search.is_empty()
                && icons::button(ui, Icon::Close, lang.t(Key::StockClearSearch)).clicked()
            {
                self.search.clear();
            }
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t(Key::OrdFilterStatus)).color(theme::weak_text(ui)));
            let selected = self
                .status_filter
                .map_or(lang.t(Key::OrdAllStatuses), |s| lang.t(status_key(s)));
            ComboBox::from_id_salt("orders_status_filter")
                .selected_text(selected)
                .width(190.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.status_filter, None, lang.t(Key::OrdAllStatuses));
                    for s in OrderStatus::ALL {
                        ui.selectable_value(
                            &mut self.status_filter,
                            Some(s),
                            lang.t(status_key(s)),
                        );
                    }
                });
            ui.add_space(8.0);
            mode_changed = images::view_selector(ui, lang, mode);
            ui.add_space(8.0);
            if ui
                .selectable_label(self.show_columns, lang.t(Key::OrdColumns))
                .clicked()
            {
                self.show_columns = !self.show_columns;
            }
        });
        changed |= mode_changed;
        ui.add_space(6.0);

        if open_new {
            self.pending_delete = None;
            self.pending_cancel = None;
            self.resell = None;
            self.editing = None;
            self.message = None;
            self.form = Some(FormState {
                draft: OrderDraft::blank(items, &today_iso()),
                editing: None,
                errors: Vec::new(),
                focus_customer: true,
                picker_filter: String::new(),
            });
        }

        // --- Columnas de la planilla
        if self.show_columns {
            changed |= self.columns_ui(ui, lang, items, layout);
            ui.add_space(6.0);
        }

        // --- Mensaje de error de la última edición
        if let Some(key) = self.message {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("[!] {}", lang.t(key))).strong());
                if icons::button(ui, Icon::Close, lang.t(Key::BtnDismiss)).clicked() {
                    self.message = None;
                }
            });
        }

        // --- Formulario de alta / edición
        if let Some(mut form) = self.form.take() {
            let esc_allowed = self.editing.is_none();
            let existing = form
                .editing
                .and_then(|n| items.iter().find(|o| o.number == n));
            match form_ui(
                ui,
                lang,
                &mut form,
                settings,
                catalog,
                stock,
                existing,
                layout,
                esc_allowed,
            ) {
                FormAction::None => self.form = Some(form),
                FormAction::Cancel => {}
                FormAction::Save => match form.draft.build(items, form.editing, layout, nf) {
                    Ok(order) => {
                        orders::commit_order(
                            items,
                            form.editing,
                            order,
                            form.draft.cancel_recovered,
                            catalog,
                            stock,
                        );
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

        // --- Cancelar un pedido: ¿se recuperó el stock?
        if let Some(number) = self.pending_cancel {
            if items
                .iter()
                .any(|o| o.number == number && o.status != OrderStatus::Cancelled)
            {
                let mut choice: Option<Option<bool>> = None;
                Frame::new()
                    .stroke(Stroke::new(2.0, theme::strong_line(ui)))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!(
                                "[!] {}",
                                lang.tf(Key::OrdCancelTitle, &[&format!("#{number}")])
                            ))
                            .strong(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(lang.t(Key::OrdCancelRecovered)).clicked() {
                                choice = Some(Some(true));
                            }
                            if ui.button(lang.t(Key::OrdCancelKept)).clicked() {
                                choice = Some(Some(false));
                            }
                            if ui.button(lang.t(Key::OrdCancelAbort)).clicked() {
                                choice = Some(None);
                            }
                        });
                    });
                if let Some(c) = choice {
                    if let Some(recovered) = c {
                        orders::set_status(
                            items,
                            number,
                            OrderStatus::Cancelled,
                            Some(recovered),
                            catalog,
                            stock,
                        );
                        changed = true;
                    }
                    self.pending_cancel = None;
                }
                ui.add_space(6.0);
            } else {
                self.pending_cancel = None;
            }
        }

        // --- Venta posterior de un pedido cancelado que quedó hecho
        if let Some(mut r) = self.resell.take() {
            let order_ok = items
                .iter()
                .any(|o| o.number == r.number && orders::can_resell(o));
            let mut done = false;
            let mut keep = order_ok;
            if order_ok {
                Frame::new()
                    .stroke(Stroke::new(1.0, theme::strong_line(ui)))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!(
                                "{} — #{}",
                                lang.t(Key::OrdResellTitle),
                                r.number
                            ))
                            .strong(),
                        );
                        ui.separator();
                        egui::Grid::new("order_resell")
                            .num_columns(2)
                            .show(ui, |ui| {
                                ui.label(lang.t(Key::OrdResellAmount));
                                text_field(ui, &mut r.amount, 140.0, 20);
                                ui.end_row();
                                ui.label(lang.t(Key::OrdResellDate));
                                text_field(ui, &mut r.date, 120.0, 10);
                                ui.end_row();
                            });
                        if r.error {
                            ui.label(
                                RichText::new(format!("[!] {}", lang.t(Key::ErrOrdResellAmount)))
                                    .strong(),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.button(lang.t(Key::OrdResellConfirm)).clicked() {
                                let amount = crate::domain::stock::parse_amount(&r.amount, nf)
                                    .filter(|a| *a > 0.0);
                                let date = orders::parse_date(&r.date).map(orders::iso_date);
                                match (amount, date) {
                                    (Some(a), Some(d)) => {
                                        done = orders::register_resale(
                                            items,
                                            r.number,
                                            a,
                                            &d,
                                            lang.tf(
                                                Key::OrdResellDescription,
                                                &[&r.number.to_string()],
                                            ),
                                            finance_entries,
                                        );
                                        keep = false;
                                    }
                                    _ => r.error = true,
                                }
                            }
                            if ui.button(lang.t(Key::BtnCancel)).clicked() {
                                keep = false;
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if done {
                changed = true;
            }
            if keep {
                self.resell = Some(r);
            }
        }

        // --- Confirmación de eliminación
        if let Some(number) = self.pending_delete {
            if items.iter().any(|o| o.number == number) {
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
                                lang.tf(Key::OrdDeleteConfirm, &[&format!("#{number}")])
                            ))
                            .strong(),
                        );
                        ui.horizontal(|ui| {
                            confirm = ui.button(lang.t(Key::BtnDelete)).clicked();
                            cancel = ui.button(lang.t(Key::BtnCancel)).clicked();
                        });
                    });
                if confirm {
                    if orders::remove(items, number) {
                        changed = true;
                    }
                    self.pending_delete = None;
                } else if cancel {
                    self.pending_delete = None;
                }
                ui.add_space(6.0);
            } else {
                self.pending_delete = None;
            }
        }

        // --- Listado
        if items.is_empty() {
            widgets::note(ui, lang.t(Key::OrdEmpty));
            return changed;
        }
        let visible: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, o)| {
                orders::matches(o, &self.search) && self.status_filter.is_none_or(|s| o.status == s)
            })
            .map(|(i, _)| i)
            .collect();
        widgets::note(
            ui,
            &lang.tf(
                Key::OrdCount,
                &[&visible.len().to_string(), &items.len().to_string()],
            ),
        );
        if *mode == ViewMode::Detail {
            widgets::note(ui, lang.t(Key::OrdEditHint));
        }
        if visible.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::OrdNoResults));
            return changed;
        }

        let totals = orders::totals(visible.iter().map(|&i| &items[i]));
        let mut commits: Vec<(u32, Field, String)> = Vec::new();
        let mut start: Option<Edit> = None;
        let mut edit_req: Option<usize> = None;
        let mut delete_req: Option<u32> = None;
        let mut resell_req: Option<u32> = None;
        let mut status_changes: Vec<(u32, OrderStatus)> = Vec::new();
        let form_open = self.form.is_some();

        egui::ScrollArea::both()
            .id_salt("orders_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match *mode {
                    ViewMode::Detail => {
                        egui::Grid::new("orders_grid")
                            .striped(true)
                            .min_col_width(40.0)
                            .show(ui, |ui| {
                                header(ui, lang.t(Key::OrdColNumber), W_NUMBER, true);
                                header(ui, lang.t(Key::OrdColCustomer), W_CUSTOMER, false);
                                if layout.show_date {
                                    header(ui, lang.t(Key::OrdColDate), W_DATE, false);
                                }
                                if layout.show_products {
                                    header(ui, lang.t(Key::OrdColProducts), W_PRODUCTS, false);
                                }
                                if layout.show_total {
                                    header(ui, lang.t(Key::OrdColTotal), W_TOTAL, true);
                                }
                                for c in &layout.custom {
                                    header(ui, &c.name, W_CUSTOM, c.kind == ColumnKind::Number);
                                }
                                header(ui, lang.t(Key::OrdColStatus), W_STATUS, false);
                                header(ui, lang.t(Key::StockColActions), 60.0, false);
                                ui.end_row();

                                for &idx in &visible {
                                    let o = &items[idx];
                                    let n = o.number;
                                    let mut cell =
                                        |ui: &mut Ui,
                                         editing: &mut Option<Edit>,
                                         field: Field,
                                         display: &str,
                                         right: bool,
                                         width: f32| {
                                            let initial = orders::field_text(o, field, layout, nf);
                                            match cell_ui(
                                                ui, editing, n, field, display, &initial, right,
                                                width,
                                            ) {
                                                CellOutcome::None => {}
                                                CellOutcome::Start(buffer) => {
                                                    if !form_open {
                                                        start = Some(Edit {
                                                            number: n,
                                                            field,
                                                            buffer,
                                                            focus: true,
                                                        });
                                                    }
                                                }
                                                CellOutcome::Commit(text) => {
                                                    commits.push((n, field, text));
                                                }
                                            }
                                        };

                                    cell(
                                        ui,
                                        &mut self.editing,
                                        Field::Number,
                                        &n.to_string(),
                                        true,
                                        W_NUMBER,
                                    );
                                    cell(
                                        ui,
                                        &mut self.editing,
                                        Field::Customer,
                                        &o.customer,
                                        false,
                                        W_CUSTOMER,
                                    );
                                    if layout.show_date {
                                        let d = orders::display_date(&o.date);
                                        cell(ui, &mut self.editing, Field::Date, &d, false, W_DATE);
                                    }
                                    if layout.show_products {
                                        let names: Vec<&str> =
                                            o.lines.iter().map(|l| l.name.as_str()).collect();
                                        static_cell(
                                            ui,
                                            &names.join(", "),
                                            &lines_tooltip(o, cur, nf),
                                            false,
                                            W_PRODUCTS,
                                        );
                                    }
                                    if layout.show_total {
                                        static_cell(
                                            ui,
                                            &format_money(o.total(), cur, nf),
                                            "",
                                            true,
                                            W_TOTAL,
                                        );
                                    }
                                    for c in &layout.custom {
                                        let t = orders::custom_display(o, c, nf);
                                        cell(
                                            ui,
                                            &mut self.editing,
                                            Field::Custom(c.id),
                                            &t,
                                            c.kind == ColumnKind::Number,
                                            W_CUSTOM,
                                        );
                                    }
                                    if let Some(s) = status_combo(
                                        ui,
                                        lang,
                                        ("order_status", n),
                                        o.status,
                                        W_STATUS - 24.0,
                                    ) {
                                        status_changes.push((n, s));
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
                                            delete_req = Some(n);
                                        }
                                        if orders::can_resell(o)
                                            && icons::button(ui, Icon::Plus, lang.t(Key::OrdResell))
                                                .clicked()
                                        {
                                            resell_req = Some(n);
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    }
                    ViewMode::Tiles => {
                        images::tile_grid(ui, visible.len(), |ui, pos, _inner| {
                            let idx = visible[pos];
                            let o = &items[idx];
                            let n = o.number;
                            let weak = theme::weak_text(ui);
                            let title = format!("#{} {}", n, o.customer);
                            line(ui, RichText::new(title).strong(), &o.customer);
                            if layout.show_date {
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::OrdColDate),
                                    orders::display_date(&o.date)
                                );
                                line(ui, RichText::new(&t).color(weak), &t);
                            }
                            ui.add_space(2.0);
                            if let Some(s) = status_combo(
                                ui,
                                lang,
                                ("order_status_tile", n),
                                o.status,
                                ui.available_width() - 24.0,
                            ) {
                                status_changes.push((n, s));
                            }
                            ui.separator();

                            for l in o.lines.iter().take(MAX_TILE_LINES) {
                                money_row(
                                    ui,
                                    &line_label(l.quantity, &l.name, nf),
                                    &format_money(l.final_price, cur, nf),
                                    false,
                                );
                                if l.quantity != 1.0 || l.final_manual {
                                    let unit = format!(
                                        "{} {}{}",
                                        lang.t(Key::OrdColUnitPrice),
                                        format_money(l.unit_price, cur, nf),
                                        if l.final_manual { " *" } else { "" }
                                    );
                                    line(ui, RichText::new(&unit).small().color(weak), &unit);
                                }
                            }
                            if o.lines.len() > MAX_TILE_LINES {
                                let more = lang.tf(
                                    Key::OrdMoreLines,
                                    &[&(o.lines.len() - MAX_TILE_LINES).to_string()],
                                );
                                widgets::note(ui, &more);
                            }
                            if o.adjustment != 0.0 {
                                money_row(
                                    ui,
                                    lang.t(Key::OrdAdjustment).split(" (").next().unwrap_or(""),
                                    &format_money(o.adjustment, cur, nf),
                                    false,
                                );
                            }
                            ui.separator();
                            let discount = o.discount();
                            if discount > 0.0 {
                                money_row(
                                    ui,
                                    lang.t(Key::OrdSubtotal),
                                    &format_money(o.subtotal(), cur, nf),
                                    false,
                                );
                                money_row(
                                    ui,
                                    lang.t(Key::OrdDiscount),
                                    &format!("− {}", format_money(discount, cur, nf)),
                                    false,
                                );
                            }
                            money_row(
                                ui,
                                lang.t(if discount > 0.0 {
                                    Key::OrdColFinalPrice
                                } else {
                                    Key::OrdOrderTotal
                                }),
                                &format_money(o.total(), cur, nf),
                                true,
                            );
                            match o.cancel_recovered {
                                Some(true) if o.status == OrderStatus::Cancelled => {
                                    widgets::note(ui, lang.t(Key::OrdBadgeRecovered));
                                }
                                Some(false) if o.status == OrderStatus::Cancelled => {
                                    let t = if o.resold {
                                        lang.t(Key::OrdResold)
                                    } else {
                                        lang.t(Key::OrdBadgeKept)
                                    };
                                    widgets::note(ui, t);
                                }
                                _ => {}
                            }
                            let reference = orders::reference_cost(o, catalog, stock);
                            if reference > 0.0 && o.status != OrderStatus::Cancelled {
                                let t = format!(
                                    "{}: {}",
                                    lang.t(Key::OrdRefCost),
                                    format_money(reference, cur, nf)
                                );
                                line(ui, RichText::new(&t).small().color(weak), &t);
                            }
                            if o.status == OrderStatus::Deposit {
                                money_row(
                                    ui,
                                    lang.t(Key::OrdCollected),
                                    &format_money(o.collected(), cur, nf),
                                    false,
                                );
                                money_row(
                                    ui,
                                    lang.t(Key::OrdBalance),
                                    &format_money(o.balance(), cur, nf),
                                    false,
                                );
                            }
                            for c in &layout.custom {
                                let v = orders::custom_display(o, c, nf);
                                if !v.is_empty() {
                                    let t = format!("{}: {}", c.name, v);
                                    line(ui, RichText::new(&t).color(weak), &t);
                                }
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if icons::button(ui, Icon::Edit, lang.t(Key::BtnEdit)).clicked() {
                                    edit_req = Some(idx);
                                }
                                if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete)).clicked()
                                {
                                    delete_req = Some(n);
                                }
                                if orders::can_resell(o)
                                    && ui.button(lang.t(Key::OrdResell)).clicked()
                                {
                                    resell_req = Some(n);
                                }
                            });
                        });
                    }
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            lang.t(Key::OrdTotal),
                            format_money(totals.total, cur, nf)
                        ))
                        .strong(),
                    );
                    ui.label(format!(
                        "   {}: {}",
                        lang.t(Key::OrdCollected),
                        format_money(totals.collected, cur, nf)
                    ));
                    ui.label(format!(
                        "   {}: {}",
                        lang.t(Key::OrdBalance),
                        format_money(totals.balance, cur, nf)
                    ));
                });
            });

        // --- Aplicar lo ocurrido en este cuadro
        if let Some(next) = start {
            // Si había otra celda abierta, se confirma antes de pasar a la nueva.
            if let Some(old) = self.editing.take() {
                commits.push((old.number, old.field, old.buffer));
            }
            self.editing = Some(next);
        }
        for (number, field, text) in commits {
            changed |= self.commit(items, layout, nf, number, field, &text);
        }
        for (number, status) in status_changes {
            let Some(current) = items.iter().find(|o| o.number == number).map(|o| o.status) else {
                continue;
            };
            if status == OrderStatus::Cancelled && current != OrderStatus::Cancelled {
                // Antes de cancelar se pregunta si el stock se recuperó.
                self.pending_cancel = Some(number);
                self.pending_delete = None;
            } else {
                orders::set_status(items, number, status, None, catalog, stock);
                changed = true;
            }
        }
        if let Some(n) = resell_req {
            let total = items
                .iter()
                .find(|o| o.number == n)
                .map(Order::total)
                .unwrap_or(0.0);
            self.resell = Some(ResellState {
                number: n,
                amount: crate::domain::stock::edit_text(total, nf),
                date: orders::display_date(&today_iso()),
                error: false,
            });
        }
        if let Some(idx) = edit_req {
            let o = &items[idx];
            self.pending_delete = None;
            self.pending_cancel = None;
            self.resell = None;
            self.editing = None;
            self.message = None;
            self.form = Some(FormState {
                draft: OrderDraft::from_order(o, layout, nf),
                editing: Some(o.number),
                errors: Vec::new(),
                focus_customer: true,
                picker_filter: String::new(),
            });
        }
        if let Some(n) = delete_req {
            self.editing = None;
            self.form = None;
            self.pending_delete = Some(n);
        }
        changed
    }

    /// Aplica una celda confirmada. Devuelve `true` si cambió algún dato.
    fn commit(
        &mut self,
        items: &mut [Order],
        layout: &OrderLayout,
        nf: &NumberFormat,
        number: u32,
        field: Field,
        text: &str,
    ) -> bool {
        let before = items.to_vec();
        match orders::apply_edit(items, layout, number, field, text, nf) {
            Ok(()) => {
                self.message = None;
                before != items
            }
            Err(e) => {
                self.message = Some(edit_error_key(e));
                false
            }
        }
    }

    /// Panel de columnas: opcionales de base y personalizadas.
    fn columns_ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        items: &mut [Order],
        layout: &mut OrderLayout,
    ) -> bool {
        let mut changed = false;
        Frame::new()
            .stroke(Stroke::new(1.0, theme::strong_line(ui)))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(lang.t(Key::OrdColumnsTitle)).strong());
                widgets::note(ui, lang.t(Key::OrdColumnsIntro));
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    changed |= ui
                        .checkbox(&mut layout.show_date, lang.t(Key::OrdColDate))
                        .changed();
                    changed |= ui
                        .checkbox(&mut layout.show_products, lang.t(Key::OrdColProducts))
                        .changed();
                    changed |= ui
                        .checkbox(&mut layout.show_total, lang.t(Key::OrdColTotal))
                        .changed();
                });

                ui.add_space(6.0);
                ui.label(RichText::new(lang.t(Key::OrdCustomColumns)).strong());
                if layout.custom.is_empty() {
                    widgets::note(ui, lang.t(Key::OrdNoCustom));
                }
                let mut remove_req: Option<u32> = None;
                for c in &layout.custom {
                    ui.horizontal(|ui| {
                        let kind = match c.kind {
                            ColumnKind::Text => Key::OrdTypeText,
                            ColumnKind::Number => Key::OrdTypeNumber,
                        };
                        ui.label(format!("{} ({})", c.name, lang.t(kind)));
                        if icons::button(ui, Icon::Trash, lang.t(Key::OrdRemoveColumn)).clicked() {
                            remove_req = Some(c.id);
                        }
                    });
                }
                if let Some(id) = remove_req {
                    self.pending_column_delete = Some(id);
                }

                if let Some(id) = self.pending_column_delete {
                    match layout
                        .custom
                        .iter()
                        .find(|c| c.id == id)
                        .map(|c| c.name.clone())
                    {
                        None => self.pending_column_delete = None,
                        Some(name) => {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "[!] {}",
                                    lang.tf(Key::OrdRemoveColumnConfirm, &[&name])
                                ))
                                .strong(),
                            );
                            ui.horizontal(|ui| {
                                if ui.button(lang.t(Key::BtnDelete)).clicked() {
                                    self.editing = None;
                                    if let Some(f) = self.form.as_mut() {
                                        f.draft.extras.remove(&id);
                                    }
                                    orders::remove_column(layout, items, id);
                                    self.pending_column_delete = None;
                                    changed = true;
                                }
                                if ui.button(lang.t(Key::BtnCancel)).clicked() {
                                    self.pending_column_delete = None;
                                }
                            });
                        }
                    }
                }

                ui.add_space(6.0);
                if layout.custom.len() >= MAX_CUSTOM_COLUMNS {
                    widgets::note(ui, lang.t(Key::ErrOrdColMax));
                } else {
                    let mut add = false;
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            TextEdit::singleline(&mut self.new_column_name)
                                .hint_text(lang.t(Key::OrdColName))
                                .char_limit(orders::COLUMN_NAME_MAX)
                                .desired_width(200.0),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter)) {
                            add = true;
                        }
                        ComboBox::from_id_salt("orders_new_column_kind")
                            .selected_text(lang.t(match self.new_column_kind {
                                ColumnKind::Text => Key::OrdTypeText,
                                ColumnKind::Number => Key::OrdTypeNumber,
                            }))
                            .width(110.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.new_column_kind,
                                    ColumnKind::Text,
                                    lang.t(Key::OrdTypeText),
                                );
                                ui.selectable_value(
                                    &mut self.new_column_kind,
                                    ColumnKind::Number,
                                    lang.t(Key::OrdTypeNumber),
                                );
                            });
                        if ui.button(lang.t(Key::OrdAddColumn)).clicked() {
                            add = true;
                        }
                    });
                    if add {
                        match orders::add_column(
                            layout,
                            &self.new_column_name,
                            self.new_column_kind,
                        ) {
                            Ok(_) => {
                                self.new_column_name.clear();
                                self.message = None;
                                changed = true;
                            }
                            Err(e) => self.message = Some(column_error_key(e)),
                        }
                    }
                }
            });
        changed
    }
}

// --------------------------------------------------------------- formulario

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

#[allow(clippy::too_many_arguments)]
fn form_ui(
    ui: &mut Ui,
    lang: Lang,
    f: &mut FormState,
    settings: &Settings,
    catalog: &[Product],
    stock: &[StockItem],
    existing: Option<&Order>,
    layout: &OrderLayout,
    esc_allowed: bool,
) -> FormAction {
    let nf = &settings.number_format;
    let cur = &settings.currency;
    let mut action = FormAction::None;
    let focus_customer = std::mem::take(&mut f.focus_customer);

    // Los precios finales no fijados a mano siguen a cantidad × precio unitario.
    f.draft.sync(nf);

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if f.editing.is_some() {
                Key::OrdFormEdit
            } else {
                Key::OrdFormNew
            };
            ui.label(RichText::new(lang.t(title)).strong());
            ui.separator();

            let mut enter = false;

            // --- Datos del pedido
            egui::Grid::new("order_form").num_columns(2).show(ui, |ui| {
                let d = &mut f.draft;
                ui.label(lang.t(Key::OrdColNumber));
                let r = text_field(ui, &mut d.number, 120.0, 10);
                enter |= submitted(ui, &r);
                ui.end_row();

                ui.label(lang.t(Key::OrdColCustomer));
                let r = text_field(ui, &mut d.customer, 320.0, orders::CUSTOMER_MAX);
                if focus_customer {
                    r.request_focus();
                }
                enter |= submitted(ui, &r);
                ui.end_row();

                ui.label(lang.t(Key::OrdColDate));
                let r = ui.add(
                    TextEdit::singleline(&mut d.date)
                        .hint_text(lang.t(Key::OrdDateHint))
                        .desired_width(120.0)
                        .char_limit(10),
                );
                enter |= submitted(ui, &r);
                ui.end_row();

                ui.label(lang.t(Key::OrdColStatus));
                if let Some(s) = status_combo(ui, lang, "order_form_status", d.status, 190.0) {
                    d.status = s;
                }
                ui.end_row();

                if d.status == OrderStatus::Cancelled {
                    let was_cancelled =
                        existing.is_some_and(|o| o.status == OrderStatus::Cancelled);
                    let locked =
                        was_cancelled && existing.is_some_and(|o| o.cancel_recovered == Some(true));
                    let current = *d.cancel_recovered.get_or_insert(true);
                    ui.label("");
                    ui.vertical(|ui| {
                        ui.add_enabled_ui(!locked, |ui| {
                            if ui
                                .radio(current, lang.t(Key::OrdFormStockRecovered))
                                .clicked()
                            {
                                d.cancel_recovered = Some(true);
                            }
                            if ui.radio(!current, lang.t(Key::OrdFormStockKept)).clicked() {
                                d.cancel_recovered = Some(false);
                            }
                        });
                    });
                    ui.end_row();
                }

                for c in &layout.custom {
                    ui.label(&c.name);
                    let text = d.extras.entry(c.id).or_default();
                    let r = text_field(ui, text, 220.0, orders::CUSTOM_VALUE_MAX);
                    enter |= submitted(ui, &r);
                    ui.end_row();
                }
            });

            // --- Productos
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t(Key::OrdLinesTitle)).strong());
            widgets::note(ui, lang.t(Key::OrdPricingHint));
            if f.draft.lines.is_empty() {
                widgets::note(ui, lang.t(Key::OrdNoLines));
            } else {
                let mut remove_idx: Option<usize> = None;
                egui::Grid::new("order_lines").striped(true).show(ui, |ui| {
                    ui.strong(lang.t(Key::OrdLineProduct));
                    ui.strong(lang.t(Key::OrdColQuantity));
                    ui.strong(lang.t(Key::OrdColUnitPrice));
                    ui.strong(lang.t(Key::OrdColSubtotal));
                    ui.strong(lang.t(Key::OrdLineDiscount));
                    ui.strong(lang.t(Key::OrdColFinalPrice));
                    ui.label("");
                    ui.end_row();

                    for (i, l) in f.draft.lines.iter_mut().enumerate() {
                        let name = if l.name.is_empty() {
                            "-"
                        } else {
                            l.name.as_str()
                        };
                        ui.add(egui::Label::new(name).truncate());
                        let r = text_field(ui, &mut l.quantity, 80.0, 20);
                        enter |= submitted(ui, &r);
                        let r = text_field(ui, &mut l.unit_price, 100.0, 20);
                        enter |= submitted(ui, &r);
                        ui.label(format_money(l.base(nf), cur, nf));
                        let pct = l.percent(nf);
                        ui.label(if pct > 0.0 && !l.manual {
                            format!("{} %", crate::domain::format::format_number(pct, 2, nf))
                        } else {
                            "-".to_owned()
                        });
                        let r = text_field(ui, &mut l.final_price, 110.0, 20);
                        if r.changed() {
                            l.manual = !l.final_price.trim().is_empty();
                        }
                        enter |= submitted(ui, &r);
                        r.on_hover_text(lang.t(if l.manual {
                            Key::OrdFinalManualTip
                        } else {
                            Key::OrdFinalAutoTip
                        }));
                        if icons::button(ui, Icon::Close, lang.t(Key::OrdLineRemove)).clicked() {
                            remove_idx = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = remove_idx {
                    f.draft.lines.remove(i);
                }
            }

            // Selector de productos existentes.
            ui.add_space(4.0);
            let available: Vec<&Product> = catalog
                .iter()
                .filter(|p| !f.draft.has_product(p.number))
                .collect();
            if catalog.is_empty() {
                widgets::note(ui, lang.t(Key::OrdNoProducts));
            } else if available.is_empty() {
                widgets::note(ui, lang.t(Key::OrdAllUsed));
            } else {
                let mut add: Option<&Product> = None;
                ComboBox::from_id_salt("order_add_product")
                    .selected_text(lang.t(Key::OrdAddProduct))
                    .width(360.0)
                    .show_ui(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut f.picker_filter)
                                .hint_text(lang.t(Key::OrdPickerFilter))
                                .desired_width(300.0),
                        );
                        let mut shown = 0;
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for p in available
                                    .iter()
                                    .filter(|p| products::matches(p, &f.picker_filter))
                                {
                                    let text = format!(
                                        "#{} {} — {}",
                                        p.number,
                                        p.name,
                                        format_money(p.sale_price, cur, nf)
                                    );
                                    if ui.selectable_label(false, text).clicked() {
                                        add = Some(p);
                                        ui.close();
                                    }
                                    shown += 1;
                                }
                            });
                        if shown == 0 {
                            widgets::note(ui, lang.t(Key::OrdNoMatches));
                        }
                    });
                if let Some(p) = add {
                    f.draft.add_product(p, nf);
                    f.picker_filter.clear();
                }
            }

            // --- Ajuste, seña y total
            ui.add_space(8.0);
            egui::Grid::new("order_totals")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(lang.t(Key::OrdAdjustment));
                    let r = text_field(ui, &mut f.draft.adjustment, 140.0, 20);
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::OrdDeposit));
                    let r = text_field(ui, &mut f.draft.deposit, 140.0, 20);
                    enter |= submitted(ui, &r);
                    ui.end_row();

                    ui.label(lang.t(Key::OrdSubtotal));
                    ui.label(format_money(f.draft.subtotal(nf), cur, nf));
                    ui.end_row();

                    ui.label(lang.t(Key::OrdDiscount));
                    ui.label(format!("− {}", format_money(f.draft.discount(nf), cur, nf)));
                    ui.end_row();
                });
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    lang.t(Key::OrdColFinalPrice),
                    format_money(f.draft.total(nf), cur, nf)
                ))
                .strong()
                .size(15.0),
            );

            // --- Insumos: costo de referencia y faltantes de stock
            if f.draft.status != OrderStatus::Cancelled {
                let preview = f.draft.preview(nf, existing);
                let reference = orders::reference_cost(&preview, catalog, stock);
                if reference > 0.0 {
                    widgets::note(
                        ui,
                        &format!(
                            "{}: {}",
                            lang.t(Key::OrdRefCost),
                            format_money(reference, cur, nf)
                        ),
                    );
                    widgets::note(ui, lang.t(Key::OrdRefCostNote));
                }
                if !orders::required_supplies(&preview, catalog).is_empty() {
                    widgets::note(ui, lang.t(Key::OrdStockNote));
                }
                for (n, missing) in orders::shortages(&preview, catalog, stock) {
                    let name = stock
                        .iter()
                        .find(|i| i.number == n)
                        .map_or_else(|| format!("#{n}"), |i| format!("#{n} {}", i.name));
                    ui.label(
                        RichText::new(format!(
                            "[!] {}",
                            lang.tf(Key::OrdStockWarn, &[&name, &format_quantity(missing, nf)])
                        ))
                        .strong(),
                    );
                }
            }

            for e in &f.errors {
                ui.label(RichText::new(format!("[!] {}", lang.t(draft_error_key(*e)))).strong());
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
            if esc_allowed && ui.input(|i| i.key_pressed(EKey::Escape)) {
                action = FormAction::Cancel;
            }
        });
    action
}
