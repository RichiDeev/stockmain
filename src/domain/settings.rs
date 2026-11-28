// src/domain/settings.rs
//! Modelos serializables de la configuración (moneda, formato, apariencia, columnas).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Es,
    En,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Spacious,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SymbolPosition {
    #[default]
    Before,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DecimalSeparator {
    #[default]
    Comma,
    Dot,
}

impl DecimalSeparator {
    pub fn as_char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Dot => '.',
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThousandsSeparator {
    None,
    #[default]
    Dot,
    Comma,
    Space,
    Apostrophe,
}

impl ThousandsSeparator {
    pub fn as_char(self) -> Option<char> {
        match self {
            Self::None => None,
            Self::Dot => Some('.'),
            Self::Comma => Some(','),
            Self::Space => Some(' '),
            Self::Apostrophe => Some('\''),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Currency {
    pub code: String,
    pub symbol: String,
    pub position: SymbolPosition,
    pub decimals: u8,
}

impl Default for Currency {
    fn default() -> Self {
        Self {
            code: "ARS".to_owned(),
            symbol: "$".to_owned(),
            position: SymbolPosition::Before,
            decimals: 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NumberFormat {
    pub decimal: DecimalSeparator,
    pub thousands: ThousandsSeparator,
    pub quantity_decimals: u8,
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self {
            decimal: DecimalSeparator::Comma,
            thousands: ThousandsSeparator::Dot,
            quantity_decimals: 2,
        }
    }
}

/// Columnas opcionales de las tablas de ítems. "Nombre" y "Stock" siempre se muestran.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnVisibility {
    pub code: bool,
    pub category: bool,
    pub unit: bool,
    pub min_stock: bool,
    pub price: bool,
    pub unit_cost: bool,
    pub supplies_cost: bool,
    pub expiry: bool,
}

impl Default for ColumnVisibility {
    fn default() -> Self {
        Self {
            code: true,
            category: true,
            unit: true,
            min_stock: true,
            price: true,
            unit_cost: true,
            supplies_cost: true,
            expiry: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    pub theme: Theme,
    pub density: Density,
    pub currency: Currency,
    pub number_format: NumberFormat,
    pub columns: ColumnVisibility,
}

pub const MAX_DECIMALS: u8 = 4;

fn truncate_chars(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s.chars().take(max).collect();
    }
}

impl Settings {
    /// Deja la configuración en un estado coherente (límites y separadores).
    pub fn sanitize(&mut self) {
        self.currency.decimals = self.currency.decimals.min(MAX_DECIMALS);
        self.number_format.quantity_decimals =
            self.number_format.quantity_decimals.min(MAX_DECIMALS);
        self.fix_separators();
        truncate_chars(&mut self.currency.code, 5);
        truncate_chars(&mut self.currency.symbol, 5);
    }

    /// El separador de miles nunca puede coincidir con el decimal.
    pub fn fix_separators(&mut self) {
        let nf = &mut self.number_format;
        if nf.thousands.as_char() == Some(nf.decimal.as_char()) {
            nf.thousands = match nf.decimal {
                DecimalSeparator::Comma => ThousandsSeparator::Dot,
                DecimalSeparator::Dot => ThousandsSeparator::Comma,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps_and_fixes() {
        let mut s = Settings::default();
        s.currency.decimals = 99;
        s.number_format.decimal = DecimalSeparator::Dot;
        s.number_format.thousands = ThousandsSeparator::Dot;
        s.currency.symbol = "ABCDEFGHIJ".into();
        s.sanitize();
        assert_eq!(s.currency.decimals, MAX_DECIMALS);
        assert_eq!(s.number_format.thousands, ThousandsSeparator::Comma);
        assert_eq!(s.currency.symbol.chars().count(), 5);
    }
}
