// src/domain/finance.rs
//! Gastos y ganancias: registros manuales (ventas, otros ingresos, compras de stock, gastos),
//! períodos y resúmenes (ganancia bruta, neta, cierre de caja). Los ingresos por pedidos se
//! toman de `orders`. Sin dependencias de UI ni de disco.

use std::collections::{BTreeSet, HashSet};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use super::orders::{Order, display_date, iso_date, parse_date};
use super::settings::{MAX_DECIMALS, NumberFormat};
use super::stock::{AMOUNT_MAX, edit_text, parse_amount};

pub const DESCRIPTION_MAX: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Venta registrada a mano (fuera de Pedidos).
    #[default]
    Sales,
    OtherIncome,
    /// Costo directo: mercadería e insumos comprados.
    StockPurchase,
    Operating,
    Other,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Sales,
        Category::OtherIncome,
        Category::StockPurchase,
        Category::Operating,
        Category::Other,
    ];

    pub fn is_income(self) -> bool {
        matches!(self, Category::Sales | Category::OtherIncome)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FinanceEntry {
    pub id: u32,
    /// Fecha en formato `AAAA-MM-DD`.
    pub date: String,
    pub category: Category,
    pub description: String,
    /// Siempre positivo: el signo lo da la categoría.
    pub amount: f64,
}

/// Período a analizar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    All,
    Year(i32),
    Month(i32, u32),
    Day(NaiveDate),
}

impl Period {
    /// `true` si la fecha guardada (`AAAA-MM-DD`) cae dentro del período.
    pub fn contains(&self, iso: &str) -> bool {
        if matches!(self, Period::All) {
            return true;
        }
        let Some(d) = parse_date(iso) else {
            return false;
        };
        match *self {
            Period::All => true,
            Period::Year(y) => d.year() == y,
            Period::Month(y, m) => d.year() == y && d.month() == m,
            Period::Day(x) => d == x,
        }
    }
}

/// Resumen de un período.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Summary {
    /// Cobrado por pedidos (completados + señas).
    pub orders_income: f64,
    pub orders_count: usize,
    /// Saldo que falta cobrar de los pedidos del período.
    pub receivable: f64,
    pub manual_sales: f64,
    pub other_income: f64,
    pub stock_purchases: f64,
    pub operating: f64,
    pub other_expenses: f64,
}

impl Summary {
    pub fn sales(&self) -> f64 {
        self.orders_income + self.manual_sales
    }
    pub fn total_income(&self) -> f64 {
        self.sales() + self.other_income
    }
    pub fn total_expenses(&self) -> f64 {
        self.stock_purchases + self.operating + self.other_expenses
    }
    /// Ganancia bruta: todo lo cobrado (pedidos completados, señas, ventas e ingresos manuales).
    pub fn gross(&self) -> f64 {
        self.total_income()
    }
    /// Ganancia neta: bruta − gastos (reposición de stock, gastos fijos, varios y retiros).
    /// Coincide con el saldo de caja del período.
    pub fn net(&self) -> f64 {
        self.gross() - self.total_expenses()
    }
    /// Margen neto sobre la ganancia bruta, en %.
    pub fn margin(&self) -> Option<f64> {
        (self.gross() > 0.0).then(|| self.net() / self.gross() * 100.0)
    }
    pub fn is_empty(&self) -> bool {
        *self == Summary::default()
    }
}

pub fn summarize(entries: &[FinanceEntry], orders: &[Order], period: Period) -> Summary {
    let mut s = Summary::default();
    for e in entries.iter().filter(|e| period.contains(&e.date)) {
        match e.category {
            Category::Sales => s.manual_sales += e.amount,
            Category::OtherIncome => s.other_income += e.amount,
            Category::StockPurchase => s.stock_purchases += e.amount,
            Category::Operating => s.operating += e.amount,
            Category::Other => s.other_expenses += e.amount,
        }
    }
    for o in orders.iter().filter(|o| period.contains(&o.date)) {
        let c = o.collected();
        if c > 0.0 {
            s.orders_income += c;
            s.orders_count += 1;
        }
        s.receivable += o.balance();
    }
    s
}

/// Costo de referencia de los insumos de los pedidos no cancelados del período. Sólo
/// informativo: el gasto real se registra al reponer stock, así que no entra en la caja.
pub fn orders_reference_cost(
    orders: &[Order],
    products: &[super::products::Product],
    stock: &[super::stock::StockItem],
    period: Period,
) -> f64 {
    orders
        .iter()
        .filter(|o| period.contains(&o.date) && o.status != super::orders::OrderStatus::Cancelled)
        .map(|o| super::orders::reference_cost(o, products, stock))
        .sum()
}

// ------------------------------------------------------- movimientos y series

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    In,
    Out,
}

/// Origen de un movimiento de caja.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Pedido completado (se cobra el total).
    Order(u32),
    /// Seña de un pedido señado.
    Deposit(u32),
    /// Registro manual.
    Entry(Category),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Movement {
    /// `AAAA-MM-DD` (puede estar vacía en registros sin fecha).
    pub date: String,
    pub flow: Flow,
    pub origin: Origin,
    pub description: String,
    pub amount: f64,
}

/// Todas las entradas y salidas de caja del período, ordenadas por fecha.
pub fn movements(entries: &[FinanceEntry], orders: &[Order], period: Period) -> Vec<Movement> {
    let mut list = Vec::new();
    for o in orders.iter().filter(|o| period.contains(&o.date)) {
        let amount = o.collected();
        if amount <= 0.0 {
            continue;
        }
        let origin = if o.status == super::orders::OrderStatus::Completed {
            Origin::Order(o.number)
        } else {
            Origin::Deposit(o.number)
        };
        list.push(Movement {
            date: o.date.clone(),
            flow: Flow::In,
            origin,
            description: o.customer.clone(),
            amount,
        });
    }
    for e in entries.iter().filter(|e| period.contains(&e.date)) {
        list.push(Movement {
            date: e.date.clone(),
            flow: if e.category.is_income() {
                Flow::In
            } else {
                Flow::Out
            },
            origin: Origin::Entry(e.category),
            description: e.description.clone(),
            amount: e.amount,
        });
    }
    list.sort_by(|a, b| a.date.cmp(&b.date));
    list
}

/// Un punto de los gráficos de líneas.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesPoint {
    pub label: String,
    pub income: f64,
    pub expense: f64,
}

/// Máximo de meses que muestra la serie del período «todo».
pub const MAX_SERIES_MONTHS: usize = 36;

fn point(label: String, s: Summary) -> SeriesPoint {
    SeriesPoint {
        label,
        income: s.total_income(),
        expense: s.total_expenses(),
    }
}

/// Serie de ingresos y gastos: por mes en «año» y «todo» (últimos 36 meses seguidos con datos),
/// por día en «mes». Vacía en «día».
pub fn series(entries: &[FinanceEntry], orders: &[Order], period: Period) -> Vec<SeriesPoint> {
    match period {
        Period::Day(_) => Vec::new(),
        Period::Year(y) => (1..=12)
            .map(|m| {
                point(
                    m.to_string(),
                    summarize(entries, orders, Period::Month(y, m)),
                )
            })
            .collect(),
        Period::Month(y, m) => {
            let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) else {
                return Vec::new();
            };
            let mut day = first;
            let mut out = Vec::new();
            while day.month() == m {
                out.push(point(
                    day.day().to_string(),
                    summarize(entries, orders, Period::Day(day)),
                ));
                match day.succ_opt() {
                    Some(next) => day = next,
                    None => break,
                }
            }
            out
        }
        Period::All => {
            let months: Vec<(i32, u32)> = entries
                .iter()
                .map(|e| e.date.as_str())
                .chain(orders.iter().map(|o| o.date.as_str()))
                .filter_map(parse_date)
                .map(|d| (d.year(), d.month()))
                .collect();
            let (Some(&min), Some(&max)) = (months.iter().min(), months.iter().max()) else {
                return Vec::new();
            };
            let index = |(y, m): (i32, u32)| y * 12 + m as i32 - 1;
            let last = index(max);
            let first = index(min).max(last - (MAX_SERIES_MONTHS as i32 - 1));
            (first..=last)
                .map(|i| {
                    let (y, m) = (i.div_euclid(12), i.rem_euclid(12) as u32 + 1);
                    point(
                        format!("{m:02}/{:02}", y.rem_euclid(100)),
                        summarize(entries, orders, Period::Month(y, m)),
                    )
                })
                .collect()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonthRow {
    pub year: i32,
    pub month: u32,
    pub summary: Summary,
}

/// Resumen por mes de todos los meses con movimientos dentro de `period` (del más nuevo al
/// más viejo). Pensado para los períodos «todo» y «año».
pub fn monthly(entries: &[FinanceEntry], orders: &[Order], period: Period) -> Vec<MonthRow> {
    let months: BTreeSet<(i32, u32)> = entries
        .iter()
        .map(|e| e.date.as_str())
        .chain(orders.iter().map(|o| o.date.as_str()))
        .filter(|d| period.contains(d))
        .filter_map(parse_date)
        .map(|d| (d.year(), d.month()))
        .collect();
    months
        .into_iter()
        .rev()
        .map(|(year, month)| MonthRow {
            year,
            month,
            summary: summarize(entries, orders, Period::Month(year, month)),
        })
        .collect()
}

/// `true` si `query` aparece en la descripción (sin distinguir mayúsculas ni tildes).
pub fn matches(e: &FinanceEntry, query: &str) -> bool {
    let q = super::stock::fold(query);
    let mut terms = q.split_whitespace().peekable();
    if terms.peek().is_none() {
        return true;
    }
    let hay = format!(
        "{} {}",
        super::stock::fold(&e.description),
        display_date(&e.date)
    );
    terms.all(|t| hay.contains(t))
}

fn first_free(used: &HashSet<u32>) -> u32 {
    (1..=u32::MAX)
        .find(|n| !used.contains(n))
        .unwrap_or(u32::MAX)
}

fn next_id(entries: &[FinanceEntry]) -> u32 {
    let used: HashSet<u32> = entries.iter().map(|e| e.id).collect();
    let candidate = entries
        .iter()
        .map(|e| e.id)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    if used.contains(&candidate) {
        first_free(&used)
    } else {
        candidate
    }
}

/// Inserta o reemplaza un registro (asigna el id si es nuevo). Devuelve el id.
pub fn upsert(
    entries: &mut Vec<FinanceEntry>,
    editing: Option<u32>,
    mut entry: FinanceEntry,
) -> u32 {
    match editing.and_then(|id| entries.iter().position(|e| e.id == id)) {
        Some(pos) => {
            entry.id = entries[pos].id;
            entries[pos] = entry;
            entries[pos].id
        }
        None => {
            entry.id = next_id(entries);
            let id = entry.id;
            entries.push(entry);
            id
        }
    }
}

pub fn remove(entries: &mut Vec<FinanceEntry>, id: u32) -> bool {
    let before = entries.len();
    entries.retain(|e| e.id != id);
    entries.len() != before
}

/// Repara datos cargados de disco.
pub fn sanitize(entries: &mut [FinanceEntry]) {
    for e in entries.iter_mut() {
        if e.description.chars().count() > DESCRIPTION_MAX {
            e.description = e.description.chars().take(DESCRIPTION_MAX).collect();
        }
        e.amount = if e.amount.is_finite() {
            e.amount.clamp(0.0, AMOUNT_MAX)
        } else {
            0.0
        };
        match parse_date(&e.date) {
            Some(d) => e.date = iso_date(d),
            None => e.date.clear(),
        }
    }
    let mut used = HashSet::new();
    let mut to_fix = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.id == 0 || !used.insert(e.id) {
            to_fix.push(i);
        }
    }
    for i in to_fix {
        let n = first_free(&used);
        used.insert(n);
        entries[i].id = n;
    }
    entries.sort_by_key(|e| e.id);
}

// --------------------------------------------------------------- formulario

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Date,
    Amount,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct EntryDraft {
    pub category: Category,
    pub date: String,
    pub description: String,
    pub amount: String,
}

impl EntryDraft {
    /// Formulario vacío con la fecha de hoy (`AAAA-MM-DD`).
    pub fn blank(today: &str) -> Self {
        Self {
            date: display_date(today),
            ..Self::default()
        }
    }

    pub fn from_entry(e: &FinanceEntry, nf: &NumberFormat) -> Self {
        Self {
            category: e.category,
            date: display_date(&e.date),
            description: e.description.clone(),
            amount: edit_text(e.amount, nf),
        }
    }

    /// Valida y construye el registro (con `id` 0: lo asigna `upsert`).
    pub fn build(&self, nf: &NumberFormat) -> Result<FinanceEntry, Vec<DraftError>> {
        let mut errors = Vec::new();
        let date = match parse_date(&self.date) {
            Some(d) => iso_date(d),
            None => {
                errors.push(DraftError::Date);
                String::new()
            }
        };
        let amount = match parse_amount(&self.amount, nf) {
            Some(v) if v > 0.0 && v <= AMOUNT_MAX => {
                let f = 10f64.powi(MAX_DECIMALS as i32);
                (v * f).round() / f
            }
            _ => {
                errors.push(DraftError::Amount);
                0.0
            }
        };
        let mut description = self.description.trim().to_owned();
        if description.chars().count() > DESCRIPTION_MAX {
            description = description.chars().take(DESCRIPTION_MAX).collect();
        }
        if errors.is_empty() {
            Ok(FinanceEntry {
                id: 0,
                date,
                category: self.category,
                description,
                amount,
            })
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::orders::{OrderLine, OrderStatus};

    fn es() -> NumberFormat {
        NumberFormat::default()
    }

    fn entry(date: &str, category: Category, amount: f64) -> FinanceEntry {
        FinanceEntry {
            id: 0,
            date: date.into(),
            category,
            description: String::new(),
            amount,
        }
    }

    fn order(number: u32, date: &str, status: OrderStatus, total: f64, deposit: f64) -> Order {
        let mut o = Order::blank(number);
        o.date = date.into();
        o.status = status;
        o.deposit = deposit;
        o.lines.push(OrderLine {
            quantity: 1.0,
            unit_price: total,
            final_price: total,
            ..OrderLine::default()
        });
        o
    }

    fn sample() -> (Vec<FinanceEntry>, Vec<Order>) {
        let mut e = Vec::new();
        for (d, c, a) in [
            ("2026-11-02", Category::StockPurchase, 3000.0),
            ("2026-11-10", Category::Operating, 1000.0),
            ("2026-11-12", Category::Other, 200.0),
            ("2026-11-15", Category::Sales, 500.0),
            ("2026-11-20", Category::OtherIncome, 100.0),
            ("2026-10-05", Category::StockPurchase, 700.0),
        ] {
            upsert(&mut e, None, entry(d, c, a));
        }
        let o = vec![
            order(1, "2026-11-03", OrderStatus::Completed, 10000.0, 0.0),
            order(2, "2026-11-04", OrderStatus::Deposit, 6000.0, 2000.0),
            order(3, "2026-11-05", OrderStatus::Cancelled, 9999.0, 0.0),
            order(4, "2026-10-01", OrderStatus::Completed, 4000.0, 0.0),
            order(5, "2026-11-06", OrderStatus::Pending, 800.0, 0.0),
        ];
        (e, o)
    }

    #[test]
    fn november_summary() {
        let (e, o) = sample();
        let s = summarize(&e, &o, Period::Month(2026, 11));
        assert_eq!(s.orders_income, 12000.0);
        assert_eq!(s.orders_count, 2);
        assert_eq!(s.receivable, 4000.0 + 800.0);
        assert_eq!(s.sales(), 12500.0);
        assert_eq!(s.total_income(), 12600.0);
        assert_eq!(s.total_expenses(), 4200.0);
        assert_eq!(s.gross(), 12600.0);
        assert_eq!(s.net(), 8400.0);
        assert!((s.margin().unwrap() - 8400.0 / 12600.0 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn periods_filter_dates() {
        let (e, o) = sample();
        assert!(Period::Day(NaiveDate::from_ymd_opt(2026, 11, 3).unwrap()).contains("2026-11-03"));
        assert_eq!(
            summarize(
                &e,
                &o,
                Period::Day(NaiveDate::from_ymd_opt(2026, 11, 3).unwrap())
            )
            .orders_income,
            10000.0
        );
        let year = summarize(&e, &o, Period::Year(2026));
        let all = summarize(&e, &o, Period::All);
        assert_eq!(year, all);
        assert_eq!(year.orders_income, 16000.0);
        assert_eq!(year.stock_purchases, 3700.0);
        assert!(summarize(&e, &o, Period::Year(2025)).is_empty());
        assert!(!Period::Year(2026).contains(""));
    }

    #[test]
    fn monthly_rows_newest_first() {
        let (e, o) = sample();
        let rows = monthly(&e, &o, Period::All);
        assert_eq!(
            rows.iter().map(|r| (r.year, r.month)).collect::<Vec<_>>(),
            [(2026, 11), (2026, 10)]
        );
        assert_eq!(rows[1].summary.net(), 4000.0 - 700.0);
        let total: f64 = rows.iter().map(|r| r.summary.net()).sum();
        assert_eq!(total, summarize(&e, &o, Period::All).net());
        assert_eq!(monthly(&e, &o, Period::Year(2025)).len(), 0);
    }

    #[test]
    fn draft_validates_and_builds() {
        let nf = es();
        let mut d = EntryDraft::blank("2026-11-26");
        assert_eq!(d.date, "26/11/2026");
        assert_eq!(d.build(&nf), Err(vec![DraftError::Amount]));
        d.amount = "1.250,5".into();
        d.date = "32/1/2026".into();
        assert_eq!(d.build(&nf), Err(vec![DraftError::Date]));
        d.date = "5/1/2026".into();
        d.description = "  Harina  ".into();
        d.category = Category::StockPurchase;
        let e = d.build(&nf).unwrap();
        assert_eq!(
            (e.date.as_str(), e.amount, e.description.as_str()),
            ("2026-01-05", 1250.5, "Harina")
        );
        assert_eq!(EntryDraft::from_entry(&e, &nf).build(&nf).unwrap(), e);
        for bad in ["0", "-1", "abc"] {
            d.amount = bad.into();
            assert!(d.build(&nf).is_err(), "{bad}");
        }
    }

    #[test]
    fn upsert_remove_and_sanitize() {
        let mut v = Vec::new();
        let a = upsert(&mut v, None, entry("2026-11-01", Category::Sales, 1.0));
        let b = upsert(&mut v, None, entry("2026-11-02", Category::Sales, 2.0));
        assert_eq!((a, b), (1, 2));
        upsert(&mut v, Some(1), entry("2026-11-09", Category::Other, 5.0));
        assert_eq!(v[0].id, 1);
        assert_eq!(v[0].amount, 5.0);
        assert!(remove(&mut v, 2));
        assert!(!remove(&mut v, 2));

        let mut bad = vec![
            FinanceEntry {
                id: 0,
                amount: f64::NAN,
                date: "x".into(),
                ..FinanceEntry::default()
            },
            FinanceEntry {
                id: 3,
                amount: -4.0,
                date: "5/1/2026".into(),
                ..FinanceEntry::default()
            },
            FinanceEntry {
                id: 3,
                ..FinanceEntry::default()
            },
        ];
        sanitize(&mut bad);
        assert_eq!(bad.iter().map(|e| e.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(bad.iter().all(|e| e.amount == 0.0));
        assert_eq!(bad.iter().find(|e| e.id == 3).unwrap().date, "2026-01-05");
    }

    #[test]
    fn search_and_categories() {
        let mut e = entry("2026-11-02", Category::Operating, 1.0);
        e.description = "Alquiler del local".into();
        assert!(matches(&e, "ALQUILER local"));
        assert!(matches(&e, "02/11"));
        assert!(!matches(&e, "luz"));
        assert!(Category::Sales.is_income() && Category::OtherIncome.is_income());
        assert!(!Category::StockPurchase.is_income() && !Category::Other.is_income());
    }

    #[test]
    fn movements_list_every_in_and_out_sorted() {
        let (e, o) = sample();
        let m = movements(&e, &o, Period::Month(2026, 11));
        let ins: f64 = m
            .iter()
            .filter(|x| x.flow == Flow::In)
            .map(|x| x.amount)
            .sum();
        let outs: f64 = m
            .iter()
            .filter(|x| x.flow == Flow::Out)
            .map(|x| x.amount)
            .sum();
        let s = summarize(&e, &o, Period::Month(2026, 11));
        assert_eq!(ins, s.total_income());
        assert_eq!(outs, s.total_expenses());
        assert!(m.windows(2).all(|w| w[0].date <= w[1].date));
        assert!(m.iter().any(|x| x.origin == Origin::Order(1)));
        assert!(m.iter().any(|x| x.origin == Origin::Deposit(2)));
        assert!(!m.iter().any(|x| x.origin == Origin::Order(3)));
    }

    #[test]
    fn series_by_month_day_and_all() {
        let (e, o) = sample();
        let year = series(&e, &o, Period::Year(2026));
        assert_eq!(year.len(), 12);
        assert_eq!(year[10].income, 12600.0);
        assert_eq!(year[10].expense, 4200.0);
        let month = series(&e, &o, Period::Month(2026, 11));
        assert_eq!(month.len(), 30);
        assert_eq!(month[2].income, 10000.0);
        let all = series(&e, &o, Period::All);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].label, "10/26");
        assert!(
            series(
                &e,
                &o,
                Period::Day(NaiveDate::from_ymd_opt(2026, 11, 3).unwrap())
            )
            .is_empty()
        );
        assert!(series(&[], &[], Period::All).is_empty());
    }

    #[test]
    fn net_equals_gross_minus_all_expenses() {
        let (e, o) = sample();
        let s = summarize(&e, &o, Period::All);
        assert_eq!(s.net(), s.gross() - s.total_expenses());
    }
}
