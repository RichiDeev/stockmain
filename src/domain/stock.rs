// src/domain/stock.rs
//! Elementos de stock: modelo, validación de formularios, búsqueda y utilidades.
//! Sin dependencias de UI ni de disco.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::format::format_number;
use super::settings::{DecimalSeparator, MAX_DECIMALS, NumberFormat, ThousandsSeparator};

pub const NAME_MAX: usize = 120;
pub const DESCRIPTION_MAX: usize = 300;
/// Tope razonable para cantidades e importes (evita desbordes y valores absurdos).
pub const AMOUNT_MAX: f64 = 1.0e12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StockItem {
    /// "Nro elemento": identificador visible y único.
    pub number: u32,
    pub name: String,
    /// "Descripción / característica".
    pub description: String,
    /// Cantidad disponible.
    pub quantity: f64,
    /// Precio unitario o de costo.
    pub unit_price: f64,
    pub min_stock: f64,
    /// Foto de carátula: nombre de archivo dentro de la carpeta `images` (vacío = sin foto).
    pub image: String,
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

/// Repara datos cargados de disco: valores finitos, textos acotados y números únicos.
pub fn sanitize(items: &mut [StockItem]) {
    for it in items.iter_mut() {
        truncate_chars(&mut it.name, NAME_MAX);
        truncate_chars(&mut it.description, DESCRIPTION_MAX);
        it.quantity = clean_amount(it.quantity);
        it.unit_price = clean_amount(it.unit_price);
        it.min_stock = clean_amount(it.min_stock);
        super::clean_image_name(&mut it.image);
    }
    let mut used: HashSet<u32> = HashSet::new();
    let mut to_fix: Vec<usize> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if it.number == 0 || !used.insert(it.number) {
            to_fix.push(i);
        }
    }
    for i in to_fix {
        let n = first_free(&used);
        used.insert(n);
        items[i].number = n;
    }
    items.sort_by_key(|i| i.number);
}

/// Próximo número de elemento sugerido.
pub fn next_number(items: &[StockItem]) -> u32 {
    let used: HashSet<u32> = items.iter().map(|i| i.number).collect();
    let candidate = items
        .iter()
        .map(|i| i.number)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    if used.contains(&candidate) {
        first_free(&used)
    } else {
        candidate
    }
}

/// Minúsculas y sin tildes/ñ, para búsquedas tolerantes.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// `true` si todas las palabras de `query` aparecen en el nombre o la descripción.
pub fn matches(item: &StockItem, query: &str) -> bool {
    let q = fold(query);
    let mut terms = q.split_whitespace().peekable();
    if terms.peek().is_none() {
        return true;
    }
    let haystack = format!("{} {}", fold(&item.name), fold(&item.description));
    terms.all(|t| haystack.contains(t))
}

/// Inserta o reemplaza un elemento. `editing` es el número original si se está editando.
pub fn upsert(items: &mut Vec<StockItem>, editing: Option<u32>, item: StockItem) {
    match editing.and_then(|n| items.iter().position(|i| i.number == n)) {
        Some(pos) => items[pos] = item,
        None => items.push(item),
    }
    items.sort_by_key(|i| i.number);
}

/// Elimina por número. Devuelve `true` si existía.
pub fn remove(items: &mut Vec<StockItem>, number: u32) -> bool {
    let before = items.len();
    items.retain(|i| i.number != number);
    items.len() != before
}

/// Interpreta un número escrito por el usuario según su formato (coma/punto, miles).
/// Rechaza negativos, notación científica y cualquier carácter extraño.
pub fn parse_amount(text: &str, nf: &NumberFormat) -> Option<f64> {
    let t: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}')
        .collect();
    if t.is_empty() {
        return None;
    }
    // Dos separadores seguidos ("1..2", "1,,5") no son un número válido.
    let cs: Vec<char> = t.chars().collect();
    if cs
        .windows(2)
        .any(|w| !w[0].is_ascii_digit() && !w[1].is_ascii_digit())
    {
        return None;
    }
    let dec = nf.decimal.as_char();
    let thou = nf.thousands.as_char();

    let normalized: String = if t.contains(dec) {
        let mut s = t.clone();
        if let Some(th) = thou {
            s = s.replace(th, "");
        }
        s.replace(dec, ".")
    } else if let Some(th) = thou.filter(|c| *c == '.' || *c == ',') {
        // Un único separador de miles con ≠3 dígitos detrás se interpreta como decimal ("12.5").
        let parts: Vec<&str> = t.split(th).collect();
        if parts.len() == 2 && parts[1].len() != 3 {
            format!("{}.{}", parts[0], parts[1])
        } else {
            t.replace(th, "")
        }
    } else if let Some(th) = thou {
        t.replace(th, "")
    } else {
        t.clone()
    };

    let valid = normalized.chars().all(|c| c.is_ascii_digit() || c == '.')
        && normalized.matches('.').count() <= 1
        && normalized.chars().any(|c| c.is_ascii_digit());
    if !valid {
        return None;
    }
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Texto editable de un valor: sin separador de miles y sin ceros sobrantes.
pub fn edit_text(value: f64, nf: &NumberFormat) -> String {
    let plain = NumberFormat {
        decimal: nf.decimal,
        thousands: ThousandsSeparator::None,
        quantity_decimals: nf.quantity_decimals,
    };
    let mut s = format_number(value, MAX_DECIMALS, &plain);
    let dec = match nf.decimal {
        DecimalSeparator::Comma => ',',
        DecimalSeparator::Dot => '.',
    };
    if s.contains(dec) {
        s = s.trim_end_matches('0').trim_end_matches(dec).to_owned();
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Number,
    NumberTaken,
    Name,
    Quantity,
    Price,
    MinStock,
}

/// Valores en crudo (texto) de un formulario de alta/edición.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StockDraft {
    pub number: String,
    pub name: String,
    pub description: String,
    pub quantity: String,
    pub unit_price: String,
    pub min_stock: String,
    pub image: String,
}

impl StockDraft {
    /// Formulario vacío con el próximo número sugerido.
    pub fn blank(items: &[StockItem]) -> Self {
        Self {
            number: next_number(items).to_string(),
            quantity: "0".to_owned(),
            unit_price: "0".to_owned(),
            min_stock: "0".to_owned(),
            ..Self::default()
        }
    }

    pub fn from_item(item: &StockItem, nf: &NumberFormat) -> Self {
        Self {
            number: item.number.to_string(),
            name: item.name.clone(),
            description: item.description.clone(),
            quantity: edit_text(item.quantity, nf),
            unit_price: edit_text(item.unit_price, nf),
            min_stock: edit_text(item.min_stock, nf),
            image: item.image.clone(),
        }
    }

    /// Valida y construye el elemento. Devuelve todos los errores encontrados.
    pub fn build(
        &self,
        items: &[StockItem],
        editing: Option<u32>,
        nf: &NumberFormat,
    ) -> Result<StockItem, Vec<DraftError>> {
        let mut errors = Vec::new();

        let number = match self.number.trim().parse::<u32>() {
            Ok(n) if n >= 1 => {
                if items.iter().any(|i| i.number == n && Some(n) != editing) {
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

        let mut amount = |text: &str, err: DraftError| -> f64 {
            match parse_amount(text, nf) {
                Some(v) if (0.0..=AMOUNT_MAX).contains(&v) => round_to(v, MAX_DECIMALS),
                _ => {
                    errors.push(err);
                    0.0
                }
            }
        };
        let quantity = amount(&self.quantity, DraftError::Quantity);
        let unit_price = amount(&self.unit_price, DraftError::Price);
        let min_stock = amount(&self.min_stock, DraftError::MinStock);

        if errors.is_empty() {
            Ok(StockItem {
                number,
                name,
                description,
                quantity,
                unit_price,
                min_stock,
                image: self.image.clone(),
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
        NumberFormat::default() // coma decimal, punto de miles
    }

    fn item(n: u32, name: &str, desc: &str) -> StockItem {
        StockItem {
            number: n,
            name: name.into(),
            description: desc.into(),
            ..Default::default()
        }
    }

    #[test]
    fn parse_amount_variants() {
        let nf = es();
        assert_eq!(parse_amount("1234,5", &nf), Some(1234.5));
        assert_eq!(parse_amount("1.234,5", &nf), Some(1234.5));
        assert_eq!(parse_amount("1.234", &nf), Some(1234.0));
        assert_eq!(parse_amount("12.5", &nf), Some(12.5));
        assert_eq!(parse_amount(" 7 ", &nf), Some(7.0));
        assert_eq!(parse_amount("0", &nf), Some(0.0));
        for bad in ["", "abc", "-5", "1e3", "1,2,3", ",", "1..2", "inf", "NaN"] {
            assert_eq!(parse_amount(bad, &nf), None, "{bad:?}");
        }
    }

    #[test]
    fn edit_text_roundtrips() {
        let nf = es();
        assert_eq!(edit_text(1234.5, &nf), "1234,5");
        assert_eq!(edit_text(10.0, &nf), "10");
        assert_eq!(edit_text(0.125, &nf), "0,125");
        assert_eq!(parse_amount(&edit_text(0.125, &nf), &nf), Some(0.125));
    }

    #[test]
    fn search_ignores_case_accents_and_needs_all_terms() {
        let it = item(1, "Azúcar", "Bolsa de 1 kg, refinada");
        assert!(matches(&it, ""));
        assert!(matches(&it, "AZUCAR"));
        assert!(matches(&it, "bolsa refinada"));
        assert!(matches(&it, "kg"));
        assert!(!matches(&it, "azucar sal"));
        assert!(matches(&item(2, "Ñandú", ""), "nandu"));
    }

    #[test]
    fn next_number_and_upsert_remove() {
        let mut items = vec![item(1, "a", ""), item(5, "b", "")];
        assert_eq!(next_number(&items), 6);
        assert_eq!(next_number(&[]), 1);
        upsert(&mut items, None, item(3, "c", ""));
        assert_eq!(
            items.iter().map(|i| i.number).collect::<Vec<_>>(),
            [1, 3, 5]
        );
        upsert(&mut items, Some(3), item(9, "c2", ""));
        assert_eq!(
            items.iter().map(|i| i.number).collect::<Vec<_>>(),
            [1, 5, 9]
        );
        assert!(remove(&mut items, 5));
        assert!(!remove(&mut items, 5));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn draft_validation() {
        let nf = es();
        let items = vec![item(1, "a", "")];
        let mut d = StockDraft::blank(&items);
        assert_eq!(d.number, "2");
        assert_eq!(d.build(&items, None, &nf), Err(vec![DraftError::Name]));

        d.name = "  Harina  ".into();
        d.quantity = "1.250,5".into();
        d.unit_price = "1890,55".into();
        d.min_stock = "200".into();
        let built = d.build(&items, None, &nf).unwrap();
        assert_eq!(built.name, "Harina");
        assert_eq!(built.quantity, 1250.5);
        assert_eq!(built.unit_price, 1890.55);

        d.number = "1".into();
        assert_eq!(
            d.build(&items, None, &nf),
            Err(vec![DraftError::NumberTaken])
        );
        assert!(d.build(&items, Some(1), &nf).is_ok()); // editar el propio número es válido

        d.number = "0".into();
        d.quantity = "-1".into();
        d.unit_price = "x".into();
        d.min_stock = "9999999999999".into();
        assert_eq!(
            d.build(&items, None, &nf),
            Err(vec![
                DraftError::Number,
                DraftError::Quantity,
                DraftError::Price,
                DraftError::MinStock
            ])
        );
    }

    #[test]
    fn image_is_kept_between_item_draft_and_item() {
        let nf = NumberFormat::default();
        let mut it = item(1, "a", "");
        it.image = "img_1.png".into();
        let d = StockDraft::from_item(&it, &nf);
        let built = d.build(&[it.clone()], Some(1), &nf).unwrap();
        assert_eq!(built.image, "img_1.png");
    }

    #[test]
    fn sanitize_fixes_duplicates_zero_and_non_finite() {
        let mut items = vec![
            StockItem {
                number: 2,
                quantity: f64::INFINITY,
                unit_price: -4.0,
                ..Default::default()
            },
            item(2, "dup", ""),
            item(0, "cero", ""),
            item(1, "ok", ""),
        ];
        sanitize(&mut items);
        let nums: Vec<u32> = items.iter().map(|i| i.number).collect();
        assert_eq!(nums, [1, 2, 3, 4]);
        assert_eq!(items.iter().find(|i| i.number == 2).unwrap().quantity, 0.0);
        assert!(items.iter().all(|i| i.unit_price >= 0.0));
    }
}
