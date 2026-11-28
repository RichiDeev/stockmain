//! Tabla de ejemplo que refleja formato numérico, moneda, columnas y densidad.

use eframe::egui::{self, Ui};

use crate::domain::Settings;
use crate::domain::format::{format_money, format_quantity};
use crate::i18n::{Key, Lang};

struct Row {
    name: Key,
    code: &'static str,
    category: Key,
    unit: Key,
    stock: f64,
    min_stock: f64,
    price: f64,
    unit_cost: f64,
    supplies_cost: f64,
    expiry: &'static str,
}

const ROWS: [Row; 3] = [
    Row {
        name: Key::SampleName1,
        code: "INS-001",
        category: Key::SampleCat1,
        unit: Key::UnitKg,
        stock: 1250.5,
        min_stock: 200.0,
        price: 1890.5,
        unit_cost: 1620.0,
        supplies_cost: 0.0,
        expiry: "2027-03-15",
    },
    Row {
        name: Key::SampleName2,
        code: "PRO-014",
        category: Key::SampleCat2,
        unit: Key::UnitUnit,
        stock: 48.0,
        min_stock: 20.0,
        price: 3250.0,
        unit_cost: 2100.75,
        supplies_cost: 1875.25,
        expiry: "2026-12-05",
    },
    Row {
        name: Key::SampleName3,
        code: "INS-007",
        category: Key::SampleCat1,
        unit: Key::UnitL,
        stock: 96.25,
        min_stock: 30.0,
        price: 2480.0,
        unit_cost: 2210.4,
        supplies_cost: 0.0,
        expiry: "2027-08-30",
    },
];

pub fn show(ui: &mut Ui, lang: Lang, s: &Settings) {
    let c = &s.columns;
    let nf = &s.number_format;
    let cur = &s.currency;

    egui::ScrollArea::horizontal()
        .id_salt("preview_scroll")
        .show(ui, |ui| {
            egui::Grid::new("preview_grid")
                .striped(true)
                .min_col_width(60.0)
                .show(ui, |ui| {
                    let right = egui::Align::RIGHT;
                    let head = |ui: &mut Ui, k: Key| {
                        ui.strong(lang.t(k));
                    };
                    let head_r = |ui: &mut Ui, k: Key| {
                        ui.with_layout(egui::Layout::right_to_left(right), |ui| {
                            ui.strong(lang.t(k));
                        });
                    };

                    if c.code {
                        head(ui, Key::ColCode);
                    }
                    head(ui, Key::ColName);
                    if c.category {
                        head(ui, Key::ColCategory);
                    }
                    if c.unit {
                        head(ui, Key::ColUnit);
                    }
                    head_r(ui, Key::ColStock);
                    if c.min_stock {
                        head_r(ui, Key::ColMinStock);
                    }
                    if c.price {
                        head_r(ui, Key::ColPrice);
                    }
                    if c.unit_cost {
                        head_r(ui, Key::ColUnitCost);
                    }
                    if c.supplies_cost {
                        head_r(ui, Key::ColSuppliesCost);
                    }
                    if c.expiry {
                        head(ui, Key::ColExpiry);
                    }
                    ui.end_row();

                    for r in &ROWS {
                        let num = |ui: &mut Ui, text: String| {
                            ui.with_layout(egui::Layout::right_to_left(right), |ui| {
                                ui.label(text);
                            });
                        };
                        if c.code {
                            ui.label(r.code);
                        }
                        ui.label(lang.t(r.name));
                        if c.category {
                            ui.label(lang.t(r.category));
                        }
                        if c.unit {
                            ui.label(lang.t(r.unit));
                        }
                        num(ui, format_quantity(r.stock, nf));
                        if c.min_stock {
                            num(ui, format_quantity(r.min_stock, nf));
                        }
                        if c.price {
                            num(ui, format_money(r.price, cur, nf));
                        }
                        if c.unit_cost {
                            num(ui, format_money(r.unit_cost, cur, nf));
                        }
                        if c.supplies_cost {
                            let text = if r.supplies_cost > 0.0 {
                                format_money(r.supplies_cost, cur, nf)
                            } else {
                                "-".to_owned()
                            };
                            num(ui, text);
                        }
                        if c.expiry {
                            ui.label(r.expiry);
                        }
                        ui.end_row();
                    }
                });
        });
}
