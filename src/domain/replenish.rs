// src/domain/replenish.rs
//! Reposición de stock: suma cantidad a un elemento, actualiza su precio unitario y registra
//! el gasto en Gastos y Ganancias. Sin dependencias de UI ni de disco.

use super::finance::{self, Category, FinanceEntry};
use super::orders::{iso_date, parse_date};
use super::settings::{MAX_DECIMALS, NumberFormat};
use super::stock::{AMOUNT_MAX, StockItem, edit_text, parse_amount};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Item,
    Quantity,
    UnitPrice,
    Expense,
    Date,
}

/// Valores en crudo (texto) del formulario «Reponer elemento».
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ReplenishDraft {
    /// "Nro elemento" elegido (0 = ninguno).
    pub item_number: u32,
    pub quantity: String,
    pub unit_price: String,
    /// Gasto escrito a mano; vacío = se calcula como cantidad × precio unitario.
    pub expense: String,
    pub expense_manual: bool,
    pub date: String,
    /// Texto del buscador por número o nombre.
    pub filter: String,
}

/// Resultado de validar el formulario.
#[derive(Clone, Debug, PartialEq)]
pub struct Replenishment {
    pub item_number: u32,
    pub quantity: f64,
    pub unit_price: f64,
    /// 0 = no se registra gasto.
    pub expense: f64,
    pub date: String,
}

fn round(v: f64) -> f64 {
    let f = 10f64.powi(MAX_DECIMALS as i32);
    (v * f).round() / f
}

impl ReplenishDraft {
    pub fn blank(today: &str) -> Self {
        Self {
            date: super::orders::display_date(today),
            ..Self::default()
        }
    }

    /// Elige un elemento: el precio unitario se precarga con el actual.
    pub fn pick(&mut self, item: &StockItem, nf: &NumberFormat) {
        self.item_number = item.number;
        self.unit_price = edit_text(item.unit_price, nf);
        self.sync(nf);
    }

    pub fn clear_item(&mut self) {
        self.item_number = 0;
        self.unit_price.clear();
        self.expense.clear();
        self.expense_manual = false;
    }

    /// Si el gasto no se escribió a mano, vale cantidad × precio unitario.
    pub fn sync(&mut self, nf: &NumberFormat) {
        if self.expense_manual {
            return;
        }
        self.expense = match (
            parse_amount(&self.quantity, nf),
            parse_amount(&self.unit_price, nf),
        ) {
            (Some(q), Some(u)) if q > 0.0 && u >= 0.0 => edit_text(round(q * u), nf),
            _ => String::new(),
        };
    }

    pub fn build(
        &self,
        stock: &[StockItem],
        nf: &NumberFormat,
    ) -> Result<Replenishment, Vec<DraftError>> {
        let mut errors = Vec::new();
        if !stock.iter().any(|i| i.number == self.item_number) {
            errors.push(DraftError::Item);
        }
        let quantity = match parse_amount(&self.quantity, nf) {
            Some(q) if q > 0.0 && q <= AMOUNT_MAX => round(q),
            _ => {
                errors.push(DraftError::Quantity);
                0.0
            }
        };
        let unit_price = match parse_amount(&self.unit_price, nf) {
            Some(u) if (0.0..=AMOUNT_MAX).contains(&u) => round(u),
            _ => {
                errors.push(DraftError::UnitPrice);
                0.0
            }
        };
        let expense = if self.expense.trim().is_empty() {
            round((quantity * unit_price).clamp(0.0, AMOUNT_MAX))
        } else {
            match parse_amount(&self.expense, nf) {
                Some(v) if (0.0..=AMOUNT_MAX).contains(&v) => round(v),
                _ => {
                    errors.push(DraftError::Expense);
                    0.0
                }
            }
        };
        let date = match parse_date(&self.date) {
            Some(d) => iso_date(d),
            None => {
                errors.push(DraftError::Date);
                String::new()
            }
        };
        if errors.is_empty() {
            Ok(Replenishment {
                item_number: self.item_number,
                quantity,
                unit_price,
                expense,
                date,
            })
        } else {
            Err(errors)
        }
    }
}

/// Aplica la reposición: suma la cantidad, fija el nuevo precio unitario y, si el gasto es
/// mayor a 0, lo registra como «Reposición de stock». `description` ya viene traducida.
/// Devuelve `false` si el elemento no existe (no cambia nada).
pub fn apply(
    stock: &mut [StockItem],
    finance_entries: &mut Vec<FinanceEntry>,
    r: &Replenishment,
    description: String,
) -> bool {
    let Some(item) = stock.iter_mut().find(|i| i.number == r.item_number) else {
        return false;
    };
    item.quantity = round((item.quantity + r.quantity).clamp(0.0, AMOUNT_MAX));
    item.unit_price = r.unit_price;
    if r.expense > 0.0 {
        finance::upsert(
            finance_entries,
            None,
            FinanceEntry {
                id: 0,
                date: r.date.clone(),
                category: Category::StockPurchase,
                description,
                amount: r.expense,
            },
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nf() -> NumberFormat {
        NumberFormat::default()
    }

    fn stock() -> Vec<StockItem> {
        vec![StockItem {
            number: 7,
            name: "Harina".into(),
            quantity: 2.0,
            unit_price: 100.0,
            ..StockItem::default()
        }]
    }

    #[test]
    fn expense_defaults_to_quantity_times_price() {
        let n = nf();
        let s = stock();
        let mut d = ReplenishDraft::blank("2026-11-27");
        d.pick(&s[0], &n);
        d.quantity = "10".into();
        d.unit_price = "120".into();
        d.sync(&n);
        assert_eq!(d.expense, "1200");
        let r = d.build(&s, &n).unwrap();
        assert_eq!((r.quantity, r.unit_price, r.expense), (10.0, 120.0, 1200.0));
        assert_eq!(r.date, "2026-11-27");
    }

    #[test]
    fn manual_expense_is_kept() {
        let n = nf();
        let s = stock();
        let mut d = ReplenishDraft::blank("2026-11-27");
        d.pick(&s[0], &n);
        d.quantity = "10".into();
        d.expense = "900".into();
        d.expense_manual = true;
        d.sync(&n);
        assert_eq!(d.build(&s, &n).unwrap().expense, 900.0);
    }

    #[test]
    fn validation_errors() {
        let n = nf();
        let s = stock();
        let d = ReplenishDraft::default();
        let e = d.build(&s, &n).unwrap_err();
        assert!(e.contains(&DraftError::Item));
        assert!(e.contains(&DraftError::Quantity));
        assert!(e.contains(&DraftError::UnitPrice));
        assert!(e.contains(&DraftError::Date));
    }

    #[test]
    fn apply_updates_stock_and_registers_one_expense() {
        let n = nf();
        let mut s = stock();
        let mut fin = Vec::new();
        let mut d = ReplenishDraft::blank("2026-11-27");
        d.pick(&s[0], &n);
        d.quantity = "3".into();
        d.unit_price = "150".into();
        d.sync(&n);
        let r = d.build(&s, &n).unwrap();
        assert!(apply(&mut s, &mut fin, &r, "Reposición: Harina ×3".into()));
        assert_eq!(s[0].quantity, 5.0);
        assert_eq!(s[0].unit_price, 150.0);
        assert_eq!(fin.len(), 1);
        assert_eq!(fin[0].category, Category::StockPurchase);
        assert_eq!(fin[0].amount, 450.0);
    }

    #[test]
    fn zero_expense_registers_nothing() {
        let mut s = stock();
        let mut fin = Vec::new();
        let r = Replenishment {
            item_number: 7,
            quantity: 1.0,
            unit_price: 0.0,
            expense: 0.0,
            date: "2026-11-27".into(),
        };
        assert!(apply(&mut s, &mut fin, &r, String::new()));
        assert!(fin.is_empty());
        assert!(!apply(
            &mut s,
            &mut fin,
            &Replenishment {
                item_number: 99,
                ..r
            },
            String::new()
        ));
    }
}
