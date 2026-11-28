//! Calculadora de ganancia / simulador de gastos: costos base (escritos o tomados de Stock y
//! Productos), gastos y recargos estimados, precio sugerido o fijo, margen y ganancia
//! esperada. Los escenarios se guardan y se cargan.

use eframe::egui::{
    self, Align, ComboBox, Frame, Layout, Margin, Response, RichText, Stroke, TextEdit, Ui, Vec2,
};

use crate::domain::Settings;
use crate::domain::calculator::{
    self, Calc, CalcDraft, CalcError, ExtraKind, MAX_EXTRAS, MAX_LINES, NAME_MAX, PricingMode,
    Scenario,
};
use crate::domain::format::{format_money, format_number};
use crate::domain::products::{self, Product};
use crate::domain::settings::{Currency, NumberFormat};
use crate::domain::stock::{self, StockItem, parse_amount};
use crate::i18n::{Key, Lang};
use crate::ui::icons::{self, Icon};
use crate::ui::{theme, widgets};

/// Ancho mínimo para mostrar entradas y resultados lado a lado.
const WIDE: f32 = 860.0;

#[derive(Default)]
pub struct CalculatorView {
    draft: CalcDraft,
    stock_filter: String,
    product_filter: String,
    message: Option<Key>,
    pending_delete: Option<u32>,
}

/// Lo interpretado en este cuadro a partir de lo escrito.
struct Parsed {
    scenario: Scenario,
    errors: Vec<CalcError>,
    calc: Option<Calc>,
}

fn error_key(e: CalcError) -> Key {
    match e {
        CalcError::Units => Key::ErrCalcUnits,
        CalcError::LineQuantity => Key::ErrCalcLineQty,
        CalcError::LineCost => Key::ErrCalcLineCost,
        CalcError::ExtraValue => Key::ErrCalcExtra,
        CalcError::Value => Key::ErrCalcValue,
    }
}

fn kind_key(k: ExtraKind) -> Key {
    match k {
        ExtraKind::Fixed => Key::CalcKindFixed,
        ExtraKind::PercentOfCost => Key::CalcKindPctCost,
        ExtraKind::PercentOfPrice => Key::CalcKindPctPrice,
    }
}

fn percent(v: Option<f64>, nf: &NumberFormat) -> String {
    v.map(|m| format!("{} %", format_number(m, 1, nf)))
        .unwrap_or_else(|| "-".to_owned())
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

fn text_field(ui: &mut Ui, text: &mut String, width: f32, limit: usize) -> Response {
    ui.add(
        TextEdit::singleline(text)
            .desired_width(width)
            .char_limit(limit),
    )
}

impl CalculatorView {
    /// Dibuja el módulo. Devuelve `true` si los escenarios guardados cambiaron.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        stock_items: &[StockItem],
        catalog: &[Product],
        scenarios: &mut Vec<Scenario>,
    ) -> bool {
        let nf = &settings.number_format;
        let (scenario, errors) = self.draft.parse(nf);
        let calc = scenario.calculate();
        let parsed = Parsed {
            scenario,
            errors,
            calc,
        };
        let mut changed = false;

        widgets::section_title(ui, lang.t(Key::SecCalculator));
        widgets::note(ui, lang.t(Key::CalcIntro));
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("calculator_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width();
                if avail >= WIDE {
                    let gap = 16.0;
                    let left = (avail * 0.58).floor();
                    let right = avail - left - gap - 16.0;
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(left, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left);
                                self.inputs_ui(ui, lang, settings, stock_items, catalog, &parsed);
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            Vec2::new(right, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(right);
                                changed |= self.results_ui(ui, lang, settings, scenarios, &parsed);
                            },
                        );
                    });
                } else {
                    self.inputs_ui(ui, lang, settings, stock_items, catalog, &parsed);
                    ui.add_space(10.0);
                    changed |= self.results_ui(ui, lang, settings, scenarios, &parsed);
                }
            });
        changed
    }

    fn inputs_ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        stock_items: &[StockItem],
        catalog: &[Product],
        parsed: &Parsed,
    ) {
        let nf = &settings.number_format;
        let cur = &settings.currency;

        // --- Costos base
        panel(ui, lang.t(Key::CalcCostsTitle), |ui| {
            if self.draft.lines.is_empty() {
                widgets::note(ui, lang.t(Key::CalcNoLines));
            } else {
                let mut remove_idx: Option<usize> = None;
                egui::Grid::new("calc_lines").striped(true).show(ui, |ui| {
                    ui.strong(lang.t(Key::CalcLineLabel));
                    ui.strong(lang.t(Key::CalcLineQty));
                    ui.strong(lang.t(Key::CalcLineUnit));
                    ui.strong(lang.t(Key::CalcLineSubtotal));
                    ui.label("");
                    ui.end_row();
                    for (i, l) in self.draft.lines.iter_mut().enumerate() {
                        text_field(ui, &mut l.label, 150.0, calculator::LABEL_MAX);
                        text_field(ui, &mut l.quantity, 70.0, 20);
                        text_field(ui, &mut l.unit_cost, 90.0, 20);
                        let sub = match (
                            parse_amount(&l.quantity, nf),
                            parse_amount(&l.unit_cost, nf),
                        ) {
                            (Some(q), Some(u)) => format_money(q * u, cur, nf),
                            _ => "-".to_owned(),
                        };
                        ui.label(sub);
                        if icons::button(ui, Icon::Close, lang.t(Key::CalcLineRemove)).clicked() {
                            remove_idx = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = remove_idx {
                    self.draft.lines.remove(i);
                }
            }

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if self.draft.lines.len() < MAX_LINES
                    && ui.button(lang.t(Key::CalcAddLine)).clicked()
                {
                    self.draft.add_blank_line();
                }
                self.stock_picker(ui, lang, cur, nf, stock_items);
                self.product_picker(ui, lang, cur, nf, stock_items, catalog);
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(lang.t(Key::CalcUnits));
                text_field(ui, &mut self.draft.units, 80.0, 20);
            });
            widgets::note(ui, lang.t(Key::CalcUnitsHint));
        });
        ui.add_space(8.0);

        // --- Gastos y recargos
        panel(ui, lang.t(Key::CalcExtrasTitle), |ui| {
            if self.draft.extras.is_empty() {
                widgets::note(ui, lang.t(Key::CalcNoExtras));
            } else {
                let mut remove_idx: Option<usize> = None;
                egui::Grid::new("calc_extras").striped(true).show(ui, |ui| {
                    ui.strong(lang.t(Key::CalcExtraLabel));
                    ui.strong(lang.t(Key::CalcExtraKind));
                    ui.strong(lang.t(Key::CalcExtraValue));
                    ui.label("");
                    ui.end_row();
                    for (i, e) in self.draft.extras.iter_mut().enumerate() {
                        text_field(ui, &mut e.label, 150.0, calculator::LABEL_MAX);
                        ComboBox::from_id_salt(("calc_extra_kind", i))
                            .selected_text(lang.t(kind_key(e.kind)))
                            .width(170.0)
                            .show_ui(ui, |ui| {
                                for k in [
                                    ExtraKind::Fixed,
                                    ExtraKind::PercentOfCost,
                                    ExtraKind::PercentOfPrice,
                                ] {
                                    ui.selectable_value(&mut e.kind, k, lang.t(kind_key(k)));
                                }
                            });
                        text_field(ui, &mut e.value, 90.0, 20);
                        if icons::button(ui, Icon::Close, lang.t(Key::CalcExtraRemove)).clicked() {
                            remove_idx = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = remove_idx {
                    self.draft.extras.remove(i);
                }
            }
            ui.add_space(6.0);
            if self.draft.extras.len() < MAX_EXTRAS
                && ui.button(lang.t(Key::CalcAddExtra)).clicked()
            {
                self.draft.add_extra();
            }
            widgets::note(ui, lang.t(Key::CalcExtraHint));
        });
        ui.add_space(8.0);

        // --- Precio de venta
        panel(ui, lang.t(Key::CalcPricingTitle), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(
                    &mut self.draft.mode,
                    PricingMode::TargetMarkup,
                    lang.t(Key::CalcModeMarkup),
                );
                ui.selectable_value(
                    &mut self.draft.mode,
                    PricingMode::TargetMargin,
                    lang.t(Key::CalcModeMargin),
                );
                ui.selectable_value(
                    &mut self.draft.mode,
                    PricingMode::FixedPrice,
                    lang.t(Key::CalcModePrice),
                );
            });
            ui.add_space(4.0);
            let (label, field) = match self.draft.mode {
                PricingMode::TargetMarkup => (Key::CalcValueMarkup, &mut self.draft.markup),
                PricingMode::TargetMargin => (Key::CalcValueMargin, &mut self.draft.margin),
                PricingMode::FixedPrice => (Key::CalcValuePrice, &mut self.draft.price),
            };
            ui.horizontal(|ui| {
                ui.label(lang.t(label));
                text_field(ui, field, 110.0, 20);
            });
        });

        for e in &parsed.errors {
            ui.label(RichText::new(format!("[!] {}", lang.t(error_key(*e)))).strong());
        }
    }

    fn stock_picker(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        cur: &Currency,
        nf: &NumberFormat,
        stock_items: &[StockItem],
    ) {
        let mut add: Option<usize> = None;
        ComboBox::from_id_salt("calc_from_stock")
            .selected_text(lang.t(Key::CalcFromStock))
            .width(190.0)
            .show_ui(ui, |ui| {
                if stock_items.is_empty() {
                    widgets::note(ui, lang.t(Key::CalcNoStock));
                    return;
                }
                ui.add(
                    TextEdit::singleline(&mut self.stock_filter)
                        .hint_text(lang.t(Key::CalcPickerFilter))
                        .desired_width(260.0),
                );
                let mut shown = 0;
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for (i, it) in stock_items
                            .iter()
                            .enumerate()
                            .filter(|(_, it)| stock::matches(it, &self.stock_filter))
                        {
                            let text = format!(
                                "#{} {} — {}",
                                it.number,
                                it.name,
                                format_money(it.unit_price, cur, nf)
                            );
                            if ui.selectable_label(false, text).clicked() {
                                add = Some(i);
                                ui.close();
                            }
                            shown += 1;
                        }
                    });
                if shown == 0 {
                    widgets::note(ui, lang.t(Key::CalcNoMatches));
                }
            });
        if let Some(i) = add {
            self.draft.add_stock_item(&stock_items[i], nf);
            self.stock_filter.clear();
        }
    }

    fn product_picker(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        cur: &Currency,
        nf: &NumberFormat,
        stock_items: &[StockItem],
        catalog: &[Product],
    ) {
        let mut add: Option<usize> = None;
        ComboBox::from_id_salt("calc_from_product")
            .selected_text(lang.t(Key::CalcFromProduct))
            .width(210.0)
            .show_ui(ui, |ui| {
                if catalog.is_empty() {
                    widgets::note(ui, lang.t(Key::CalcNoProducts));
                    return;
                }
                ui.add(
                    TextEdit::singleline(&mut self.product_filter)
                        .hint_text(lang.t(Key::CalcPickerFilter))
                        .desired_width(260.0),
                );
                let mut shown = 0;
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for (i, p) in catalog
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| products::matches(p, &self.product_filter))
                        {
                            let text = format!(
                                "#{} {} — {}",
                                p.number,
                                p.name,
                                format_money(p.cost(stock_items).total, cur, nf)
                            );
                            if ui.selectable_label(false, text).clicked() {
                                add = Some(i);
                                ui.close();
                            }
                            shown += 1;
                        }
                    });
                if shown == 0 {
                    widgets::note(ui, lang.t(Key::CalcNoMatches));
                }
            });
        if let Some(i) = add {
            self.draft.add_product(&catalog[i], stock_items, nf);
            self.product_filter.clear();
        }
    }

    /// Resultado y escenarios guardados. Devuelve `true` si cambiaron los escenarios.
    fn results_ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &Settings,
        scenarios: &mut Vec<Scenario>,
        parsed: &Parsed,
    ) -> bool {
        let nf = &settings.number_format;
        let cur = &settings.currency;
        let mut changed = false;

        panel(ui, lang.t(Key::CalcResults), |ui| match &parsed.calc {
            None => widgets::note(ui, lang.t(Key::CalcImpossible)),
            Some(c) => {
                let m = |v: f64| format_money(v, cur, nf);
                row(ui, lang.t(Key::CalcBaseCost), &m(c.base_cost), false);
                row(ui, lang.t(Key::CalcFixedExtras), &m(c.fixed_extras), false);
                row(
                    ui,
                    lang.t(Key::CalcPctCostExtras),
                    &m(c.cost_percent_extras),
                    false,
                );
                row(ui, lang.t(Key::CalcTotalCost), &m(c.total_cost), true);
                row(ui, lang.t(Key::CalcUnitCost), &m(c.unit_cost), false);
                ui.separator();
                let price_key = if self.draft.mode == PricingMode::FixedPrice {
                    Key::CalcPriceFixed
                } else {
                    Key::CalcPriceSuggested
                };
                row(ui, lang.t(price_key), &m(c.price), true);
                if c.price_fees > 0.0 {
                    row(ui, lang.t(Key::CalcPriceFees), &m(c.price_fees), false);
                }
                row(ui, lang.t(Key::CalcProfitUnit), &m(c.profit_unit), true);
                ui.separator();
                row(ui, lang.t(Key::CalcProfitTotal), &m(c.profit_total), true);
                row(ui, lang.t(Key::CalcRevenue), &m(c.revenue), false);
                row(ui, lang.t(Key::CalcMarkup), &percent(c.markup, nf), false);
                row(ui, lang.t(Key::CalcMargin), &percent(c.margin, nf), false);
                row(ui, lang.t(Key::CalcBreakEven), &m(c.break_even), false);
            }
        });
        ui.add_space(8.0);

        // --- Escenarios guardados
        panel(ui, lang.t(Key::CalcScenarios), |ui| {
            ui.horizontal_wrapped(|ui| {
                text_field(ui, &mut self.draft.name, 180.0, NAME_MAX)
                    .on_hover_text(lang.t(Key::CalcScenarioName));
                if ui.button(lang.t(Key::CalcSave)).clicked() {
                    self.message = if parsed.scenario.name.is_empty() {
                        Some(Key::ErrCalcName)
                    } else if !parsed.errors.is_empty() {
                        Some(Key::ErrCalcFix)
                    } else if calculator::upsert_by_name(scenarios, parsed.scenario.clone())
                        .is_none()
                    {
                        Some(Key::ErrCalcMax)
                    } else {
                        changed = true;
                        None
                    };
                }
                if ui.button(lang.t(Key::CalcClear)).clicked() {
                    self.draft = CalcDraft::default();
                    self.message = None;
                }
            });
            widgets::note(ui, lang.t(Key::CalcSaveHint));
            if let Some(k) = self.message {
                ui.label(RichText::new(format!("[!] {}", lang.t(k))).strong());
            }
            ui.add_space(4.0);

            if let Some(id) = self.pending_delete {
                match scenarios
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| format!("«{}»", s.name))
                {
                    None => self.pending_delete = None,
                    Some(label) => {
                        ui.label(
                            RichText::new(format!(
                                "[!] {}",
                                lang.tf(Key::CalcDeleteConfirm, &[&label])
                            ))
                            .strong(),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(lang.t(Key::BtnDelete)).clicked() {
                                if calculator::remove(scenarios, id) {
                                    changed = true;
                                }
                                self.pending_delete = None;
                            }
                            if ui.button(lang.t(Key::BtnCancel)).clicked() {
                                self.pending_delete = None;
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
            }

            if scenarios.is_empty() {
                widgets::note(ui, lang.t(Key::CalcNoScenarios));
            }
            let mut load: Option<usize> = None;
            let mut delete: Option<u32> = None;
            for (i, s) in scenarios.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(lang.t(Key::CalcLoad)).clicked() {
                        load = Some(i);
                    }
                    if icons::button(ui, Icon::Trash, lang.t(Key::BtnDelete)).clicked() {
                        delete = Some(s.id);
                    }
                    ui.add(egui::Label::new(&s.name).truncate())
                        .on_hover_text(&s.name);
                });
            }
            if let Some(i) = load {
                self.draft = CalcDraft::from_scenario(&scenarios[i], nf);
                self.message = None;
            }
            if let Some(id) = delete {
                self.pending_delete = Some(id);
            }
        });
        changed
    }
}
