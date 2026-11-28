//! Calculadora de ganancia / simulador de gastos: costos base, gastos y recargos estimados,
//! precio de venta (sugerido o fijo), margen y ganancia esperada. Los escenarios se pueden
//! guardar. Sin dependencias de UI ni de disco.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::products::{MARGIN_MAX, Product};
use super::settings::{MAX_DECIMALS, NumberFormat};
use super::stock::{AMOUNT_MAX, StockItem, edit_text, fold, parse_amount};

pub const NAME_MAX: usize = 80;
pub const LABEL_MAX: usize = 80;
pub const MAX_LINES: usize = 100;
pub const MAX_EXTRAS: usize = 50;
pub const MAX_SCENARIOS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtraKind {
    /// Monto fijo que se suma al costo del lote.
    #[default]
    Fixed,
    /// Porcentaje del costo base.
    PercentOfCost,
    /// Porcentaje del precio de venta (comisiones, impuestos): se descuenta de lo cobrado.
    PercentOfPrice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PricingMode {
    /// Margen deseado sobre el costo.
    #[default]
    TargetMarkup,
    /// Margen deseado sobre el precio de venta.
    TargetMargin,
    /// Precio de venta por unidad ingresado a mano.
    FixedPrice,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CostLine {
    pub label: String,
    pub quantity: f64,
    pub unit_cost: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Extra {
    pub label: String,
    pub kind: ExtraKind,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scenario {
    pub id: u32,
    pub name: String,
    /// Unidades que rinde (o vende) el costo total.
    pub units: f64,
    pub lines: Vec<CostLine>,
    pub extras: Vec<Extra>,
    pub mode: PricingMode,
    /// Margen (%) o precio por unidad, según `mode`.
    pub value: f64,
}

impl Default for Scenario {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            units: 1.0,
            lines: Vec::new(),
            extras: Vec::new(),
            mode: PricingMode::default(),
            value: 0.0,
        }
    }
}

/// Resultado de la simulación (importes del lote y por unidad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calc {
    pub base_cost: f64,
    pub fixed_extras: f64,
    pub cost_percent_extras: f64,
    pub total_cost: f64,
    pub unit_cost: f64,
    /// Precio de venta por unidad (sugerido o fijo).
    pub price: f64,
    /// Comisiones / impuestos sobre el precio, por unidad.
    pub price_fees: f64,
    pub profit_unit: f64,
    pub profit_total: f64,
    pub revenue: f64,
    /// Ganancia sobre el costo, en %.
    pub markup: Option<f64>,
    /// Ganancia sobre el precio, en %.
    pub margin: Option<f64>,
    /// Precio por unidad con ganancia 0.
    pub break_even: f64,
}

impl Scenario {
    /// `None` si no se puede calcular (unidades en 0, o porcentajes que suman 100 % o más).
    pub fn calculate(&self) -> Option<Calc> {
        if self.units <= 0.0 || self.units.is_nan() {
            return None;
        }
        let base_cost: f64 = self.lines.iter().map(|l| l.quantity * l.unit_cost).sum();
        let sum_of = |kind: ExtraKind| -> f64 {
            self.extras
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.value)
                .sum()
        };
        let fixed_extras = sum_of(ExtraKind::Fixed);
        let cost_percent_extras = base_cost * sum_of(ExtraKind::PercentOfCost) / 100.0;
        let p = sum_of(ExtraKind::PercentOfPrice) / 100.0;
        if p >= 1.0 {
            return None;
        }
        let total_cost = base_cost + fixed_extras + cost_percent_extras;
        let unit_cost = total_cost / self.units;
        let price = match self.mode {
            PricingMode::TargetMarkup => unit_cost * (1.0 + self.value / 100.0) / (1.0 - p),
            PricingMode::TargetMargin => {
                let d = 1.0 - p - self.value / 100.0;
                if d <= 0.0 {
                    return None;
                }
                unit_cost / d
            }
            PricingMode::FixedPrice => self.value,
        };
        let price_fees = price * p;
        let profit_unit = price - price_fees - unit_cost;
        let calc = Calc {
            base_cost,
            fixed_extras,
            cost_percent_extras,
            total_cost,
            unit_cost,
            price,
            price_fees,
            profit_unit,
            profit_total: profit_unit * self.units,
            revenue: price * self.units,
            markup: (unit_cost > 0.0).then(|| profit_unit / unit_cost * 100.0),
            margin: (price > 0.0).then(|| profit_unit / price * 100.0),
            break_even: unit_cost / (1.0 - p),
        };
        let finite = [
            calc.base_cost,
            calc.total_cost,
            calc.unit_cost,
            calc.price,
            calc.profit_unit,
            calc.profit_total,
            calc.revenue,
            calc.break_even,
        ]
        .iter()
        .all(|v| v.is_finite());
        finite.then_some(calc)
    }
}

fn truncate_chars(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s.chars().take(max).collect();
    }
}

fn clean(v: f64, max: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, max)
    } else {
        0.0
    }
}

fn first_free(used: &HashSet<u32>) -> u32 {
    (1..=u32::MAX)
        .find(|n| !used.contains(n))
        .unwrap_or(u32::MAX)
}

fn next_id(items: &[Scenario]) -> u32 {
    let used: HashSet<u32> = items.iter().map(|s| s.id).collect();
    let candidate = items
        .iter()
        .map(|s| s.id)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    if used.contains(&candidate) {
        first_free(&used)
    } else {
        candidate
    }
}

/// Repara datos cargados de disco.
pub fn sanitize(items: &mut Vec<Scenario>) {
    items.truncate(MAX_SCENARIOS);
    for s in items.iter_mut() {
        truncate_chars(&mut s.name, NAME_MAX);
        s.units = clean(s.units, AMOUNT_MAX);
        if s.units <= 0.0 {
            s.units = 1.0;
        }
        s.lines.truncate(MAX_LINES);
        for l in &mut s.lines {
            truncate_chars(&mut l.label, LABEL_MAX);
            l.quantity = clean(l.quantity, AMOUNT_MAX);
            l.unit_cost = clean(l.unit_cost, AMOUNT_MAX);
        }
        s.extras.truncate(MAX_EXTRAS);
        for e in &mut s.extras {
            truncate_chars(&mut e.label, LABEL_MAX);
            e.value = clean(
                e.value,
                if e.kind == ExtraKind::Fixed {
                    AMOUNT_MAX
                } else {
                    MARGIN_MAX
                },
            );
        }
        s.value = clean(
            s.value,
            if s.mode == PricingMode::FixedPrice {
                AMOUNT_MAX
            } else {
                MARGIN_MAX
            },
        );
    }
    let mut used = HashSet::new();
    let mut to_fix = Vec::new();
    for (i, s) in items.iter().enumerate() {
        if s.id == 0 || !used.insert(s.id) {
            to_fix.push(i);
        }
    }
    for i in to_fix {
        let n = first_free(&used);
        used.insert(n);
        items[i].id = n;
    }
    items.sort_by_key(|s| s.id);
}

/// Guarda el escenario; si ya existe uno con el mismo nombre (sin distinguir mayúsculas ni
/// tildes) lo reemplaza. Devuelve `None` si se alcanzó el máximo de escenarios.
pub fn upsert_by_name(items: &mut Vec<Scenario>, mut s: Scenario) -> Option<u32> {
    let key = fold(&s.name);
    match items.iter().position(|x| fold(&x.name) == key) {
        Some(pos) => {
            s.id = items[pos].id;
            items[pos] = s;
            Some(items[pos].id)
        }
        None => {
            if items.len() >= MAX_SCENARIOS {
                return None;
            }
            s.id = next_id(items);
            let id = s.id;
            items.push(s);
            Some(id)
        }
    }
}

pub fn remove(items: &mut Vec<Scenario>, id: u32) -> bool {
    let before = items.len();
    items.retain(|s| s.id != id);
    items.len() != before
}

// --------------------------------------------------------------- formulario

#[derive(Clone, Debug, PartialEq, Default)]
pub struct LineDraft {
    pub label: String,
    pub quantity: String,
    pub unit_cost: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ExtraDraft {
    pub label: String,
    pub kind: ExtraKind,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcError {
    Units,
    LineQuantity,
    LineCost,
    ExtraValue,
    Value,
}

/// Valores en crudo (texto) de la calculadora.
#[derive(Clone, Debug, PartialEq)]
pub struct CalcDraft {
    pub name: String,
    pub units: String,
    pub lines: Vec<LineDraft>,
    pub extras: Vec<ExtraDraft>,
    pub mode: PricingMode,
    pub markup: String,
    pub margin: String,
    pub price: String,
}

impl Default for CalcDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            units: "1".to_owned(),
            lines: Vec::new(),
            extras: Vec::new(),
            mode: PricingMode::TargetMarkup,
            markup: "30".to_owned(),
            margin: "25".to_owned(),
            price: "0".to_owned(),
        }
    }
}

/// Número de un campo: vacío = 0; inválido o fuera de rango = 0 y se marca el error.
fn num(text: &str, max: f64, nf: &NumberFormat, bad: &mut bool) -> f64 {
    if text.trim().is_empty() {
        return 0.0;
    }
    match parse_amount(text, nf) {
        Some(v) if (0.0..=max).contains(&v) => {
            let f = 10f64.powi(MAX_DECIMALS as i32);
            (v * f).round() / f
        }
        _ => {
            *bad = true;
            0.0
        }
    }
}

impl CalcDraft {
    pub fn from_scenario(s: &Scenario, nf: &NumberFormat) -> Self {
        let mut d = Self {
            name: s.name.clone(),
            units: edit_text(s.units, nf),
            lines: s
                .lines
                .iter()
                .map(|l| LineDraft {
                    label: l.label.clone(),
                    quantity: edit_text(l.quantity, nf),
                    unit_cost: edit_text(l.unit_cost, nf),
                })
                .collect(),
            extras: s
                .extras
                .iter()
                .map(|e| ExtraDraft {
                    label: e.label.clone(),
                    kind: e.kind,
                    value: edit_text(e.value, nf),
                })
                .collect(),
            mode: s.mode,
            ..Self::default()
        };
        let v = edit_text(s.value, nf);
        match s.mode {
            PricingMode::TargetMarkup => d.markup = v,
            PricingMode::TargetMargin => d.margin = v,
            PricingMode::FixedPrice => d.price = v,
        }
        d
    }

    pub fn add_blank_line(&mut self) {
        if self.lines.len() < MAX_LINES {
            self.lines.push(LineDraft {
                label: String::new(),
                quantity: "1".to_owned(),
                unit_cost: "0".to_owned(),
            });
        }
    }

    pub fn add_extra(&mut self) {
        if self.extras.len() < MAX_EXTRAS {
            self.extras.push(ExtraDraft {
                value: "0".to_owned(),
                ..ExtraDraft::default()
            });
        }
    }

    /// Costo base tomado de un elemento de Stock (su precio unitario o de costo).
    pub fn add_stock_item(&mut self, item: &StockItem, nf: &NumberFormat) {
        if self.lines.len() < MAX_LINES {
            self.lines.push(LineDraft {
                label: item.name.clone(),
                quantity: "1".to_owned(),
                unit_cost: edit_text(item.unit_price, nf),
            });
        }
    }

    /// Costo base tomado de un producto (costo de sus insumos con los precios actuales).
    pub fn add_product(&mut self, p: &Product, stock: &[StockItem], nf: &NumberFormat) {
        if self.lines.len() < MAX_LINES {
            self.lines.push(LineDraft {
                label: p.name.clone(),
                quantity: "1".to_owned(),
                unit_cost: edit_text(p.cost(stock).total, nf),
            });
        }
    }

    /// Interpreta lo escrito. Los valores inválidos cuentan como 0 y se informan en la lista.
    pub fn parse(&self, nf: &NumberFormat) -> (Scenario, Vec<CalcError>) {
        let mut errors = Vec::new();

        let mut bad = false;
        let units = num(&self.units, AMOUNT_MAX, nf, &mut bad);
        if bad || units <= 0.0 {
            errors.push(CalcError::Units);
        }

        let (mut bad_qty, mut bad_cost) = (false, false);
        let lines: Vec<CostLine> = self
            .lines
            .iter()
            .map(|l| {
                let mut label = l.label.trim().to_owned();
                truncate_chars(&mut label, LABEL_MAX);
                CostLine {
                    label,
                    quantity: num(&l.quantity, AMOUNT_MAX, nf, &mut bad_qty),
                    unit_cost: num(&l.unit_cost, AMOUNT_MAX, nf, &mut bad_cost),
                }
            })
            .collect();
        if bad_qty {
            errors.push(CalcError::LineQuantity);
        }
        if bad_cost {
            errors.push(CalcError::LineCost);
        }

        let mut bad_extra = false;
        let extras: Vec<Extra> = self
            .extras
            .iter()
            .map(|e| {
                let mut label = e.label.trim().to_owned();
                truncate_chars(&mut label, LABEL_MAX);
                let max = if e.kind == ExtraKind::Fixed {
                    AMOUNT_MAX
                } else {
                    MARGIN_MAX
                };
                Extra {
                    label,
                    kind: e.kind,
                    value: num(&e.value, max, nf, &mut bad_extra),
                }
            })
            .collect();
        if bad_extra {
            errors.push(CalcError::ExtraValue);
        }

        let mut bad_value = false;
        let value = match self.mode {
            PricingMode::TargetMarkup => num(&self.markup, MARGIN_MAX, nf, &mut bad_value),
            PricingMode::TargetMargin => num(&self.margin, MARGIN_MAX, nf, &mut bad_value),
            PricingMode::FixedPrice => num(&self.price, AMOUNT_MAX, nf, &mut bad_value),
        };
        if bad_value {
            errors.push(CalcError::Value);
        }

        let mut name = self.name.trim().to_owned();
        truncate_chars(&mut name, NAME_MAX);
        (
            Scenario {
                id: 0,
                name,
                units,
                lines,
                extras,
                mode: self.mode,
                value,
            },
            errors,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn es() -> NumberFormat {
        NumberFormat::default()
    }

    fn scenario(mode: PricingMode, value: f64) -> Scenario {
        Scenario {
            units: 10.0,
            lines: vec![
                CostLine {
                    label: "Harina".into(),
                    quantity: 2.0,
                    unit_cost: 300.0,
                },
                CostLine {
                    label: "Manteca".into(),
                    quantity: 1.0,
                    unit_cost: 400.0,
                },
            ],
            extras: vec![
                Extra {
                    label: "Envases".into(),
                    kind: ExtraKind::Fixed,
                    value: 100.0,
                },
                Extra {
                    label: "Merma".into(),
                    kind: ExtraKind::PercentOfCost,
                    value: 10.0,
                },
            ],
            mode,
            value,
            ..Scenario::default()
        }
    }

    #[test]
    fn markup_pricing() {
        // base 1000, fijo 100, 10 % de 1000 = 100 → costo 1200 → 120 por unidad.
        let c = scenario(PricingMode::TargetMarkup, 50.0)
            .calculate()
            .unwrap();
        assert_eq!(
            (c.base_cost, c.fixed_extras, c.cost_percent_extras),
            (1000.0, 100.0, 100.0)
        );
        assert_eq!((c.total_cost, c.unit_cost), (1200.0, 120.0));
        assert!((c.price - 180.0).abs() < 1e-9);
        assert!((c.profit_unit - 60.0).abs() < 1e-9);
        assert!((c.profit_total - 600.0).abs() < 1e-9);
        assert!((c.markup.unwrap() - 50.0).abs() < 1e-9);
        assert!((c.margin.unwrap() - 100.0 / 3.0).abs() < 1e-9);
        assert_eq!(c.break_even, 120.0);
        assert!((c.revenue - 1800.0).abs() < 1e-9);
    }

    #[test]
    fn price_percent_fees_reduce_profit() {
        let mut s = scenario(PricingMode::TargetMarkup, 50.0);
        s.extras.push(Extra {
            label: "Comisión".into(),
            kind: ExtraKind::PercentOfPrice,
            value: 20.0,
        });
        let c = s.calculate().unwrap();
        // precio = 120 * 1.5 / 0.8 = 225; comisión 45; ganancia 225-45-120 = 60.
        assert!((c.price - 225.0).abs() < 1e-9);
        assert!((c.price_fees - 45.0).abs() < 1e-9);
        assert!((c.profit_unit - 60.0).abs() < 1e-9);
        assert!((c.break_even - 150.0).abs() < 1e-9);
    }

    #[test]
    fn margin_on_price_and_fixed_price() {
        let c = scenario(PricingMode::TargetMargin, 20.0)
            .calculate()
            .unwrap();
        assert!((c.price - 150.0).abs() < 1e-9);
        assert!((c.margin.unwrap() - 20.0).abs() < 1e-9);
        let c = scenario(PricingMode::FixedPrice, 100.0)
            .calculate()
            .unwrap();
        assert!((c.profit_unit + 20.0).abs() < 1e-9); // pérdida
        assert!(c.markup.unwrap() < 0.0);
    }

    #[test]
    fn impossible_cases_return_none() {
        let mut s = scenario(PricingMode::TargetMarkup, 10.0);
        s.units = 0.0;
        assert!(s.calculate().is_none());
        let mut s = scenario(PricingMode::TargetMargin, 60.0);
        s.extras.push(Extra {
            kind: ExtraKind::PercentOfPrice,
            value: 40.0,
            ..Extra::default()
        });
        assert!(s.calculate().is_none()); // 60 + 40 = 100 %
        let mut s = scenario(PricingMode::TargetMarkup, 10.0);
        s.extras.push(Extra {
            kind: ExtraKind::PercentOfPrice,
            value: 100.0,
            ..Extra::default()
        });
        assert!(s.calculate().is_none());
        // Sin costos: precio 0 y márgenes indefinidos, sin fallar.
        let c = Scenario::default().calculate().unwrap();
        assert_eq!((c.price, c.markup, c.margin), (0.0, None, None));
    }

    #[test]
    fn draft_parses_and_reports_errors() {
        let nf = es();
        let mut d = CalcDraft::default();
        d.add_blank_line();
        d.lines[0].label = " Harina ".into();
        d.lines[0].quantity = "2,5".into();
        d.lines[0].unit_cost = "1.000".into();
        d.add_extra();
        d.extras[0].kind = ExtraKind::PercentOfCost;
        d.extras[0].value = "10".into();
        d.units = "5".into();
        let (s, errs) = d.parse(&nf);
        assert!(errs.is_empty());
        assert_eq!(s.lines[0].quantity, 2.5);
        assert_eq!(s.lines[0].unit_cost, 1000.0);
        assert_eq!(s.calculate().unwrap().total_cost, 2750.0);

        d.units = "0".into();
        d.lines[0].quantity = "x".into();
        d.lines[0].unit_cost = "-1".into();
        d.extras[0].value = "abc".into();
        d.markup = "1e3".into();
        let (_, errs) = d.parse(&nf);
        assert_eq!(
            errs,
            vec![
                CalcError::Units,
                CalcError::LineQuantity,
                CalcError::LineCost,
                CalcError::ExtraValue,
                CalcError::Value
            ]
        );
    }

    #[test]
    fn draft_roundtrip_and_sources() {
        let nf = es();
        let mut s = scenario(PricingMode::TargetMargin, 20.0);
        s.name = "Torta".into();
        let (back, errs) = CalcDraft::from_scenario(&s, &nf).parse(&nf);
        assert!(errs.is_empty());
        assert_eq!(back, s);

        let stock = vec![StockItem {
            number: 1,
            name: "Azúcar".into(),
            unit_price: 1890.5,
            ..StockItem::default()
        }];
        let prod = Product {
            number: 1,
            name: "Pan".into(),
            supplies: vec![super::super::products::SupplyUse {
                item_number: 1,
                quantity: 2.0,
            }],
            ..Product::default()
        };
        let mut d = CalcDraft::default();
        d.add_stock_item(&stock[0], &nf);
        d.add_product(&prod, &stock, &nf);
        let (s, _) = d.parse(&nf);
        assert_eq!(
            (s.lines[0].label.as_str(), s.lines[0].unit_cost),
            ("Azúcar", 1890.5)
        );
        assert_eq!(
            (s.lines[1].label.as_str(), s.lines[1].unit_cost),
            ("Pan", 3781.0)
        );
    }

    #[test]
    fn save_by_name_remove_and_sanitize() {
        let mut v = Vec::new();
        let mut a = scenario(PricingMode::TargetMarkup, 10.0);
        a.name = "Torta".into();
        assert_eq!(upsert_by_name(&mut v, a.clone()), Some(1));
        a.value = 99.0;
        a.name = "TORTA".into();
        assert_eq!(upsert_by_name(&mut v, a), Some(1));
        assert_eq!((v.len(), v[0].value), (1, 99.0));
        let mut b = scenario(PricingMode::FixedPrice, 5.0);
        b.name = "Pan".into();
        assert_eq!(upsert_by_name(&mut v, b), Some(2));
        assert!(remove(&mut v, 1));
        assert!(!remove(&mut v, 1));

        let mut bad = vec![
            Scenario {
                id: 0,
                units: f64::NAN,
                value: f64::INFINITY,
                lines: vec![CostLine {
                    quantity: -3.0,
                    unit_cost: f64::NAN,
                    ..CostLine::default()
                }],
                ..Scenario::default()
            },
            Scenario {
                id: 7,
                ..Scenario::default()
            },
            Scenario {
                id: 7,
                ..Scenario::default()
            },
        ];
        sanitize(&mut bad);
        assert_eq!(bad.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 2, 7]);
        let fixed = &bad[0];
        assert_eq!(
            (
                fixed.units,
                fixed.value,
                fixed.lines[0].quantity,
                fixed.lines[0].unit_cost
            ),
            (1.0, 0.0, 0.0, 0.0)
        );
    }
}
