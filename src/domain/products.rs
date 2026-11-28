// src/domain/products.rs
//! Productos: insumos tomados de Stock, costo base, precio de venta y margen.
//! Sin dependencias de UI ni de disco.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::settings::{MAX_DECIMALS, NumberFormat};
use super::stock::{
    AMOUNT_MAX, DESCRIPTION_MAX, NAME_MAX, StockItem, edit_text, fold, parse_amount,
};

pub const MAX_SUPPLIES: usize = 100;
pub const MAX_DISCOUNTS: usize = 20;
/// Tope del margen (%) para evitar valores absurdos.
pub const MARGIN_MAX: f64 = 1.0e6;

/// Cantidad de un insumo (elemento de Stock) usada por una unidad de producto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SupplyUse {
    /// "Nro elemento" del insumo en Stock.
    pub item_number: u32,
    pub quantity: f64,
}

/// Regla de descuento por cantidad: `cantidad >= min_quantity` → `percent` % de descuento.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct QtyDiscount {
    pub min_quantity: f64,
    pub percent: f64,
}

/// Descuento (%) que corresponde a `quantity`: el de la regla con mayor umbral que se cumple
/// (las reglas no se acumulan). 0 si no se cumple ninguna.
pub fn best_percent(rules: &[QtyDiscount], quantity: f64) -> f64 {
    rules
        .iter()
        .filter(|r| r.min_quantity > 0.0 && quantity >= r.min_quantity)
        .max_by(|a, b| a.min_quantity.total_cmp(&b.min_quantity))
        .map_or(0.0, |r| r.percent.clamp(0.0, 100.0))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Product {
    /// "Nro producto": identificador visible y único.
    pub number: u32,
    pub name: String,
    pub description: String,
    pub supplies: Vec<SupplyUse>,
    /// Precio de venta / referencia.
    pub sale_price: f64,
    /// Foto de carátula: nombre de archivo dentro de la carpeta `images` (vacío = sin foto).
    pub image: String,
    /// Descuentos por cantidad (se aplican en Pedidos), ordenados por umbral.
    pub discounts: Vec<QtyDiscount>,
}

/// Costo calculado de los insumos.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Cost {
    pub total: f64,
    /// Insumos que ya no existen en Stock (el costo es parcial).
    pub missing: usize,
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

fn round_to(v: f64, decimals: u8) -> f64 {
    let f = 10f64.powi(decimals as i32);
    (v * f).round() / f
}

fn first_free(used: &HashSet<u32>) -> u32 {
    (1..=u32::MAX)
        .find(|n| !used.contains(n))
        .unwrap_or(u32::MAX)
}

/// Costo de un conjunto de insumos con los precios actuales de Stock.
pub fn cost_of(supplies: &[SupplyUse], stock: &[StockItem]) -> Cost {
    let mut total = 0.0;
    let mut missing = 0;
    for s in supplies {
        match stock.iter().find(|i| i.number == s.item_number) {
            Some(it) => total += s.quantity * it.unit_price,
            None => missing += 1,
        }
    }
    Cost {
        total: if total.is_finite() { total } else { 0.0 },
        missing,
    }
}

impl Product {
    pub fn cost(&self, stock: &[StockItem]) -> Cost {
        cost_of(&self.supplies, stock)
    }
}

/// Margen sobre costo en %. `None` si el costo es 0.
pub fn margin_percent(cost: f64, price: f64) -> Option<f64> {
    (cost > 0.0).then(|| (price - cost) / cost * 100.0)
}

/// Precio de venta para un margen sobre costo dado.
pub fn price_from_margin(cost: f64, margin: f64, decimals: u8) -> f64 {
    round_to(cost * (1.0 + margin / 100.0), decimals)
}

/// Repara datos cargados de disco.
pub fn sanitize(products: &mut [Product]) {
    for p in products.iter_mut() {
        truncate_chars(&mut p.name, NAME_MAX);
        truncate_chars(&mut p.description, DESCRIPTION_MAX);
        p.sale_price = clean_amount(p.sale_price);
        super::clean_image_name(&mut p.image);
        let mut seen = HashSet::new();
        p.supplies.retain_mut(|s| {
            s.quantity = clean_amount(s.quantity);
            s.item_number != 0 && s.quantity > 0.0 && seen.insert(s.item_number)
        });
        p.supplies.truncate(MAX_SUPPLIES);
        let mut thresholds: Vec<f64> = Vec::new();
        p.discounts.retain_mut(|d| {
            let ok = d.min_quantity.is_finite()
                && d.min_quantity > 0.0
                && d.min_quantity <= AMOUNT_MAX
                && d.percent.is_finite()
                && d.percent > 0.0
                && d.percent <= 100.0
                && !thresholds.contains(&d.min_quantity);
            if ok {
                thresholds.push(d.min_quantity);
            }
            ok
        });
        p.discounts.truncate(MAX_DISCOUNTS);
        p.discounts
            .sort_by(|a, b| a.min_quantity.total_cmp(&b.min_quantity));
    }
    let mut used: HashSet<u32> = HashSet::new();
    let mut to_fix: Vec<usize> = Vec::new();
    for (i, p) in products.iter().enumerate() {
        if p.number == 0 || !used.insert(p.number) {
            to_fix.push(i);
        }
    }
    for i in to_fix {
        let n = first_free(&used);
        used.insert(n);
        products[i].number = n;
    }
    products.sort_by_key(|p| p.number);
}

pub fn next_number(products: &[Product]) -> u32 {
    let used: HashSet<u32> = products.iter().map(|p| p.number).collect();
    let candidate = products
        .iter()
        .map(|p| p.number)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    if used.contains(&candidate) {
        first_free(&used)
    } else {
        candidate
    }
}

/// `true` si todas las palabras de `query` aparecen en el nombre o la descripción.
pub fn matches(p: &Product, query: &str) -> bool {
    let q = fold(query);
    let mut terms = q.split_whitespace().peekable();
    if terms.peek().is_none() {
        return true;
    }
    let haystack = format!("{} {}", fold(&p.name), fold(&p.description));
    terms.all(|t| haystack.contains(t))
}

pub fn upsert(products: &mut Vec<Product>, editing: Option<u32>, product: Product) {
    match editing.and_then(|n| products.iter().position(|p| p.number == n)) {
        Some(pos) => products[pos] = product,
        None => products.push(product),
    }
    products.sort_by_key(|p| p.number);
}

pub fn remove(products: &mut Vec<Product>, number: u32) -> bool {
    let before = products.len();
    products.retain(|p| p.number != number);
    products.len() != before
}

/// Detecta que un elemento de Stock cambió de número (misma cantidad de elementos,
/// un número desapareció y uno nuevo apareció). Devuelve `(viejo, nuevo)`.
pub fn detect_renumber(before: &[u32], after: &[u32]) -> Option<(u32, u32)> {
    if before.len() != after.len() {
        return None;
    }
    let b: HashSet<u32> = before.iter().copied().collect();
    let a: HashSet<u32> = after.iter().copied().collect();
    let removed: Vec<u32> = b.difference(&a).copied().collect();
    let added: Vec<u32> = a.difference(&b).copied().collect();
    match (removed.as_slice(), added.as_slice()) {
        ([old], [new]) => Some((*old, *new)),
        _ => None,
    }
}

/// Mantiene los vínculos de insumos cuando un elemento de Stock cambia de número.
pub fn remap_supply_number(products: &mut [Product], old: u32, new: u32) {
    for p in products {
        for s in &mut p.supplies {
            if s.item_number == old {
                s.item_number = new;
            }
        }
    }
}

// ----------------------------------------------------------------- formulario

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PricingMode {
    /// El usuario edita el precio; el margen se calcula.
    #[default]
    Price,
    /// El usuario edita el margen; el precio se calcula.
    Margin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SupplyDraft {
    pub item_number: u32,
    pub quantity: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Number,
    NumberTaken,
    Name,
    Price,
    Margin,
    SupplyQuantity,
    SupplyMissing,
    DiscountQuantity,
    DiscountPercent,
    DiscountDuplicate,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DiscountDraft {
    pub min_quantity: String,
    pub percent: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ProductDraft {
    pub number: String,
    pub name: String,
    pub description: String,
    pub sale_price: String,
    pub margin: String,
    pub mode: PricingMode,
    pub supplies: Vec<SupplyDraft>,
    pub image: String,
    pub discounts: Vec<DiscountDraft>,
}

impl ProductDraft {
    pub fn blank(products: &[Product]) -> Self {
        Self {
            number: next_number(products).to_string(),
            sale_price: "0".to_owned(),
            ..Self::default()
        }
    }

    pub fn from_product(
        p: &Product,
        stock: &[StockItem],
        nf: &NumberFormat,
        price_decimals: u8,
    ) -> Self {
        let mut d = Self {
            number: p.number.to_string(),
            name: p.name.clone(),
            description: p.description.clone(),
            sale_price: edit_text(p.sale_price, nf),
            margin: String::new(),
            mode: PricingMode::Price,
            supplies: p
                .supplies
                .iter()
                .map(|s| SupplyDraft {
                    item_number: s.item_number,
                    quantity: edit_text(s.quantity, nf),
                })
                .collect(),
            image: p.image.clone(),
            discounts: p
                .discounts
                .iter()
                .map(|d| DiscountDraft {
                    min_quantity: edit_text(d.min_quantity, nf),
                    percent: edit_text(d.percent, nf),
                })
                .collect(),
        };
        d.sync(stock, nf, price_decimals);
        d
    }

    pub fn has_supply(&self, item_number: u32) -> bool {
        self.supplies.iter().any(|s| s.item_number == item_number)
    }

    pub fn add_supply(&mut self, item_number: u32) {
        if !self.has_supply(item_number) && self.supplies.len() < MAX_SUPPLIES {
            self.supplies.push(SupplyDraft {
                item_number,
                quantity: "1".to_owned(),
            });
        }
    }

    /// Costo actual según lo escrito (cantidades inválidas cuentan como 0).
    pub fn cost(&self, stock: &[StockItem], nf: &NumberFormat) -> Cost {
        let uses: Vec<SupplyUse> = self
            .supplies
            .iter()
            .map(|s| SupplyUse {
                item_number: s.item_number,
                quantity: parse_amount(&s.quantity, nf)
                    .filter(|q| (0.0..=AMOUNT_MAX).contains(q))
                    .unwrap_or(0.0),
            })
            .collect();
        cost_of(&uses, stock)
    }

    /// Mantiene coherentes precio y margen: el campo que NO se está editando se recalcula.
    pub fn sync(&mut self, stock: &[StockItem], nf: &NumberFormat, price_decimals: u8) {
        let cost = self.cost(stock, nf).total;
        match self.mode {
            PricingMode::Price => {
                self.margin = parse_amount(&self.sale_price, nf)
                    .and_then(|price| margin_percent(cost, price))
                    .map(|m| edit_text(round_to(m, 2), nf))
                    .unwrap_or_default();
            }
            PricingMode::Margin => {
                if let Some(m) = parse_amount(&self.margin, nf).filter(|m| *m <= MARGIN_MAX) {
                    self.sale_price = edit_text(price_from_margin(cost, m, price_decimals), nf);
                }
            }
        }
    }

    /// Valida y construye el producto. Devuelve todos los errores encontrados.
    pub fn build(
        &self,
        products: &[Product],
        editing: Option<u32>,
        stock: &[StockItem],
        nf: &NumberFormat,
        price_decimals: u8,
    ) -> Result<Product, Vec<DraftError>> {
        let mut errors = Vec::new();

        let number = match self.number.trim().parse::<u32>() {
            Ok(n) if n >= 1 => {
                if products.iter().any(|p| p.number == n && Some(n) != editing) {
                    errors.push(DraftError::NumberTaken);
                }
                n
            }
            _ => {
                errors.push(DraftError::Number);
                0
            }
        };

        let mut name = self.name.trim().to_owned();
        truncate_chars(&mut name, NAME_MAX);
        if name.is_empty() {
            errors.push(DraftError::Name);
        }
        let mut description = self.description.trim().to_owned();
        truncate_chars(&mut description, DESCRIPTION_MAX);

        // Insumos (si se repite un insumo, se suman las cantidades).
        let mut supplies: Vec<SupplyUse> = Vec::new();
        let mut bad_qty = false;
        let mut missing = false;
        for s in &self.supplies {
            if !stock.iter().any(|i| i.number == s.item_number) {
                missing = true;
            }
            match parse_amount(&s.quantity, nf) {
                Some(q) if q > 0.0 && q <= AMOUNT_MAX => {
                    let q = round_to(q, MAX_DECIMALS);
                    match supplies.iter_mut().find(|u| u.item_number == s.item_number) {
                        Some(u) => u.quantity = round_to(u.quantity + q, MAX_DECIMALS),
                        None => supplies.push(SupplyUse {
                            item_number: s.item_number,
                            quantity: q,
                        }),
                    }
                }
                _ => bad_qty = true,
            }
        }
        if bad_qty {
            errors.push(DraftError::SupplyQuantity);
        }
        if missing {
            errors.push(DraftError::SupplyMissing);
        }

        // Precio: escrito, o derivado del margen.
        let cost = cost_of(&supplies, stock).total;
        let sale_price = match self.mode {
            PricingMode::Price => match parse_amount(&self.sale_price, nf) {
                Some(v) if (0.0..=AMOUNT_MAX).contains(&v) => round_to(v, MAX_DECIMALS),
                _ => {
                    errors.push(DraftError::Price);
                    0.0
                }
            },
            PricingMode::Margin => match parse_amount(&self.margin, nf) {
                Some(m) if (0.0..=MARGIN_MAX).contains(&m) => {
                    let p = price_from_margin(cost, m, price_decimals);
                    if p <= AMOUNT_MAX {
                        p
                    } else {
                        errors.push(DraftError::Price);
                        0.0
                    }
                }
                _ => {
                    errors.push(DraftError::Margin);
                    0.0
                }
            },
        };

        // Descuentos por cantidad.
        let mut discounts: Vec<QtyDiscount> = Vec::new();
        let (mut bad_qty, mut bad_pct, mut dup) = (false, false, false);
        for d in &self.discounts {
            let q = parse_amount(&d.min_quantity, nf).filter(|q| *q > 0.0 && *q <= AMOUNT_MAX);
            let pc = parse_amount(&d.percent, nf).filter(|p| *p > 0.0 && *p <= 100.0);
            bad_qty |= q.is_none();
            bad_pct |= pc.is_none();
            if let (Some(q), Some(pc)) = (q, pc) {
                let q = round_to(q, MAX_DECIMALS);
                if discounts.iter().any(|x| x.min_quantity == q) {
                    dup = true;
                } else {
                    discounts.push(QtyDiscount {
                        min_quantity: q,
                        percent: round_to(pc, 2),
                    });
                }
            }
        }
        if bad_qty {
            errors.push(DraftError::DiscountQuantity);
        }
        if bad_pct {
            errors.push(DraftError::DiscountPercent);
        }
        if dup {
            errors.push(DraftError::DiscountDuplicate);
        }
        discounts.sort_by(|a, b| a.min_quantity.total_cmp(&b.min_quantity));

        if errors.is_empty() {
            Ok(Product {
                number,
                name,
                description,
                supplies,
                sale_price,
                image: self.image.clone(),
                discounts,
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

    fn st(n: u32, price: f64) -> StockItem {
        StockItem {
            number: n,
            name: format!("ins{n}"),
            unit_price: price,
            ..Default::default()
        }
    }

    fn stock() -> Vec<StockItem> {
        vec![st(1, 100.0), st(2, 50.0)]
    }

    fn prod(n: u32, name: &str) -> Product {
        Product {
            number: n,
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn cost_sums_and_flags_missing() {
        let sup = [
            SupplyUse {
                item_number: 1,
                quantity: 2.0,
            },
            SupplyUse {
                item_number: 2,
                quantity: 0.5,
            },
            SupplyUse {
                item_number: 9,
                quantity: 3.0,
            },
        ];
        let c = cost_of(&sup, &stock());
        assert_eq!(c.total, 225.0);
        assert_eq!(c.missing, 1);
    }

    #[test]
    fn margin_and_price_roundtrip() {
        assert_eq!(margin_percent(200.0, 300.0), Some(50.0));
        assert_eq!(margin_percent(0.0, 300.0), None);
        assert_eq!(price_from_margin(200.0, 50.0, 2), 300.0);
        assert_eq!(price_from_margin(333.33, 10.0, 2), 366.66);
    }

    #[test]
    fn draft_builds_with_price_and_with_margin() {
        let nf = es();
        let mut d = ProductDraft::blank(&[]);
        d.name = "Pan".into();
        d.add_supply(1);
        d.supplies[0].quantity = "2".into();
        d.add_supply(2);
        d.supplies[1].quantity = "1,5".into();
        assert_eq!(d.cost(&stock(), &nf).total, 275.0);

        d.sale_price = "400".into();
        let p = d.build(&[], None, &stock(), &nf, 2).unwrap();
        assert_eq!(p.sale_price, 400.0);
        assert_eq!(p.supplies.len(), 2);

        d.mode = PricingMode::Margin;
        d.margin = "20".into();
        let p = d.build(&[], None, &stock(), &nf, 2).unwrap();
        assert_eq!(p.sale_price, 330.0);
    }

    #[test]
    fn sync_keeps_price_and_margin_consistent() {
        let nf = es();
        let mut d = ProductDraft::blank(&[]);
        d.name = "Pan".into();
        d.add_supply(1); // costo 100
        d.sale_price = "150".into();
        d.sync(&stock(), &nf, 2);
        assert_eq!(d.margin, "50");
        d.mode = PricingMode::Margin;
        d.margin = "25".into();
        d.sync(&stock(), &nf, 2);
        assert_eq!(d.sale_price, "125");
    }

    #[test]
    fn draft_errors() {
        let nf = es();
        let existing = vec![prod(1, "a")];
        let mut d = ProductDraft::blank(&existing);
        assert_eq!(
            d.build(&existing, None, &stock(), &nf, 2),
            Err(vec![DraftError::Name])
        );
        d.name = "x".into();
        d.number = "1".into();
        d.add_supply(7); // no existe en Stock
        d.supplies[0].quantity = "0".into();
        d.sale_price = "abc".into();
        assert_eq!(
            d.build(&existing, None, &stock(), &nf, 2),
            Err(vec![
                DraftError::NumberTaken,
                DraftError::SupplyQuantity,
                DraftError::SupplyMissing,
                DraftError::Price
            ])
        );
        d.mode = PricingMode::Margin;
        d.margin = "-5".into();
        assert!(
            d.build(&existing, Some(1), &stock(), &nf, 2)
                .unwrap_err()
                .contains(&DraftError::Margin)
        );
    }

    #[test]
    fn sanitize_fixes_products() {
        let mut v = vec![
            Product {
                number: 0,
                sale_price: f64::NAN,
                supplies: vec![
                    SupplyUse {
                        item_number: 1,
                        quantity: 2.0,
                    },
                    SupplyUse {
                        item_number: 1,
                        quantity: 3.0,
                    },
                    SupplyUse {
                        item_number: 0,
                        quantity: 1.0,
                    },
                    SupplyUse {
                        item_number: 2,
                        quantity: -1.0,
                    },
                ],
                ..Default::default()
            },
            prod(1, "b"),
        ];
        sanitize(&mut v);
        assert_eq!(v.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 2]);
        let fixed = v.iter().find(|p| p.name.is_empty()).unwrap();
        assert_eq!(fixed.sale_price, 0.0);
        assert_eq!(fixed.supplies.len(), 1);
    }

    #[test]
    fn search_upsert_remove() {
        let mut v = vec![prod(1, "Pan lactal")];
        assert!(matches(&v[0], "LACTAL pan"));
        assert!(!matches(&v[0], "tarta"));
        upsert(&mut v, None, prod(5, "Tarta"));
        upsert(&mut v, Some(5), prod(3, "Tarta"));
        assert_eq!(v.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(next_number(&v), 4);
        assert!(remove(&mut v, 3));
        assert!(!remove(&mut v, 3));
    }

    #[test]
    fn image_survives_edit_roundtrip() {
        let nf = es();
        let p = Product {
            number: 1,
            name: "Pan".into(),
            image: "img_9.png".into(),
            ..Default::default()
        };
        let d = ProductDraft::from_product(&p, &stock(), &nf, 2);
        let built = d
            .build(std::slice::from_ref(&p), Some(1), &stock(), &nf, 2)
            .unwrap();
        assert_eq!(built.image, "img_9.png");
    }

    #[test]
    fn renumber_detection_and_remap() {
        assert_eq!(detect_renumber(&[1, 2, 3], &[1, 5, 3]), Some((2, 5)));
        assert_eq!(detect_renumber(&[1, 2, 3], &[1, 2]), None); // baja
        assert_eq!(detect_renumber(&[1, 2], &[1, 2, 3]), None); // alta
        assert_eq!(detect_renumber(&[1, 2], &[1, 2]), None); // sin cambios
        let mut v = vec![Product {
            number: 1,
            supplies: vec![SupplyUse {
                item_number: 2,
                quantity: 1.0,
            }],
            ..Default::default()
        }];
        remap_supply_number(&mut v, 2, 5);
        assert_eq!(v[0].supplies[0].item_number, 5);
    }

    #[test]
    fn discount_rules_pick_highest_threshold() {
        let rules = [
            QtyDiscount {
                min_quantity: 10.0,
                percent: 10.0,
            },
            QtyDiscount {
                min_quantity: 50.0,
                percent: 20.0,
            },
            QtyDiscount {
                min_quantity: 5.0,
                percent: 5.0,
            },
        ];
        assert_eq!(best_percent(&rules, 4.0), 0.0);
        assert_eq!(best_percent(&rules, 5.0), 5.0);
        assert_eq!(best_percent(&rules, 49.9), 10.0);
        assert_eq!(best_percent(&rules, 50.0), 20.0);
        assert_eq!(best_percent(&rules, 1000.0), 20.0);
        assert_eq!(best_percent(&[], 10.0), 0.0);
    }

    #[test]
    fn draft_validates_and_sorts_discounts() {
        let nf = es();
        let mut d = ProductDraft::blank(&[]);
        d.name = "Pan".into();
        d.discounts = vec![
            DiscountDraft {
                min_quantity: "20".into(),
                percent: "15".into(),
            },
            DiscountDraft {
                min_quantity: "10".into(),
                percent: "7,5".into(),
            },
        ];
        let p = d.build(&[], None, &stock(), &nf, 2).unwrap();
        assert_eq!(
            p.discounts
                .iter()
                .map(|r| r.min_quantity)
                .collect::<Vec<_>>(),
            [10.0, 20.0]
        );
        assert_eq!(p.discounts[0].percent, 7.5);
        let back = ProductDraft::from_product(&p, &stock(), &nf, 2);
        assert_eq!(
            back.build(std::slice::from_ref(&p), Some(p.number), &stock(), &nf, 2)
                .unwrap(),
            p
        );

        d.discounts = vec![
            DiscountDraft {
                min_quantity: "0".into(),
                percent: "10".into(),
            },
            DiscountDraft {
                min_quantity: "5".into(),
                percent: "101".into(),
            },
            DiscountDraft {
                min_quantity: "8".into(),
                percent: "10".into(),
            },
            DiscountDraft {
                min_quantity: "8".into(),
                percent: "12".into(),
            },
        ];
        let errs = d.build(&[], None, &stock(), &nf, 2).unwrap_err();
        assert!(errs.contains(&DraftError::DiscountQuantity));
        assert!(errs.contains(&DraftError::DiscountPercent));
        assert!(errs.contains(&DraftError::DiscountDuplicate));
    }

    #[test]
    fn sanitize_cleans_discounts() {
        let mut v = vec![Product {
            number: 1,
            discounts: vec![
                QtyDiscount {
                    min_quantity: 10.0,
                    percent: 10.0,
                },
                QtyDiscount {
                    min_quantity: 10.0,
                    percent: 20.0,
                },
                QtyDiscount {
                    min_quantity: f64::NAN,
                    percent: 5.0,
                },
                QtyDiscount {
                    min_quantity: 3.0,
                    percent: 0.0,
                },
                QtyDiscount {
                    min_quantity: 2.0,
                    percent: 150.0,
                },
                QtyDiscount {
                    min_quantity: 4.0,
                    percent: 5.0,
                },
            ],
            ..Default::default()
        }];
        sanitize(&mut v);
        assert_eq!(
            v[0].discounts,
            vec![
                QtyDiscount {
                    min_quantity: 4.0,
                    percent: 5.0
                },
                QtyDiscount {
                    min_quantity: 10.0,
                    percent: 10.0
                },
            ]
        );
    }
}
