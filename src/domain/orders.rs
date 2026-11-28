// src/domain/orders.rs
//! Pedidos: cliente, fecha, uno o más productos (con cantidad, precio unitario y precio
//! final por línea), ajuste, seña y estado. Incluye columnas personalizadas, formulario
//! validado, búsqueda y totales (base para ingresos). Sin dependencias de UI ni de disco.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use super::finance::{Category, FinanceEntry};
use super::products::{Product, QtyDiscount, best_percent};
use super::settings::{MAX_DECIMALS, NumberFormat};
use super::stock::{AMOUNT_MAX, StockItem, edit_text, fold, parse_amount};

pub const CUSTOMER_MAX: usize = 120;
pub const LINE_NAME_MAX: usize = 120;
pub const CUSTOM_VALUE_MAX: usize = 200;
pub const COLUMN_NAME_MAX: usize = 40;
pub const MAX_CUSTOM_COLUMNS: usize = 12;
pub const MAX_LINES: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    /// También recibe los pedidos "en preparación" de versiones anteriores.
    #[default]
    #[serde(alias = "in_progress")]
    Pending,
    AwaitingConfirmation,
    Deposit,
    /// También recibe los pedidos "listo" y "entregado" de versiones anteriores.
    #[serde(alias = "ready", alias = "delivered")]
    Completed,
    Cancelled,
}

impl OrderStatus {
    pub const ALL: [OrderStatus; 5] = [
        OrderStatus::Pending,
        OrderStatus::AwaitingConfirmation,
        OrderStatus::Deposit,
        OrderStatus::Completed,
        OrderStatus::Cancelled,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnKind {
    #[default]
    Text,
    Number,
}

/// Columna opcional definida por el usuario.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomColumn {
    pub id: u32,
    pub name: String,
    pub kind: ColumnKind,
}

/// Qué columnas muestra la planilla.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderLayout {
    pub show_date: bool,
    pub show_products: bool,
    pub show_total: bool,
    pub custom: Vec<CustomColumn>,
}

impl Default for OrderLayout {
    fn default() -> Self {
        Self {
            show_date: true,
            show_products: true,
            show_total: true,
            custom: Vec::new(),
        }
    }
}

/// Línea de un pedido. El nombre y el precio quedan fijados al momento de agregarla:
/// cambiar el producto después no altera los pedidos ya cargados.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OrderLine {
    /// "Nro producto" de origen (0 = línea sin producto, p. ej. pedidos migrados).
    pub product_number: u32,
    pub name: String,
    pub quantity: f64,
    pub unit_price: f64,
    /// `cantidad × precio unitario`, salvo que se haya fijado a mano.
    pub final_price: f64,
    pub final_manual: bool,
    /// Reglas de descuento por cantidad del producto, copiadas al agregar la línea.
    pub discounts: Vec<QtyDiscount>,
}

impl OrderLine {
    /// `cantidad × precio unitario`, sin descuento.
    pub fn base(&self) -> f64 {
        clean_amount(round_to(self.quantity * self.unit_price, MAX_DECIMALS))
    }

    /// Porcentaje de descuento que corresponde a la cantidad (regla de mayor umbral).
    pub fn percent(&self) -> f64 {
        best_percent(&self.discounts, self.quantity)
    }

    pub fn recalc(&mut self) {
        if !self.final_manual {
            let factor = 1.0 - self.percent() / 100.0;
            self.final_price = clean_amount(round_to(
                self.quantity * self.unit_price * factor,
                MAX_DECIMALS,
            ));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Order {
    /// "Nro pedido": identificador visible y único.
    pub number: u32,
    pub customer: String,
    /// Fecha del pedido en formato `AAAA-MM-DD`.
    pub date: String,
    pub status: OrderStatus,
    pub lines: Vec<OrderLine>,
    /// Ajuste sobre el subtotal: positivo = recargo, negativo = descuento.
    pub adjustment: f64,
    /// Seña recibida (cuenta como cobrado cuando el estado es "Señado").
    pub deposit: f64,
    /// Valores de las columnas personalizadas (por id de columna).
    pub extras: BTreeMap<u32, String>,
    /// Insumos efectivamente descontados del stock por este pedido (Nro elemento → cantidad).
    pub consumed: BTreeMap<u32, f64>,
    /// Sólo en pedidos cancelados: `Some(true)` = se devolvió el stock; `Some(false)` = el
    /// producto quedó hecho y los insumos no se devuelven.
    pub cancel_recovered: Option<bool>,
    /// `true` si un pedido cancelado que quedó hecho ya se vendió después.
    pub resold: bool,
    // Campos del formato anterior (un solo producto por pedido): sólo se leen para migrar.
    #[serde(rename = "item", skip_serializing)]
    legacy_item: String,
    #[serde(rename = "quantity", skip_serializing)]
    legacy_quantity: f64,
    #[serde(rename = "unit_price", skip_serializing)]
    legacy_unit_price: f64,
    #[serde(rename = "final_price", skip_serializing)]
    legacy_final_price: f64,
    #[serde(rename = "final_manual", skip_serializing)]
    legacy_final_manual: bool,
}

impl Order {
    #[allow(dead_code)]
    pub fn blank(number: u32) -> Self {
        Self {
            number,
            ..Self::default()
        }
    }

    /// Suma de `cantidad × precio unitario` de las líneas, antes de descuentos.
    pub fn subtotal(&self) -> f64 {
        combine(self.lines.iter().map(OrderLine::base).sum(), 0.0)
    }

    /// Suma de los precios finales de las líneas (con descuentos por cantidad).
    pub fn lines_total(&self) -> f64 {
        combine(self.lines.iter().map(|l| l.final_price).sum(), 0.0)
    }

    /// Descuento por cantidad aplicado: subtotal − precios finales (nunca negativo).
    pub fn discount(&self) -> f64 {
        (self.subtotal() - self.lines_total()).max(0.0)
    }

    /// Importe final del pedido: subtotal + ajuste (nunca negativo).
    pub fn total(&self) -> f64 {
        combine(
            self.lines.iter().map(|l| l.final_price).sum(),
            self.adjustment,
        )
    }

    /// Importe ya cobrado según el estado.
    pub fn collected(&self) -> f64 {
        match self.status {
            OrderStatus::Completed => self.total(),
            OrderStatus::Deposit => self.deposit.min(self.total()),
            _ => 0.0,
        }
    }

    /// Importe que falta cobrar (los cancelados y completados no tienen saldo).
    pub fn balance(&self) -> f64 {
        match self.status {
            OrderStatus::Cancelled | OrderStatus::Completed => 0.0,
            _ => (self.total() - self.collected()).max(0.0),
        }
    }
}

fn combine(sum: f64, adjustment: f64) -> f64 {
    let t = sum + adjustment;
    if t.is_finite() {
        t.clamp(0.0, AMOUNT_MAX)
    } else {
        0.0
    }
}

/// Campo (celda) editable directamente en la planilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Number,
    Customer,
    Date,
    Custom(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    Number,
    NumberTaken,
    Date,
    Amount,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnError {
    Name,
    NameTaken,
    Max,
}

fn truncate_chars(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s.chars().take(max).collect();
    }
}

fn clean_amount(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, AMOUNT_MAX)
    } else {
        0.0
    }
}

fn clean_signed(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-AMOUNT_MAX, AMOUNT_MAX)
    } else {
        0.0
    }
}

fn round_to(v: f64, decimals: u8) -> f64 {
    let f = 10f64.powi(decimals as i32);
    (v * f).round() / f
}

fn first_free(used: &HashSet<u32>) -> u32 {
    (1..=u32::MAX)
        .find(|n| !used.contains(n))
        .unwrap_or(u32::MAX)
}

// ------------------------------------------------------------------ fechas

/// Interpreta `dd/mm/aaaa` o `aaaa-mm-dd` (separadores `/`, `-` o `.`).
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    let parts: Vec<&str> = text.trim().split(['/', '-', '.']).collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let n = |s: &str| s.parse::<u32>().ok();
    let (y, m, d) = if parts[0].len() == 4 {
        (n(parts[0])?, n(parts[1])?, n(parts[2])?)
    } else if parts[2].len() == 4 {
        (n(parts[2])?, n(parts[1])?, n(parts[0])?)
    } else {
        return None;
    };
    if !(1900..=2200).contains(&y) {
        return None;
    }
    NaiveDate::from_ymd_opt(y as i32, m, d)
}

/// Fecha en el formato guardado (`AAAA-MM-DD`).
pub fn iso_date(d: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

/// Fecha guardada → `dd/mm/aaaa` (vacío si no es válida).
pub fn display_date(iso: &str) -> String {
    parse_date(iso)
        .map(|d| format!("{:02}/{:02}/{:04}", d.day(), d.month(), d.year()))
        .unwrap_or_default()
}

// ----------------------------------------------------------------- listado

pub fn next_number(orders: &[Order]) -> u32 {
    let used: HashSet<u32> = orders.iter().map(|o| o.number).collect();
    let candidate = orders
        .iter()
        .map(|o| o.number)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    if used.contains(&candidate) {
        first_free(&used)
    } else {
        candidate
    }
}

pub fn upsert(orders: &mut Vec<Order>, editing: Option<u32>, order: Order) {
    match editing.and_then(|n| orders.iter().position(|o| o.number == n)) {
        Some(pos) => orders[pos] = order,
        None => orders.push(order),
    }
    orders.sort_by_key(|o| o.number);
}

pub fn remove(orders: &mut Vec<Order>, number: u32) -> bool {
    let before = orders.len();
    orders.retain(|o| o.number != number);
    orders.len() != before
}

/// `true` si todas las palabras de `query` aparecen en cliente, productos, fecha o número.
pub fn matches(o: &Order, query: &str) -> bool {
    let q = fold(query);
    let mut terms = q.split_whitespace().peekable();
    if terms.peek().is_none() {
        return true;
    }
    let products: Vec<String> = o.lines.iter().map(|l| fold(&l.name)).collect();
    let haystack = format!(
        "{} {} {} {}",
        fold(&o.customer),
        products.join(" "),
        display_date(&o.date),
        o.number
    );
    terms.all(|t| haystack.contains(t))
}

/// Totales de un conjunto de pedidos (los cancelados no cuentan).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Totals {
    pub total: f64,
    pub collected: f64,
    pub balance: f64,
}

pub fn totals<'a>(orders: impl IntoIterator<Item = &'a Order>) -> Totals {
    let mut t = Totals::default();
    for o in orders
        .into_iter()
        .filter(|o| o.status != OrderStatus::Cancelled)
    {
        t.total += o.total();
        t.collected += o.collected();
        t.balance += o.balance();
    }
    t
}

/// Ingresos cobrados por pedidos con fecha entre `from` y `to` (ambas `AAAA-MM-DD`,
/// inclusive). Base para el cálculo de ventas en «Gastos y Ganancias».
#[allow(dead_code)]
pub fn collected_between(orders: &[Order], from: &str, to: &str) -> f64 {
    orders
        .iter()
        .filter(|o| !o.date.is_empty() && o.date.as_str() >= from && o.date.as_str() <= to)
        .map(Order::collected)
        .sum()
}

// ---------------------------------------------------- stock, cancelaciones, ventas

const EPS: f64 = 1e-9;

fn qty_round(v: f64) -> f64 {
    round_to(v, 6)
}

/// Insumos que necesita el pedido según sus líneas y los productos actuales
/// (Nro elemento → cantidad).
pub fn required_supplies(order: &Order, products: &[Product]) -> BTreeMap<u32, f64> {
    let mut need: BTreeMap<u32, f64> = BTreeMap::new();
    for l in order.lines.iter().filter(|l| l.product_number != 0) {
        let Some(p) = products.iter().find(|p| p.number == l.product_number) else {
            continue;
        };
        for s in &p.supplies {
            *need.entry(s.item_number).or_insert(0.0) += s.quantity * l.quantity;
        }
    }
    for v in need.values_mut() {
        *v = qty_round(clean_amount(*v));
    }
    need.retain(|_, v| *v > EPS);
    need
}

/// Costo de referencia de los insumos del pedido (a precio actual de Stock). Sólo informativo:
/// el gasto real se registra al reponer el stock y no se vuelve a restar en caja.
pub fn reference_cost(order: &Order, products: &[Product], stock: &[StockItem]) -> f64 {
    required_supplies(order, products)
        .iter()
        .filter_map(|(n, q)| {
            stock
                .iter()
                .find(|i| i.number == *n)
                .map(|i| q * i.unit_price)
        })
        .sum::<f64>()
        .clamp(0.0, AMOUNT_MAX)
}

/// Ajusta el stock para que lo descontado por el pedido coincida con lo que necesita:
/// descuenta lo que falta (hasta el stock disponible) y devuelve lo que sobra.
pub fn sync_consumption(order: &mut Order, products: &[Product], stock: &mut [StockItem]) {
    let need = required_supplies(order, products);
    let keys: BTreeSet<u32> = need.keys().chain(order.consumed.keys()).copied().collect();
    for k in keys {
        let want = need.get(&k).copied().unwrap_or(0.0);
        let have = order.consumed.get(&k).copied().unwrap_or(0.0);
        let delta = want - have;
        let item = stock.iter_mut().find(|i| i.number == k);
        if delta > EPS {
            if let Some(it) = item {
                let take = delta.min(it.quantity.max(0.0));
                if take > EPS {
                    it.quantity = qty_round((it.quantity - take).max(0.0));
                    *order.consumed.entry(k).or_insert(0.0) += take;
                }
            }
        } else if delta < -EPS {
            if let Some(it) = item {
                it.quantity = qty_round(clean_amount(it.quantity - delta));
            }
            *order.consumed.entry(k).or_insert(0.0) += delta;
        }
    }
    order.consumed.retain(|_, v| {
        *v = qty_round(*v);
        *v > EPS
    });
}

/// Insumos que faltan para cubrir el pedido (Nro elemento, cantidad faltante): lo necesario
/// menos lo ya descontado menos lo disponible en Stock.
pub fn shortages(order: &Order, products: &[Product], stock: &[StockItem]) -> Vec<(u32, f64)> {
    required_supplies(order, products)
        .into_iter()
        .filter_map(|(n, need)| {
            let have = order.consumed.get(&n).copied().unwrap_or(0.0);
            let available = stock
                .iter()
                .find(|i| i.number == n)
                .map_or(0.0, |i| i.quantity.max(0.0));
            let missing = qty_round(need - have - available);
            (missing > EPS).then_some((n, missing))
        })
        .collect()
}

fn release_consumed(order: &mut Order, stock: &mut [StockItem]) {
    for (n, v) in std::mem::take(&mut order.consumed) {
        if let Some(it) = stock.iter_mut().find(|i| i.number == n) {
            it.quantity = qty_round(clean_amount(it.quantity + v));
        }
    }
}

/// Cambia el estado de un pedido. Al cancelar, `recovered` indica si el stock se recuperó
/// (`None` = sí). Al salir de «Cancelado» se vuelve a descontar lo necesario.
pub fn change_status(
    order: &mut Order,
    target: OrderStatus,
    recovered: Option<bool>,
    products: &[Product],
    stock: &mut [StockItem],
) {
    let prev = order.status;
    let was_cancelled = prev == OrderStatus::Cancelled;
    let choice = recovered.unwrap_or(true);
    if target == OrderStatus::Cancelled {
        if !was_cancelled {
            order.cancel_recovered = Some(choice);
            if choice {
                release_consumed(order, stock);
            }
        } else if choice && order.cancel_recovered == Some(false) && !order.resold {
            order.cancel_recovered = Some(true);
            release_consumed(order, stock);
        }
    } else if was_cancelled {
        order.cancel_recovered = None;
        order.resold = false;
    }
    order.status = target;
    if target != OrderStatus::Cancelled {
        sync_consumption(order, products, stock);
    }
}

/// Guarda un pedido creado o editado desde el formulario: ajusta el stock según sus líneas
/// y aplica el estado elegido (con la elección de recuperación si se cancela).
pub fn commit_order(
    orders: &mut Vec<Order>,
    editing: Option<u32>,
    mut order: Order,
    recovered: Option<bool>,
    products: &[Product],
    stock: &mut [StockItem],
) {
    let target = order.status;
    let previous = editing
        .and_then(|n| orders.iter().find(|o| o.number == n))
        .map_or(OrderStatus::Pending, |o| o.status);
    order.status = previous;
    if previous != OrderStatus::Cancelled {
        sync_consumption(&mut order, products, stock);
    }
    change_status(&mut order, target, recovered, products, stock);
    upsert(orders, editing, order);
}

/// Cambia el estado de un pedido ya guardado (desde la planilla o los mosaicos).
pub fn set_status(
    orders: &mut [Order],
    number: u32,
    target: OrderStatus,
    recovered: Option<bool>,
    products: &[Product],
    stock: &mut [StockItem],
) {
    if let Some(o) = orders.iter_mut().find(|o| o.number == number) {
        if o.status != OrderStatus::Cancelled {
            sync_consumption(o, products, stock);
        }
        change_status(o, target, recovered, products, stock);
    }
}

/// Un elemento de Stock cambió de número: los pedidos siguen apuntando a él.
pub fn remap_consumed(orders: &mut [Order], old: u32, new: u32) {
    for o in orders.iter_mut() {
        if let Some(v) = o.consumed.remove(&old) {
            *o.consumed.entry(new).or_insert(0.0) += v;
        }
    }
}

/// `true` si el pedido cancelado quedó hecho y todavía no se vendió.
pub fn can_resell(o: &Order) -> bool {
    o.status == OrderStatus::Cancelled && o.cancel_recovered == Some(false) && !o.resold
}

/// Registra el ingreso de la venta posterior de un pedido cancelado que quedó hecho.
/// Devuelve `false` si el pedido no existe, no corresponde o el importe es inválido.
pub fn register_resale(
    orders: &mut [Order],
    number: u32,
    amount: f64,
    date_iso: &str,
    description: String,
    finance: &mut Vec<FinanceEntry>,
) -> bool {
    let Some(o) = orders.iter_mut().find(|o| o.number == number) else {
        return false;
    };
    if !can_resell(o) || !amount.is_finite() || amount <= 0.0 {
        return false;
    }
    super::finance::upsert(
        finance,
        None,
        FinanceEntry {
            id: 0,
            date: date_iso.to_owned(),
            category: Category::Sales,
            description,
            amount: clean_amount(amount),
        },
    );
    o.resold = true;
    true
}

// ----------------------------------------------------------- celdas sueltas

/// Texto a mostrar de un valor de columna personalizada.
pub fn custom_display(o: &Order, col: &CustomColumn, nf: &NumberFormat) -> String {
    let Some(raw) = o.extras.get(&col.id) else {
        return String::new();
    };
    match col.kind {
        ColumnKind::Text => raw.clone(),
        ColumnKind::Number => raw
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| edit_text(v, nf))
            .unwrap_or_default(),
    }
}

/// Texto inicial al editar una celda.
pub fn field_text(o: &Order, field: Field, layout: &OrderLayout, nf: &NumberFormat) -> String {
    match field {
        Field::Number => o.number.to_string(),
        Field::Customer => o.customer.clone(),
        Field::Date => display_date(&o.date),
        Field::Custom(id) => layout
            .custom
            .iter()
            .find(|c| c.id == id)
            .map(|c| custom_display(o, c, nf))
            .unwrap_or_default(),
    }
}

fn amount(text: &str, nf: &NumberFormat) -> Option<f64> {
    parse_amount(text, nf)
        .filter(|v| (0.0..=AMOUNT_MAX).contains(v))
        .map(|v| round_to(v, MAX_DECIMALS))
}

/// Número con signo opcional (`-`/`+`): para ajustes.
pub fn parse_signed(text: &str, nf: &NumberFormat) -> Option<f64> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix('-').or_else(|| t.strip_prefix('−')) {
        amount(rest, nf).map(|v| if v == 0.0 { 0.0 } else { -v })
    } else {
        amount(t.strip_prefix('+').unwrap_or(t), nf)
    }
}

/// Texto editable de un valor con signo.
pub fn signed_text(v: f64, nf: &NumberFormat) -> String {
    if v < 0.0 {
        format!("-{}", edit_text(-v, nf))
    } else {
        edit_text(v, nf)
    }
}

/// Aplica el texto escrito en una celda. Si es inválido devuelve el error y no cambia nada.
pub fn apply_edit(
    orders: &mut [Order],
    layout: &OrderLayout,
    number: u32,
    field: Field,
    text: &str,
    nf: &NumberFormat,
) -> Result<(), EditError> {
    let Some(idx) = orders.iter().position(|o| o.number == number) else {
        return Ok(());
    };
    let text = text.trim();
    match field {
        Field::Number => {
            let n = match text.parse::<u32>() {
                Ok(n) if n >= 1 => n,
                _ => return Err(EditError::Number),
            };
            if orders.iter().any(|o| o.number == n && o.number != number) {
                return Err(EditError::NumberTaken);
            }
            orders[idx].number = n;
            orders.sort_by_key(|o| o.number);
        }
        Field::Customer => {
            let mut s = text.to_owned();
            truncate_chars(&mut s, CUSTOMER_MAX);
            orders[idx].customer = s;
        }
        Field::Date => {
            let d = parse_date(text).ok_or(EditError::Date)?;
            orders[idx].date = iso_date(d);
        }
        Field::Custom(id) => {
            let col = layout
                .custom
                .iter()
                .find(|c| c.id == id)
                .ok_or(EditError::Column)?;
            let o = &mut orders[idx];
            if text.is_empty() {
                o.extras.remove(&id);
            } else {
                let value = match col.kind {
                    ColumnKind::Text => {
                        let mut s = text.to_owned();
                        truncate_chars(&mut s, CUSTOM_VALUE_MAX);
                        s
                    }
                    ColumnKind::Number => {
                        format!("{}", amount(text, nf).ok_or(EditError::Amount)?)
                    }
                };
                o.extras.insert(id, value);
            }
        }
    }
    Ok(())
}

// ----------------------------------------------------------------- columnas

/// Agrega una columna personalizada y devuelve su id.
pub fn add_column(
    layout: &mut OrderLayout,
    name: &str,
    kind: ColumnKind,
) -> Result<u32, ColumnError> {
    let mut name = name.trim().to_owned();
    truncate_chars(&mut name, COLUMN_NAME_MAX);
    if name.is_empty() {
        return Err(ColumnError::Name);
    }
    if layout.custom.len() >= MAX_CUSTOM_COLUMNS {
        return Err(ColumnError::Max);
    }
    let key = fold(&name);
    if layout.custom.iter().any(|c| fold(&c.name) == key) {
        return Err(ColumnError::NameTaken);
    }
    let id = layout.custom.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    layout.custom.push(CustomColumn { id, name, kind });
    Ok(id)
}

/// Quita una columna personalizada y sus valores en todos los pedidos.
pub fn remove_column(layout: &mut OrderLayout, orders: &mut [Order], id: u32) -> bool {
    let before = layout.custom.len();
    layout.custom.retain(|c| c.id != id);
    for o in orders.iter_mut() {
        o.extras.remove(&id);
    }
    layout.custom.len() != before
}

// ----------------------------------------------------------------- sanitize

/// Repara datos cargados de disco (y migra pedidos del formato de un solo producto).
pub fn sanitize(orders: &mut [Order], layout: &mut OrderLayout) {
    let mut seen = HashSet::new();
    layout.custom.retain(|c| c.id != 0 && seen.insert(c.id));
    layout.custom.truncate(MAX_CUSTOM_COLUMNS);
    for c in &mut layout.custom {
        c.name = c.name.trim().to_owned();
        truncate_chars(&mut c.name, COLUMN_NAME_MAX);
        if c.name.is_empty() {
            c.name = format!("#{}", c.id);
        }
    }

    for o in orders.iter_mut() {
        // Migración: un pedido del formato anterior pasa a tener una línea.
        let legacy_item = std::mem::take(&mut o.legacy_item);
        let legacy_quantity = std::mem::take(&mut o.legacy_quantity);
        let legacy_unit = std::mem::take(&mut o.legacy_unit_price);
        let legacy_final = std::mem::take(&mut o.legacy_final_price);
        let legacy_manual = std::mem::take(&mut o.legacy_final_manual);
        if o.lines.is_empty() && (!legacy_item.trim().is_empty() || legacy_final > 0.0) {
            o.lines.push(OrderLine {
                product_number: 0,
                name: legacy_item,
                quantity: legacy_quantity,
                unit_price: legacy_unit,
                final_price: legacy_final,
                final_manual: legacy_manual,
                discounts: Vec::new(),
            });
        }

        truncate_chars(&mut o.customer, CUSTOMER_MAX);
        if parse_date(&o.date).is_none() {
            o.date.clear();
        } else if let Some(d) = parse_date(&o.date) {
            o.date = iso_date(d);
        }
        o.adjustment = clean_signed(o.adjustment);
        o.deposit = clean_amount(o.deposit);
        o.lines.truncate(MAX_LINES);
        for l in &mut o.lines {
            truncate_chars(&mut l.name, LINE_NAME_MAX);
            l.quantity = clean_amount(l.quantity);
            l.unit_price = clean_amount(l.unit_price);
            l.final_price = clean_amount(l.final_price);
            l.discounts.retain(|d| {
                d.min_quantity.is_finite()
                    && d.min_quantity > 0.0
                    && d.percent.is_finite()
                    && d.percent > 0.0
            });
            for d in &mut l.discounts {
                d.percent = d.percent.min(100.0);
            }
            l.recalc();
        }
        o.consumed.retain(|n, v| {
            *v = clean_amount(*v);
            *n != 0 && *v > 0.0
        });
        if o.status != OrderStatus::Cancelled {
            o.cancel_recovered = None;
            o.resold = false;
        }
        o.extras.retain(|id, value| {
            let Some(col) = layout.custom.iter().find(|c| c.id == *id) else {
                return false;
            };
            if value.is_empty() {
                return false;
            }
            match col.kind {
                ColumnKind::Text => {
                    truncate_chars(value, CUSTOM_VALUE_MAX);
                    true
                }
                ColumnKind::Number => value.parse::<f64>().is_ok_and(f64::is_finite),
            }
        });
    }

    let mut used: HashSet<u32> = HashSet::new();
    let mut to_fix: Vec<usize> = Vec::new();
    for (i, o) in orders.iter().enumerate() {
        if o.number == 0 || !used.insert(o.number) {
            to_fix.push(i);
        }
    }
    for i in to_fix {
        let n = first_free(&used);
        used.insert(n);
        orders[i].number = n;
    }
    orders.sort_by_key(|o| o.number);
}

// --------------------------------------------------------------- formulario

#[derive(Clone, Debug, PartialEq, Default)]
pub struct LineDraft {
    pub product_number: u32,
    pub name: String,
    pub quantity: String,
    pub unit_price: String,
    pub final_price: String,
    /// `true` si el precio final lo escribió el usuario.
    pub manual: bool,
    /// Reglas de descuento por cantidad (copia del producto).
    pub discounts: Vec<QtyDiscount>,
}

impl LineDraft {
    /// Descuento (%) que corresponde a la cantidad escrita.
    pub fn percent(&self, nf: &NumberFormat) -> f64 {
        amount(&self.quantity, nf).map_or(0.0, |q| best_percent(&self.discounts, q))
    }

    /// `cantidad × precio unitario` según lo escrito, sin descuento.
    pub fn base(&self, nf: &NumberFormat) -> f64 {
        match (amount(&self.quantity, nf), amount(&self.unit_price, nf)) {
            (Some(q), Some(u)) => clean_amount(round_to(q * u, MAX_DECIMALS)),
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Number,
    NumberTaken,
    Customer,
    Date,
    NoLines,
    LineQuantity,
    LineAmount,
    Adjustment,
    Deposit,
    Extra,
}

/// Valores en crudo (texto) del formulario de alta/edición de un pedido.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OrderDraft {
    pub number: String,
    pub customer: String,
    pub date: String,
    pub status: OrderStatus,
    pub lines: Vec<LineDraft>,
    pub adjustment: String,
    pub deposit: String,
    pub extras: BTreeMap<u32, String>,
    /// Elección al cancelar: `Some(true)` = devolver insumos; `Some(false)` = quedó hecho.
    pub cancel_recovered: Option<bool>,
}

impl OrderDraft {
    /// Formulario vacío con el próximo número y la fecha de hoy (`AAAA-MM-DD`).
    pub fn blank(orders: &[Order], today: &str) -> Self {
        Self {
            number: next_number(orders).to_string(),
            date: display_date(today),
            adjustment: "0".to_owned(),
            deposit: "0".to_owned(),
            ..Self::default()
        }
    }

    pub fn from_order(o: &Order, layout: &OrderLayout, nf: &NumberFormat) -> Self {
        Self {
            number: o.number.to_string(),
            customer: o.customer.clone(),
            date: display_date(&o.date),
            status: o.status,
            lines: o
                .lines
                .iter()
                .map(|l| LineDraft {
                    product_number: l.product_number,
                    name: l.name.clone(),
                    quantity: edit_text(l.quantity, nf),
                    unit_price: edit_text(l.unit_price, nf),
                    final_price: edit_text(l.final_price, nf),
                    manual: l.final_manual,
                    discounts: l.discounts.clone(),
                })
                .collect(),
            adjustment: signed_text(o.adjustment, nf),
            deposit: edit_text(o.deposit, nf),
            cancel_recovered: o.cancel_recovered,
            extras: layout
                .custom
                .iter()
                .filter_map(|c| {
                    let t = custom_display(o, c, nf);
                    (!t.is_empty()).then_some((c.id, t))
                })
                .collect(),
        }
    }

    pub fn has_product(&self, product_number: u32) -> bool {
        self.lines
            .iter()
            .any(|l| l.product_number == product_number)
    }

    /// Agrega un producto con cantidad 1 y su precio de venta actual.
    pub fn add_product(&mut self, p: &Product, nf: &NumberFormat) {
        if self.has_product(p.number) || self.lines.len() >= MAX_LINES {
            return;
        }
        self.lines.push(LineDraft {
            product_number: p.number,
            name: p.name.clone(),
            quantity: "1".to_owned(),
            unit_price: edit_text(p.sale_price, nf),
            final_price: String::new(),
            manual: false,
            discounts: p.discounts.clone(),
        });
        self.sync(nf);
    }

    /// El precio final que no fue fijado a mano se recalcula con cantidad × precio unitario.
    pub fn sync(&mut self, nf: &NumberFormat) {
        for l in self.lines.iter_mut().filter(|l| !l.manual) {
            let factor = 1.0 - l.percent(nf) / 100.0;
            l.final_price = match (amount(&l.quantity, nf), amount(&l.unit_price, nf)) {
                (Some(q), Some(u)) => edit_text(round_to(q * u * factor, MAX_DECIMALS), nf),
                _ => String::new(),
            };
        }
    }

    /// Subtotal antes de descuentos según lo escrito (inválidos cuentan como 0).
    pub fn subtotal(&self, nf: &NumberFormat) -> f64 {
        combine(self.lines.iter().map(|l| l.base(nf)).sum(), 0.0)
    }

    /// Descuento por cantidad según lo escrito.
    pub fn discount(&self, nf: &NumberFormat) -> f64 {
        (self.subtotal(nf) - self.lines_total(nf)).max(0.0)
    }

    /// Suma de precios finales de las líneas según lo escrito.
    pub fn lines_total(&self, nf: &NumberFormat) -> f64 {
        combine(
            self.lines
                .iter()
                .map(|l| amount(&l.final_price, nf).unwrap_or(0.0))
                .sum(),
            0.0,
        )
    }

    /// Total según lo escrito: subtotal + ajuste.
    pub fn total(&self, nf: &NumberFormat) -> f64 {
        let sum: f64 = self
            .lines
            .iter()
            .map(|l| amount(&l.final_price, nf).unwrap_or(0.0))
            .sum();
        combine(sum, parse_signed(&self.adjustment, nf).unwrap_or(0.0))
    }

    /// Pedido provisorio según lo escrito (sin validar): sirve para mostrar costos y faltantes
    /// de insumos mientras se completa el formulario. Las líneas inválidas se omiten.
    pub fn preview(&self, nf: &NumberFormat, existing: Option<&Order>) -> Order {
        let lines = self
            .lines
            .iter()
            .filter_map(|l| {
                let quantity = amount(&l.quantity, nf).filter(|q| *q > 0.0)?;
                Some(OrderLine {
                    product_number: l.product_number,
                    name: l.name.clone(),
                    quantity,
                    unit_price: amount(&l.unit_price, nf).unwrap_or(0.0),
                    discounts: l.discounts.clone(),
                    ..OrderLine::default()
                })
            })
            .collect();
        Order {
            lines,
            consumed: existing.map(|o| o.consumed.clone()).unwrap_or_default(),
            ..Order::default()
        }
    }

    /// Valida y construye el pedido. Devuelve todos los errores encontrados.
    pub fn build(
        &self,
        orders: &[Order],
        editing: Option<u32>,
        layout: &OrderLayout,
        nf: &NumberFormat,
    ) -> Result<Order, Vec<DraftError>> {
        let mut errors = Vec::new();

        let number = match self.number.trim().parse::<u32>() {
            Ok(n) if n >= 1 => {
                if orders.iter().any(|o| o.number == n && Some(n) != editing) {
                    errors.push(DraftError::NumberTaken);
                }
                n
            }
            _ => {
                errors.push(DraftError::Number);
                0
            }
        };

        let mut customer = self.customer.trim().to_owned();
        truncate_chars(&mut customer, CUSTOMER_MAX);
        if customer.is_empty() {
            errors.push(DraftError::Customer);
        }

        let date = match parse_date(&self.date) {
            Some(d) => iso_date(d),
            None => {
                errors.push(DraftError::Date);
                String::new()
            }
        };

        if self.lines.is_empty() {
            errors.push(DraftError::NoLines);
        }
        let mut lines = Vec::new();
        let (mut bad_qty, mut bad_amount) = (false, false);
        for l in &self.lines {
            let quantity = match amount(&l.quantity, nf) {
                Some(q) if q > 0.0 => q,
                _ => {
                    bad_qty = true;
                    0.0
                }
            };
            let unit_price = amount(&l.unit_price, nf).unwrap_or_else(|| {
                bad_amount = true;
                0.0
            });
            let manual = l.manual && !l.final_price.trim().is_empty();
            let final_price = if manual {
                amount(&l.final_price, nf).unwrap_or_else(|| {
                    bad_amount = true;
                    0.0
                })
            } else {
                0.0
            };
            let mut name = l.name.trim().to_owned();
            truncate_chars(&mut name, LINE_NAME_MAX);
            let mut line = OrderLine {
                product_number: l.product_number,
                name,
                quantity,
                unit_price,
                final_price,
                final_manual: manual,
                discounts: l.discounts.clone(),
            };
            line.recalc();
            lines.push(line);
        }
        if bad_qty {
            errors.push(DraftError::LineQuantity);
        }
        if bad_amount {
            errors.push(DraftError::LineAmount);
        }

        let adjustment = if self.adjustment.trim().is_empty() {
            0.0
        } else {
            parse_signed(&self.adjustment, nf).unwrap_or_else(|| {
                errors.push(DraftError::Adjustment);
                0.0
            })
        };
        let deposit = if self.deposit.trim().is_empty() {
            0.0
        } else {
            amount(&self.deposit, nf).unwrap_or_else(|| {
                errors.push(DraftError::Deposit);
                0.0
            })
        };

        let mut extras = BTreeMap::new();
        let mut bad_extra = false;
        for c in &layout.custom {
            let text = self.extras.get(&c.id).map(|t| t.trim()).unwrap_or("");
            if text.is_empty() {
                continue;
            }
            match c.kind {
                ColumnKind::Text => {
                    let mut s = text.to_owned();
                    truncate_chars(&mut s, CUSTOM_VALUE_MAX);
                    extras.insert(c.id, s);
                }
                ColumnKind::Number => match amount(text, nf) {
                    Some(v) => {
                        extras.insert(c.id, format!("{v}"));
                    }
                    None => bad_extra = true,
                },
            }
        }
        if bad_extra {
            errors.push(DraftError::Extra);
        }

        if errors.is_empty() {
            // El consumo de stock y el estado de cancelación pertenecen al pedido existente.
            let previous = editing.and_then(|n| orders.iter().find(|o| o.number == n));
            Ok(Order {
                number,
                customer,
                date,
                status: self.status,
                lines,
                adjustment,
                deposit,
                extras,
                consumed: previous.map(|o| o.consumed.clone()).unwrap_or_default(),
                cancel_recovered: previous.and_then(|o| o.cancel_recovered),
                resold: previous.is_some_and(|o| o.resold),
                ..Order::default()
            })
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn es() -> NumberFormat {
        NumberFormat::default()
    }

    fn product(n: u32, name: &str, price: f64) -> Product {
        Product {
            number: n,
            name: name.into(),
            sale_price: price,
            ..Product::default()
        }
    }

    fn layout() -> OrderLayout {
        let mut l = OrderLayout::default();
        add_column(&mut l, "Entrega", ColumnKind::Text).unwrap();
        add_column(&mut l, "Peso", ColumnKind::Number).unwrap();
        l
    }

    fn filled_draft(orders: &[Order]) -> OrderDraft {
        let nf = es();
        let mut d = OrderDraft::blank(orders, "2026-11-26");
        d.customer = " Ana ".into();
        d.add_product(&product(1, "Torta", 15000.0), &nf);
        d.add_product(&product(2, "Pan", 2500.0), &nf);
        d.lines[0].quantity = "2".into();
        d.sync(&nf);
        d
    }

    #[test]
    fn dates_parse_and_format() {
        assert_eq!(display_date("2026-11-26"), "26/11/2026");
        assert_eq!(iso_date(parse_date("26/11/2026").unwrap()), "2026-11-26");
        assert_eq!(iso_date(parse_date("2026-1-5").unwrap()), "2026-01-05");
        assert_eq!(iso_date(parse_date("5.1.2026").unwrap()), "2026-01-05");
        for bad in [
            "",
            "31/02/2026",
            "1/1/26",
            "a/b/c",
            "2026",
            "1/1/1800",
            "1//2026",
        ] {
            assert!(parse_date(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn draft_builds_lines_total_and_state() {
        let nf = es();
        let l = layout();
        let d = filled_draft(&[]);
        assert_eq!(d.lines[0].final_price, "30000");
        assert_eq!(d.total(&nf), 32500.0);
        let o = d.build(&[], None, &l, &nf).unwrap();
        assert_eq!(o.customer, "Ana");
        assert_eq!(o.date, "2026-11-26");
        assert_eq!(o.lines.len(), 2);
        assert_eq!(o.subtotal(), 32500.0);
        assert_eq!(o.total(), 32500.0);
    }

    #[test]
    fn manual_line_price_and_adjustment() {
        let nf = es();
        let l = layout();
        let mut d = filled_draft(&[]);
        d.lines[1].final_price = "2000".into();
        d.lines[1].manual = true;
        d.adjustment = "-500".into();
        d.sync(&nf);
        assert_eq!(d.lines[1].final_price, "2000");
        let o = d.build(&[], None, &l, &nf).unwrap();
        assert!(o.lines[1].final_manual);
        assert_eq!(o.lines_total(), 32000.0);
        assert_eq!(o.total(), 31500.0);
        // El descuento no puede dejar el total en negativo.
        let mut d2 = d.clone();
        d2.adjustment = "-999999".into();
        assert_eq!(d2.build(&[], None, &l, &nf).unwrap().total(), 0.0);
    }

    #[test]
    fn draft_errors_are_all_reported() {
        let nf = es();
        let l = layout();
        let existing = vec![Order::blank(1)];
        let mut d = OrderDraft::blank(&existing, "2026-11-26");
        d.number = "1".into();
        d.date = "99/99/2026".into();
        d.adjustment = "x".into();
        d.deposit = "-3".into();
        assert_eq!(
            d.build(&existing, None, &l, &nf),
            Err(vec![
                DraftError::NumberTaken,
                DraftError::Customer,
                DraftError::Date,
                DraftError::NoLines,
                DraftError::Adjustment,
                DraftError::Deposit,
            ])
        );
        let mut d = filled_draft(&[]);
        d.lines[0].quantity = "0".into();
        d.lines[1].unit_price = "abc".into();
        d.extras.insert(2, "pesado".into());
        let errs = d.build(&[], None, &l, &nf).unwrap_err();
        assert!(errs.contains(&DraftError::LineQuantity));
        assert!(errs.contains(&DraftError::LineAmount));
        assert!(errs.contains(&DraftError::Extra));
    }

    #[test]
    fn edit_roundtrip_keeps_everything() {
        let nf = es();
        let l = layout();
        let mut d = filled_draft(&[]);
        d.status = OrderStatus::Deposit;
        d.deposit = "1.000,5".into();
        d.adjustment = "250".into();
        d.extras.insert(1, "Sábado".into());
        d.extras.insert(2, "1,5".into());
        let o = d.build(&[], None, &l, &nf).unwrap();
        let back = OrderDraft::from_order(&o, &l, &nf);
        let o2 = back
            .build(std::slice::from_ref(&o), Some(o.number), &l, &nf)
            .unwrap();
        assert_eq!(o, o2);
    }

    #[test]
    fn collected_and_balance_follow_status() {
        let nf = es();
        let l = layout();
        let mut o = filled_draft(&[]).build(&[], None, &l, &nf).unwrap();
        o.deposit = 10000.0;
        assert_eq!((o.collected(), o.balance()), (0.0, 32500.0)); // pendiente
        o.status = OrderStatus::Deposit;
        assert_eq!((o.collected(), o.balance()), (10000.0, 22500.0));
        o.deposit = 99999.0; // la seña no supera el total
        assert_eq!(o.collected(), 32500.0);
        o.status = OrderStatus::Completed;
        assert_eq!((o.collected(), o.balance()), (32500.0, 0.0));
        o.status = OrderStatus::Cancelled;
        assert_eq!((o.collected(), o.balance()), (0.0, 0.0));
    }

    #[test]
    fn totals_and_collected_between_dates() {
        let nf = es();
        let l = layout();
        let mut a = filled_draft(&[]).build(&[], None, &l, &nf).unwrap();
        a.status = OrderStatus::Completed;
        let mut b = a.clone();
        b.number = 2;
        b.date = "2026-12-01".into();
        let mut c = a.clone();
        c.number = 3;
        c.status = OrderStatus::Cancelled;
        let v = vec![a, b, c];
        let t = totals(&v);
        assert_eq!(t.total, 65000.0);
        assert_eq!(t.collected, 65000.0);
        assert_eq!(collected_between(&v, "2026-11-01", "2026-11-30"), 32500.0);
        assert_eq!(collected_between(&v, "2026-11-01", "2026-12-31"), 65000.0);
    }

    #[test]
    fn cell_edits_validate() {
        let nf = es();
        let l = layout();
        let mut v = vec![Order::blank(1), Order::blank(2)];
        assert_eq!(
            apply_edit(&mut v, &l, 1, Field::Number, "2", &nf),
            Err(EditError::NumberTaken)
        );
        assert_eq!(
            apply_edit(&mut v, &l, 1, Field::Date, "31/02/2026", &nf),
            Err(EditError::Date)
        );
        apply_edit(&mut v, &l, 1, Field::Date, "5/1/2026", &nf).unwrap();
        assert_eq!(v[0].date, "2026-01-05");
        apply_edit(&mut v, &l, 1, Field::Number, "9", &nf).unwrap();
        assert_eq!(v.iter().map(|o| o.number).collect::<Vec<_>>(), [2, 9]);
        apply_edit(&mut v, &l, 9, Field::Custom(2), "1.500,5", &nf).unwrap();
        assert_eq!(custom_display(&v[1], &l.custom[1], &nf), "1500,5");
        assert_eq!(
            apply_edit(&mut v, &l, 9, Field::Custom(2), "x", &nf),
            Err(EditError::Amount)
        );
        assert_eq!(
            apply_edit(&mut v, &l, 9, Field::Custom(7), "x", &nf),
            Err(EditError::Column)
        );
    }

    #[test]
    fn custom_columns_add_remove_limit() {
        let mut l = layout();
        assert_eq!(
            add_column(&mut l, " entrega ", ColumnKind::Text),
            Err(ColumnError::NameTaken)
        );
        assert_eq!(
            add_column(&mut l, "  ", ColumnKind::Text),
            Err(ColumnError::Name)
        );
        let mut v = vec![Order::blank(1)];
        v[0].extras.insert(1, "x".into());
        assert!(remove_column(&mut l, &mut v, 1));
        assert!(!v[0].extras.contains_key(&1));
        assert_eq!(add_column(&mut l, "Otra", ColumnKind::Text), Ok(3));
        let mut full = OrderLayout::default();
        for i in 0..MAX_CUSTOM_COLUMNS {
            add_column(&mut full, &format!("c{i}"), ColumnKind::Text).unwrap();
        }
        assert_eq!(
            add_column(&mut full, "x", ColumnKind::Text),
            Err(ColumnError::Max)
        );
    }

    #[test]
    fn search_matches_customer_product_date_number() {
        let nf = es();
        let o = filled_draft(&[]).build(&[], None, &layout(), &nf).unwrap();
        assert!(matches(&o, "ANA torta"));
        assert!(matches(&o, "26/11"));
        assert!(matches(&o, "1"));
        assert!(!matches(&o, "luis"));
    }

    #[test]
    fn sanitize_repairs_and_migrates_legacy_orders() {
        let mut layout = OrderLayout::default();
        let json = r#"[
            {"number":0,"customer":"A","item":"Torta","quantity":2,"unit_price":10,"final_price":20,"status":"delivered"},
            {"number":1,"date":"no","extras":{"5":"huerfano"},"status":"in_progress"}
        ]"#;
        let mut v: Vec<Order> = serde_json::from_str(json).unwrap();
        sanitize(&mut v, &mut layout);
        assert_eq!(v.iter().map(|o| o.number).collect::<Vec<_>>(), [1, 2]);
        let migrated = v.iter().find(|o| o.customer == "A").unwrap();
        assert_eq!(migrated.status, OrderStatus::Completed);
        assert_eq!(migrated.lines.len(), 1);
        assert_eq!(migrated.lines[0].name, "Torta");
        assert_eq!(migrated.total(), 20.0);
        let other = v.iter().find(|o| o.customer.is_empty()).unwrap();
        assert_eq!(other.status, OrderStatus::Pending);
        assert!(other.date.is_empty());
        assert!(other.extras.is_empty());
        // Ya migrado: no se vuelve a guardar el formato viejo.
        let out = serde_json::to_string(&v).unwrap();
        assert!(!out.contains("\"item\""));
    }

    #[test]
    fn sanitize_cleans_numbers_and_columns() {
        let mut layout = OrderLayout {
            custom: vec![
                CustomColumn {
                    id: 1,
                    name: "  ".into(),
                    kind: ColumnKind::Number,
                },
                CustomColumn {
                    id: 1,
                    name: "dup".into(),
                    kind: ColumnKind::Text,
                },
            ],
            ..OrderLayout::default()
        };
        let mut o = Order::blank(1);
        o.adjustment = f64::INFINITY;
        o.lines.push(OrderLine {
            quantity: f64::NAN,
            unit_price: 2.0,
            ..OrderLine::default()
        });
        o.extras.insert(1, "no es numero".into());
        let mut v = vec![o];
        sanitize(&mut v, &mut layout);
        assert_eq!(layout.custom.len(), 1);
        assert_eq!(layout.custom[0].name, "#1");
        assert_eq!(v[0].adjustment, 0.0);
        assert_eq!(v[0].lines[0].quantity, 0.0);
        assert!(v[0].extras.is_empty());
    }

    // ---- descuentos y stock

    fn stock_items() -> Vec<StockItem> {
        vec![
            StockItem {
                number: 1,
                name: "Harina".into(),
                quantity: 10.0,
                unit_price: 100.0,
                ..StockItem::default()
            },
            StockItem {
                number: 2,
                name: "Huevo".into(),
                quantity: 5.0,
                unit_price: 50.0,
                ..StockItem::default()
            },
        ]
    }

    fn cake() -> Product {
        use super::super::products::SupplyUse;
        Product {
            number: 1,
            name: "Torta".into(),
            sale_price: 1000.0,
            supplies: vec![
                SupplyUse {
                    item_number: 1,
                    quantity: 2.0,
                },
                SupplyUse {
                    item_number: 2,
                    quantity: 1.0,
                },
            ],
            discounts: vec![
                QtyDiscount {
                    min_quantity: 3.0,
                    percent: 10.0,
                },
                QtyDiscount {
                    min_quantity: 5.0,
                    percent: 20.0,
                },
            ],
            ..Product::default()
        }
    }

    fn order_of(qty: f64) -> Order {
        let nf = es();
        let mut d = OrderDraft::blank(&[], "2026-11-27");
        d.customer = "Ana".into();
        d.add_product(&cake(), &nf);
        d.lines[0].quantity = qty.to_string();
        d.sync(&nf);
        d.build(&[], None, &layout(), &nf).unwrap()
    }

    #[test]
    fn quantity_discount_applies_with_greater_or_equal() {
        let nf = es();
        for (q, total) in [(2.0, 2000.0), (3.0, 2700.0), (4.0, 3600.0), (5.0, 4000.0)] {
            let o = order_of(q);
            assert_eq!(o.total(), total, "qty {q}");
            assert_eq!(o.subtotal(), q * 1000.0);
            assert_eq!(o.discount(), q * 1000.0 - total);
        }
        let mut d = OrderDraft::blank(&[], "2026-11-27");
        d.add_product(&cake(), &nf);
        d.lines[0].quantity = "3".into();
        d.sync(&nf);
        assert_eq!(d.lines[0].final_price, "2700");
        assert_eq!(d.subtotal(&nf), 3000.0);
        assert_eq!(d.discount(&nf), 300.0);
    }

    #[test]
    fn manual_final_price_ignores_discount() {
        let mut o = order_of(5.0);
        o.lines[0].final_manual = true;
        o.lines[0].final_price = 4500.0;
        o.lines[0].recalc();
        assert_eq!(o.total(), 4500.0);
        assert_eq!(o.discount(), 500.0);
    }

    #[test]
    fn creating_deducts_stock_and_editing_adjusts() {
        let products = vec![cake()];
        let mut stock = stock_items();
        let mut orders = Vec::new();
        commit_order(
            &mut orders,
            None,
            order_of(2.0),
            None,
            &products,
            &mut stock,
        );
        assert_eq!(stock[0].quantity, 6.0);
        assert_eq!(stock[1].quantity, 3.0);
        assert_eq!(orders[0].consumed[&1], 4.0);

        let mut edited = order_of(1.0);
        edited.number = orders[0].number;
        edited.consumed = orders[0].consumed.clone();
        commit_order(&mut orders, Some(1), edited, None, &products, &mut stock);
        assert_eq!(stock[0].quantity, 8.0);
        assert_eq!(stock[1].quantity, 4.0);
    }

    #[test]
    fn insufficient_stock_deducts_what_exists_and_reports_shortage() {
        let products = vec![cake()];
        let mut stock = stock_items();
        stock[1].quantity = 1.0;
        let mut orders = Vec::new();
        commit_order(
            &mut orders,
            None,
            order_of(3.0),
            None,
            &products,
            &mut stock,
        );
        assert_eq!(stock[1].quantity, 0.0);
        assert_eq!(orders[0].consumed[&2], 1.0);
        assert_eq!(shortages(&orders[0], &products, &stock), vec![(2, 2.0)]);
    }

    #[test]
    fn cancel_recovered_returns_stock_and_reactivation_deducts_again() {
        let products = vec![cake()];
        let mut stock = stock_items();
        let mut orders = Vec::new();
        commit_order(
            &mut orders,
            None,
            order_of(2.0),
            None,
            &products,
            &mut stock,
        );
        set_status(
            &mut orders,
            1,
            OrderStatus::Cancelled,
            Some(true),
            &products,
            &mut stock,
        );
        assert_eq!(stock[0].quantity, 10.0);
        assert!(orders[0].consumed.is_empty());
        assert_eq!(orders[0].cancel_recovered, Some(true));
        set_status(
            &mut orders,
            1,
            OrderStatus::Pending,
            None,
            &products,
            &mut stock,
        );
        assert_eq!(stock[0].quantity, 6.0);
        assert_eq!(orders[0].cancel_recovered, None);
    }

    #[test]
    fn cancel_not_recovered_keeps_stock_and_allows_one_resale() {
        let products = vec![cake()];
        let mut stock = stock_items();
        let mut orders = Vec::new();
        commit_order(
            &mut orders,
            None,
            order_of(2.0),
            None,
            &products,
            &mut stock,
        );
        set_status(
            &mut orders,
            1,
            OrderStatus::Cancelled,
            Some(false),
            &products,
            &mut stock,
        );
        assert_eq!(stock[0].quantity, 6.0);
        assert!(can_resell(&orders[0]));
        // Cancelado no suma ingresos por sí mismo.
        assert_eq!(orders[0].collected(), 0.0);

        let mut fin = Vec::new();
        assert!(!register_resale(
            &mut orders,
            1,
            0.0,
            "2026-11-28",
            "x".into(),
            &mut fin
        ));
        assert!(register_resale(
            &mut orders,
            1,
            1800.0,
            "2026-11-28",
            "x".into(),
            &mut fin
        ));
        assert_eq!(fin.len(), 1);
        assert_eq!(fin[0].amount, 1800.0);
        assert!(fin[0].category.is_income());
        assert!(!can_resell(&orders[0]));
        assert!(!register_resale(
            &mut orders,
            1,
            1800.0,
            "2026-11-28",
            "x".into(),
            &mut fin
        ));
    }

    #[test]
    fn reference_cost_uses_stock_prices() {
        let o = order_of(2.0);
        assert_eq!(
            reference_cost(&o, &[cake()], &stock_items()),
            2.0 * (2.0 * 100.0 + 50.0)
        );
    }

    #[test]
    fn old_orders_without_new_fields_load() {
        let json = r#"{"number":1,"customer":"A","date":"2026-11-01","status":"completed","lines":[{"product_number":0,"name":"x","quantity":2,"unit_price":10,"final_price":20,"final_manual":false}]}"#;
        let mut o: Order = serde_json::from_str(json).unwrap();
        sanitize(std::slice::from_mut(&mut o), &mut OrderLayout::default());
        assert_eq!(o.total(), 20.0);
        assert!(o.consumed.is_empty());
        assert_eq!(o.cancel_recovered, None);
    }
}
