// src/ui/finance.rs
//! Módulo Gastos y Ganancias: gastos a un lado, ingresos al otro (pedidos cobrados + registros
//! manuales), ganancia bruta y neta, cierre de caja y resumen por mes. Los registros manuales
//! (compras de stock, gastos, ventas) se cargan acá; los pedidos se leen del módulo Pedidos.

use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    self, Align, Button, ComboBox, Frame, Key as EKey, Layout, Margin, RichText, Stroke, TextEdit,
    Ui, Vec2,
};

use crate::domain::Settings;
use crate::domain::finance::{
    self, Category, DraftError, EntryDraft, FinanceEntry, Flow, Origin, Period, Summary,
};
use crate::domain::format::{format_money, format_number};
use crate::domain::orders::{self, Order};
use crate::domain::products::Product;
use crate::domain::settings::{Currency, NumberFormat};
use crate::domain::stock::StockItem;
use crate::i18n::{Key, Lang};
use crate::ui::charts::{self, Slice};
use crate::ui::icons::{self, Icon};
use crate::ui::{theme, widgets};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Mode {
    All,
    Year,
    #[default]
    Month,
    Day,
}

struct FormState {
    draft: EntryDraft,
    /// Id del registro que se edita (`None` = alta).
    editing: Option<u32>,
    errors: Vec<DraftError>,
    focus: bool,
}

enum FormAction {
    None,
    Save,
    Cancel,
}

#[derive(Default)]
pub struct FinanceView {
    ready: bool,
    mode: Mode,
    year: i32,
    month: u32,
    day: NaiveDate,
    day_text: String,
    day_invalid: bool,
    search: String,
    /// `Some(true)` = sólo ingresos, `Some(false)` = sólo gastos.
    kind: Option<bool>,
    form: Option<FormState>,
    pending_delete: Option<u32>,
    /// `true` = pantalla «Cierre de caja» (detalle de todos los movimientos).
    cash_close: bool,
}

fn month_key(m: u32) -> Key {
    match m {
        1 => Key::FinMonth1,
        2 => Key::FinMonth2,
        3 => Key::FinMonth3,
        4 => Key::FinMonth4,
        5 => Key::FinMonth5,
        6 => Key::FinMonth6,
        7 => Key::FinMonth7,
        8 => Key::FinMonth8,
        9 => Key::FinMonth9,
        10 => Key::FinMonth10,
        11 => Key::FinMonth11,
        _ => Key::FinMonth12,
    }
}

fn category_key(c: Category) -> Key {
    match c {
        Category::Sales => Key::FinCatSales,
        Category::OtherIncome => Key::FinCatOtherIncome,
        Category::StockPurchase => Key::FinCatStockPurchase,
        Category::Operating => Key::FinCatOperating,
        Category::Other => Key::FinCatOther,
    }
}

fn draft_error_key(e: DraftError) -> Key {
    match e {
        DraftError::Date => Key::ErrFinDate,
        DraftError::Amount => Key::ErrFinAmount,
    }
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Fila "texto a la izquierda, importe a la derecha".
fn row(ui: &mut Ui, label: &str, amount: &str, strong: bool) {
    let size = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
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

fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .stroke(Stroke::new(1.0, theme::line_color(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(15.0));
            ui.separator();
            add(ui);
        });
}

/// Bloque de indicador: título chico y cifra grande.
fn kpi(ui: &mut Ui, title: &str, value: &str, note: Option<&str>) {
    Frame::new()
        .stroke(Stroke::new(1.0, theme::line_color(ui)))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(66.0);
            ui.label(RichText::new(title).color(theme::weak_text(ui)));
            ui.label(RichText::new(value).strong().size(20.0));
            if let Some(n) = note {
                ui.label(RichText::new(n).color(theme::weak_text(ui)).small());
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn summary_ui(
    ui: &mut Ui,
    lang: Lang,
    settings: &Settings,
    entries: &[FinanceEntry],
    order_list: &[Order],
    catalog: &[Product],
    stock: &[StockItem],
    period: Period,
    summary: &Summary,
) {
    let nf = &settings.number_format;
    let cur = &settings.currency;
    let money = |v: f64| format_money(v, cur, nf);

    // --- Indicadores
    ui.columns(4, |cols| {
        kpi(
            &mut cols[0],
            lang.t(Key::FinGross),
            &money(summary.gross()),
            Some(lang.t(Key::FinGrossShort)),
        );
        kpi(
            &mut cols[1],
            lang.t(Key::FinTotalExpenses),
            &money(summary.total_expenses()),
            None,
        );
        kpi(
            &mut cols[2],
            lang.t(Key::FinNet),
            &money(summary.net()),
            Some(&format!(
                "{}: {}",
                lang.t(Key::FinMargin),
                margin_text(summary, nf)
            )),
        );
        kpi(
            &mut cols[3],
            lang.t(Key::FinReceivable),
            &money(summary.receivable),
            None,
        );
    });
    widgets::note(ui, lang.t(Key::FinGrossNote));
    widgets::note(ui, lang.t(Key::FinNetNote));
    let reference = finance::orders_reference_cost(order_list, catalog, stock, period);
    if reference > 0.0 {
        widgets::note(
            ui,
            &format!("{}: {}", lang.t(Key::FinRefCost), money(reference)),
        );
    }
    ui.add_space(8.0);

    // --- Tortas
    let income_slices = vec![
        Slice {
            label: lang.tf(
                Key::FinOrdersCollected,
                &[&summary.orders_count.to_string()],
            ),
            value: summary.orders_income,
            amount_text: money(summary.orders_income),
        },
        Slice {
            label: lang.t(Key::FinManualSales).to_owned(),
            value: summary.manual_sales,
            amount_text: money(summary.manual_sales),
        },
        Slice {
            label: lang.t(Key::FinOtherIncome).to_owned(),
            value: summary.other_income,
            amount_text: money(summary.other_income),
        },
    ];
    let expense_slices = vec![
        Slice {
            label: lang.t(Key::FinStockPurchases).to_owned(),
            value: summary.stock_purchases,
            amount_text: money(summary.stock_purchases),
        },
        Slice {
            label: lang.t(Key::FinOperating).to_owned(),
            value: summary.operating,
            amount_text: money(summary.operating),
        },
        Slice {
            label: lang.t(Key::FinOtherExpenses).to_owned(),
            value: summary.other_expenses,
            amount_text: money(summary.other_expenses),
        },
    ];
    ui.columns(2, |cols| {
        panel(&mut cols[0], lang.t(Key::FinPieIncome), |ui| {
            charts::pie(ui, 110.0, &income_slices, lang.t(Key::FinNoChartData));
        });
        panel(&mut cols[1], lang.t(Key::FinPieExpense), |ui| {
            charts::pie(ui, 110.0, &expense_slices, lang.t(Key::FinNoChartData));
        });
    });
    ui.add_space(8.0);

    // --- Líneas
    let by = match period {
        Period::Month(..) => lang.t(Key::FinLineByDay),
        _ => lang.t(Key::FinLineByMonth),
    };
    let title = format!("{} ({by})", lang.t(Key::FinLineTitle));
    panel(ui, &title, |ui| {
        let points = finance::series(entries, order_list, period);
        if points.is_empty() {
            let key = if matches!(period, Period::Day(_)) {
                Key::FinNoChart
            } else {
                Key::FinNoChartData
            };
            widgets::note(ui, lang.t(key));
        } else {
            charts::line_chart(
                ui,
                170.0,
                &points,
                lang.t(Key::FinColIncome),
                lang.t(Key::FinColExpenses),
                &money,
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.t(Key::FinLegendIncome));
                ui.add_space(12.0);
                ui.label(lang.t(Key::FinLegendExpense));
            });
        }
    });
}

fn origin_text(lang: Lang, o: Origin) -> String {
    match o {
        Origin::Order(n) => lang.tf(Key::FinOriginOrder, &[&n.to_string()]),
        Origin::Deposit(n) => lang.tf(Key::FinOriginDeposit, &[&n.to_string()]),
        Origin::Entry(c) => lang.t(category_key(c)).to_owned(),
    }
}

/// «Cierre de caja»: detalle completo de entradas y salidas del período.
fn cash_close_ui(
    ui: &mut Ui,
    lang: Lang,
    settings: &Settings,
    entries: &[FinanceEntry],
    order_list: &[Order],
    period: Period,
    summary: &Summary,
) {
    let nf = &settings.number_format;
    let cur = &settings.currency;
    let money = |v: f64| format_money(v, cur, nf);

    ui.label(
        RichText::new(lang.t(Key::FinCashDetail))
            .strong()
            .size(15.0),
    );
    ui.separator();
    let list = finance::movements(entries, order_list, period);
    if list.is_empty() {
        widgets::note(ui, lang.t(Key::FinNoMovements));
    } else {
        egui::ScrollArea::horizontal()
            .id_salt("fin_cash_scroll")
            .show(ui, |ui| {
                egui::Grid::new("fin_cash_grid")
                    .striped(true)
                    .min_col_width(70.0)
                    .show(ui, |ui| {
                        let right = Layout::right_to_left(Align::Center);
                        ui.strong(lang.t(Key::FinColDate));
                        ui.strong(lang.t(Key::FinColType));
                        ui.strong(lang.t(Key::FinColOrigin));
                        ui.strong(lang.t(Key::FinColDescription));
                        ui.with_layout(right, |ui| {
                            ui.strong(lang.t(Key::FinColAmount));
                        });
                        ui.end_row();
                        for m in &list {
                            ui.label(orders::display_date(&m.date));
                            let (kind, sign) = match m.flow {
                                Flow::In => (Key::FinCashEntries, "+"),
                                Flow::Out => (Key::FinCashExits, "−"),
                            };
                            ui.label(lang.t(kind));
                            ui.label(origin_text(lang, m.origin));
                            let resp = ui
                                .scope(|ui| {
                                    ui.set_max_width(320.0);
                                    ui.add(egui::Label::new(&m.description).truncate());
                                })
                                .response;
                            if !m.description.is_empty() {
                                resp.on_hover_text(&m.description);
                            }
                            ui.with_layout(right, |ui| {
                                ui.label(format!("{sign} {}", money(m.amount)));
                            });
                            ui.end_row();
                        }
                    });
            });
    }
    ui.add_space(8.0);
    ui.separator();
    row(
        ui,
        lang.t(Key::FinTotalIn),
        &money(summary.total_income()),
        false,
    );
    row(
        ui,
        lang.t(Key::FinTotalOut),
        &money(summary.total_expenses()),
        false,
    );
    ui.separator();
    row(ui, lang.t(Key::FinCashBalance), &money(summary.net()), true);
    row(
        ui,
        lang.t(Key::FinReceivable),
        &money(summary.receivable),
        false,
    );
    widgets::note(ui, lang.t(Key::FinCashNote));
}

fn margin_text(s: &Summary, nf: &NumberFormat) -> String {
    s.margin()
        .map(|m| format!("{} %", format_number(m, 1, nf)))
        .unwrap_or_else(|| "-".to_owned())
}

impl FinanceView {
    fn init(&mut self) {
        if !self.ready {
            let t = today();
            self.year = t.year();
            self.month = t.month();
            self.day = t;
            self.day_text = orders::display_date(&orders::iso_date(t));
            self.ready = true;
        }
    }

    fn period(&self) -> Period {
        match self.mode {
            Mode::All => Period::All,
            Mode::Year => Period::Year(self.year),
            Mode::Month => Period::Month(self.year, self.month),
            Mode::Day => Period::Day(self.day),
        }
    }

    /// Dibuja el módulo. Devuelve `true` si los datos cambiaron (hay que guardar).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        order_list: &[Order],
        catalog: &[Product],
        stock: &[StockItem],
        entries: &mut Vec<FinanceEntry>,
    ) -> bool {
        self.init();
        let mut changed = false;
        let nf = &settings.number_format;
        let cur = &settings.currency;

        widgets::section_title(ui, lang.t(Key::SecFinance));

        // --- Barra: período + alta
        let mut open_new = false;
        ui.horizontal_wrapped(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            let btn =
                Button::image_and_text(icons::image(Icon::Plus, tint, 16.0), lang.t(Key::FinNew));
            if ui.add(btn).clicked() {
                open_new = true;
            }
            if self.cash_close {
                if ui.button(lang.t(Key::FinBack)).clicked() {
                    self.cash_close = false;
                }
            } else if ui.button(lang.t(Key::FinCashButton)).clicked() {
                self.cash_close = true;
            }
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t(Key::FinPeriod)).color(theme::weak_text(ui)));
            let mode_name = |m: Mode| match m {
                Mode::All => Key::FinPeriodAll,
                Mode::Year => Key::FinPeriodYear,
                Mode::Month => Key::FinPeriodMonth,
                Mode::Day => Key::FinPeriodDay,
            };
            ComboBox::from_id_salt("fin_period_mode")
                .selected_text(lang.t(mode_name(self.mode)))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for m in [Mode::All, Mode::Year, Mode::Month, Mode::Day] {
                        ui.selectable_value(&mut self.mode, m, lang.t(mode_name(m)));
                    }
                });
            match self.mode {
                Mode::All => {}
                Mode::Year => {
                    ui.add(egui::DragValue::new(&mut self.year).range(1900..=2200));
                }
                Mode::Month => {
                    ui.add(egui::DragValue::new(&mut self.year).range(1900..=2200));
                    ComboBox::from_id_salt("fin_period_month")
                        .selected_text(lang.t(month_key(self.month)))
                        .width(130.0)
                        .show_ui(ui, |ui| {
                            for m in 1..=12u32 {
                                ui.selectable_value(&mut self.month, m, lang.t(month_key(m)));
                            }
                        });
                }
                Mode::Day => {
                    let r = ui.add(
                        TextEdit::singleline(&mut self.day_text)
                            .hint_text(lang.t(Key::FinDayHint))
                            .desired_width(110.0)
                            .char_limit(10),
                    );
                    if r.changed() {
                        match orders::parse_date(&self.day_text) {
                            Some(d) => {
                                self.day = d;
                                self.day_invalid = false;
                            }
                            None => self.day_invalid = true,
                        }
                    }
                    if !r.has_focus() && self.day_invalid {
                        self.day_text = orders::display_date(&orders::iso_date(self.day));
                        self.day_invalid = false;
                    }
                }
            }
        });
        ui.add_space(6.0);

        if open_new {
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: EntryDraft::blank(&orders::iso_date(today())),
                editing: None,
                errors: Vec::new(),
                focus: true,
            });
        }

        let period = self.period();
        let summary = finance::summarize(entries, order_list, period);

        egui::ScrollArea::vertical()
            .id_salt("finance_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // --- Formulario y confirmación (arriba, donde se ven al instante)
                changed |= self.form_and_delete(ui, lang, settings, entries);

                if self.mode == Mode::Day && self.day_invalid {
                    widgets::note(ui, lang.t(Key::FinDayInvalid));
                }
                if summary.is_empty() {
                    widgets::note(ui, lang.t(Key::FinNoData));
                    ui.add_space(6.0);
                }

                if self.cash_close {
                    cash_close_ui(ui, lang, settings, entries, order_list, period, &summary);
                    return;
                }
                summary_ui(
                    ui, lang, settings, entries, order_list, catalog, stock, period, &summary,
                );
                ui.add_space(10.0);

                // --- Resumen por mes (todo el historial o un año)
                if matches!(self.mode, Mode::All | Mode::Year) {
                    monthly_ui(ui, lang, cur, nf, entries, order_list, period);
                    ui.add_space(10.0);
                }

                // --- Registros manuales
                changed |= self.entries_ui(ui, lang, settings, entries, period);
            });
        changed
    }

    /// Formulario de alta / edición y confirmación de eliminación.
    fn form_and_delete(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        entries: &mut Vec<FinanceEntry>,
    ) -> bool {
        let mut changed = false;
        let nf = &settings.number_format;

        if let Some(mut form) = self.form.take() {
            match form_ui(ui, lang, &mut form, &settings.currency) {
                FormAction::None => self.form = Some(form),
                FormAction::Cancel => {}
                FormAction::Save => match form.draft.build(nf) {
                    Ok(entry) => {
                        finance::upsert(entries, form.editing, entry);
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

        if let Some(id) = self.pending_delete {
            let label = entries.iter().find(|e| e.id == id).map(|e| {
                format!(
                    "«{}» ({})",
                    if e.description.is_empty() {
                        lang.t(category_key(e.category))
                    } else {
                        e.description.as_str()
                    },
                    orders::display_date(&e.date)
                )
            });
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
                                    lang.tf(Key::FinDeleteConfirm, &[&label])
                                ))
                                .strong(),
                            );
                            ui.horizontal(|ui| {
                                confirm = ui.button(lang.t(Key::BtnDelete)).clicked();
                                cancel = ui.button(lang.t(Key::BtnCancel)).clicked();
                            });
                        });
                    if confirm {
                        if finance::remove(entries, id) {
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
        changed
    }

    /// Listado de registros manuales del período, con búsqueda y filtro por tipo.
    fn entries_ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        entries: &mut [FinanceEntry],
        period: Period,
    ) -> bool {
        let nf = &settings.number_format;
        let cur = &settings.currency;

        ui.label(RichText::new(lang.t(Key::FinEntries)).strong().size(15.0));
        ui.separator();

        let total_in_period = entries.iter().filter(|e| period.contains(&e.date)).count();
        ui.horizontal_wrapped(|ui| {
            let tint = ui.visuals().widgets.inactive.fg_stroke.color;
            ui.add(icons::image(Icon::Search, tint, 16.0));
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(lang.t(Key::FinSearchHint))
                    .desired_width(240.0),
            );
            if !self.search.is_empty()
                && icons::button(ui, Icon::Close, lang.t(Key::StockClearSearch)).clicked()
            {
                self.search.clear();
            }
            ui.add_space(8.0);
            let name = |k: Option<bool>| match k {
                None => Key::FinKindAll,
                Some(true) => Key::FinKindIncome,
                Some(false) => Key::FinKindExpense,
            };
            ComboBox::from_id_salt("fin_kind_filter")
                .selected_text(lang.t(name(self.kind)))
                .width(130.0)
                .show_ui(ui, |ui| {
                    for k in [None, Some(true), Some(false)] {
                        ui.selectable_value(&mut self.kind, k, lang.t(name(k)));
                    }
                });
        });

        if entries.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::FinEmpty));
            return false;
        }

        let mut visible: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                period.contains(&e.date)
                    && finance::matches(e, &self.search)
                    && self.kind.is_none_or(|k| e.category.is_income() == k)
            })
            .map(|(i, _)| i)
            .collect();
        visible.sort_by(|&a, &b| {
            entries[b]
                .date
                .cmp(&entries[a].date)
                .then(entries[b].id.cmp(&entries[a].id))
        });
        widgets::note(
            ui,
            &lang.tf(
                Key::FinCount,
                &[&visible.len().to_string(), &total_in_period.to_string()],
            ),
        );
        if visible.is_empty() {
            ui.add_space(4.0);
            widgets::note(ui, lang.t(Key::FinNoResults));
            return false;
        }

        let mut edit_req: Option<usize> = None;
        let mut delete_req: Option<u32> = None;
        egui::ScrollArea::horizontal()
            .id_salt("fin_entries_scroll")
            .show(ui, |ui| {
                egui::Grid::new("fin_entries_grid")
                    .striped(true)
                    .min_col_width(60.0)
                    .show(ui, |ui| {
                        let right = Layout::right_to_left(Align::Center);
                        ui.strong(lang.t(Key::FinColDate));
                        ui.strong(lang.t(Key::FinColCategory));
                        ui.strong(lang.t(Key::FinColDescription));
                        ui.with_layout(right, |ui| {
                            ui.strong(lang.t(Key::FinColAmount));
                        });
                        ui.strong(lang.t(Key::StockColActions));
                        ui.end_row();

                        for &idx in &visible {
                            let e = &entries[idx];
                            ui.label(orders::display_date(&e.date));
                            ui.label(lang.t(category_key(e.category)));
                            let resp = ui
                                .scope(|ui| {
                                    ui.set_max_width(320.0);
                                    ui.add(egui::Label::new(&e.description).truncate());
                                })
                                .response;
                            if !e.description.is_empty() {
                                resp.on_hover_text(&e.description);
                            }
                            let sign = if e.category.is_income() { "+" } else { "−" };
                            ui.with_layout(right, |ui| {
                                ui.label(format!("{sign} {}", format_money(e.amount, cur, nf)));
                            });
                            ui.horizontal(|ui| {
                                if icons::button(ui, Icon::Edit, lang.t(Key::BtnEdit)).clicked() {
                                    edit_req = Some(idx);
                                }
                                if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete)).clicked()
                                {
                                    delete_req = Some(e.id);
                                }
                            });
                            ui.end_row();
                        }
                    });
            });

        if let Some(idx) = edit_req {
            let e = &entries[idx];
            self.pending_delete = None;
            self.form = Some(FormState {
                draft: EntryDraft::from_entry(e, nf),
                editing: Some(e.id),
                errors: Vec::new(),
                focus: true,
            });
        }
        if let Some(id) = delete_req {
            self.form = None;
            self.pending_delete = Some(id);
        }
        false
    }
}

fn monthly_ui(
    ui: &mut Ui,
    lang: Lang,
    cur: &Currency,
    nf: &NumberFormat,
    entries: &[FinanceEntry],
    order_list: &[Order],
    period: Period,
) {
    ui.label(RichText::new(lang.t(Key::FinMonthly)).strong().size(15.0));
    ui.separator();
    let rows = finance::monthly(entries, order_list, period);
    if rows.is_empty() {
        widgets::note(ui, lang.t(Key::FinNoData));
        return;
    }
    egui::ScrollArea::horizontal()
        .id_salt("fin_monthly_scroll")
        .show(ui, |ui| {
            egui::Grid::new("fin_monthly_grid")
                .striped(true)
                .min_col_width(90.0)
                .show(ui, |ui| {
                    let right = Layout::right_to_left(Align::Center);
                    ui.strong(lang.t(Key::FinColMonth));
                    for k in [
                        Key::FinColIncome,
                        Key::FinColExpenses,
                        Key::FinColGross,
                        Key::FinColNet,
                    ] {
                        ui.with_layout(right, |ui| {
                            ui.strong(lang.t(k));
                        });
                    }
                    ui.end_row();
                    for r in &rows {
                        ui.label(format!("{} {}", lang.t(month_key(r.month)), r.year));
                        for v in [
                            r.summary.total_income(),
                            r.summary.total_expenses(),
                            r.summary.gross(),
                            r.summary.net(),
                        ] {
                            ui.with_layout(right, |ui| {
                                ui.label(format_money(v, cur, nf));
                            });
                        }
                        ui.end_row();
                    }
                });
        });
}

fn form_ui(ui: &mut Ui, lang: Lang, f: &mut FormState, cur: &Currency) -> FormAction {
    let mut action = FormAction::None;
    let focus = std::mem::take(&mut f.focus);

    Frame::new()
        .stroke(Stroke::new(1.0, theme::strong_line(ui)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if f.editing.is_some() {
                Key::FinFormEdit
            } else {
                Key::FinFormNew
            };
            ui.label(RichText::new(lang.t(title)).strong());
            ui.separator();

            let mut enter = false;
            let amount_label = if cur.symbol.is_empty() {
                lang.t(Key::FinColAmount).to_owned()
            } else {
                format!("{} ({})", lang.t(Key::FinColAmount), cur.symbol)
            };
            egui::Grid::new("fin_form").num_columns(2).show(ui, |ui| {
                let d = &mut f.draft;
                ui.label(lang.t(Key::FinColCategory));
                ComboBox::from_id_salt("fin_form_category")
                    .selected_text(lang.t(category_key(d.category)))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for c in Category::ALL {
                            ui.selectable_value(&mut d.category, c, lang.t(category_key(c)));
                        }
                    });
                ui.end_row();

                ui.label(lang.t(Key::FinColDate));
                let r = ui.add(
                    TextEdit::singleline(&mut d.date)
                        .hint_text(lang.t(Key::FinDayHint))
                        .desired_width(120.0)
                        .char_limit(10),
                );
                enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                ui.end_row();

                ui.label(lang.t(Key::FinColDescription));
                let r = ui.add(
                    TextEdit::singleline(&mut d.description)
                        .desired_width(360.0)
                        .char_limit(finance::DESCRIPTION_MAX),
                );
                if focus {
                    r.request_focus();
                }
                enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                ui.end_row();

                ui.label(amount_label);
                let r = ui.add(
                    TextEdit::singleline(&mut d.amount)
                        .desired_width(140.0)
                        .char_limit(20),
                );
                enter |= r.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                ui.end_row();
            });

            for e in &f.errors {
                ui.label(RichText::new(format!("[!] {}", lang.t(draft_error_key(*e)))).strong());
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
