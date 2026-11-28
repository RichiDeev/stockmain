//! Formateo de números e importes según la configuración del usuario.

use super::settings::{Currency, NumberFormat, SymbolPosition};

/// Formatea `value` con `decimals` decimales, separadores del usuario.
pub fn format_number(value: f64, decimals: u8, nf: &NumberFormat) -> String {
    if !value.is_finite() {
        return "-".to_owned();
    }
    let raw = format!("{:.*}", decimals as usize, value.abs());
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (raw.as_str(), None),
    };

    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    let len = int_part.len();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0
            && (len - i) % 3 == 0
            && let Some(sep) = nf.thousands.as_char()
        {
            grouped.push(sep);
        }
        grouped.push(ch);
    }

    let mut out = grouped;
    if let Some(frac) = frac_part {
        out.push(nf.decimal.as_char());
        out.push_str(frac);
    }
    let is_zero = raw.chars().all(|c| c == '0' || c == '.');
    if value < 0.0 && !is_zero {
        out.insert(0, '-');
    }
    out
}

/// Formatea una cantidad (stock) con los decimales de cantidad configurados.
pub fn format_quantity(value: f64, nf: &NumberFormat) -> String {
    format_number(value, nf.quantity_decimals, nf)
}

/// Formatea un importe con símbolo de moneda.
pub fn format_money(value: f64, currency: &Currency, nf: &NumberFormat) -> String {
    let number = format_number(value, currency.decimals, nf);
    if currency.symbol.is_empty() {
        return number;
    }
    match currency.position {
        SymbolPosition::Before => format!("{} {}", currency.symbol, number),
        SymbolPosition::After => format!("{} {}", number, currency.symbol),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{DecimalSeparator, ThousandsSeparator};

    fn es() -> NumberFormat {
        NumberFormat::default()
    }

    #[test]
    fn groups_and_decimals() {
        assert_eq!(format_number(1234567.891, 2, &es()), "1.234.567,89");
        assert_eq!(format_number(999.0, 2, &es()), "999,00");
        assert_eq!(format_number(1000.0, 0, &es()), "1.000");
        assert_eq!(format_number(0.5, 3, &es()), "0,500");
    }

    #[test]
    fn negatives_and_negative_zero() {
        assert_eq!(format_number(-1234.5, 2, &es()), "-1.234,50");
        assert_eq!(format_number(-0.001, 2, &es()), "0,00");
    }

    #[test]
    fn english_style_and_none() {
        let nf = NumberFormat {
            decimal: DecimalSeparator::Dot,
            thousands: ThousandsSeparator::Comma,
            quantity_decimals: 2,
        };
        assert_eq!(format_number(1234567.891, 2, &nf), "1,234,567.89");
        let nf = NumberFormat {
            thousands: ThousandsSeparator::None,
            ..nf
        };
        assert_eq!(format_number(1234567.0, 1, &nf), "1234567.0");
    }

    #[test]
    fn money_position_and_non_finite() {
        let mut c = Currency::default();
        assert_eq!(format_money(1500.0, &c, &es()), "$ 1.500,00");
        c.position = SymbolPosition::After;
        assert_eq!(format_money(1500.0, &c, &es()), "1.500,00 $");
        c.symbol.clear();
        assert_eq!(format_money(1500.0, &c, &es()), "1.500,00");
        assert_eq!(format_number(f64::NAN, 2, &es()), "-");
    }
}
