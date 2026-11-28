//! Proveedores: nombre, link de página, descripción corta y teléfono o correo.
//! Sin dependencias de UI ni de disco.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::stock::fold;

pub const NAME_MAX: usize = 120;
pub const URL_MAX: usize = 300;
pub const DESCRIPTION_MAX: usize = 200;
pub const CONTACT_MAX: usize = 120;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Supplier {
    pub id: u32,
    pub name: String,
    /// Link de la página tal como lo escribió el usuario.
    pub url: String,
    pub description: String,
    /// Teléfono o correo.
    pub contact: String,
}

fn truncate_chars(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s.chars().take(max).collect();
    }
}

/// Dirección lista para abrir en el navegador. Sólo `http` y `https`: si no tiene esquema se
/// agrega `https://`. Devuelve `None` si está vacía o no es una dirección web válida.
pub fn normalized_url(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        t.to_owned()
    } else if t.contains("://") || lower.starts_with("javascript:") || lower.starts_with("mailto:")
    {
        return None;
    } else {
        format!("https://{t}")
    };
    let host = full.split("://").nth(1).unwrap_or("");
    let host = host.split(['/', '?', '#']).next().unwrap_or("");
    (host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.len() > 3)
        .then_some(full)
}

fn first_free(used: &HashSet<u32>) -> u32 {
    (1..=u32::MAX)
        .find(|n| !used.contains(n))
        .unwrap_or(u32::MAX)
}

fn next_id(items: &[Supplier]) -> u32 {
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
pub fn sanitize(items: &mut [Supplier]) {
    for s in items.iter_mut() {
        truncate_chars(&mut s.name, NAME_MAX);
        truncate_chars(&mut s.url, URL_MAX);
        truncate_chars(&mut s.description, DESCRIPTION_MAX);
        truncate_chars(&mut s.contact, CONTACT_MAX);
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

/// `true` si todas las palabras de `query` aparecen en nombre, descripción, contacto o link.
pub fn matches(s: &Supplier, query: &str) -> bool {
    let q = fold(query);
    let mut terms = q.split_whitespace().peekable();
    if terms.peek().is_none() {
        return true;
    }
    let hay = format!(
        "{} {} {} {}",
        fold(&s.name),
        fold(&s.description),
        fold(&s.contact),
        fold(&s.url)
    );
    terms.all(|t| hay.contains(t))
}

/// Inserta o reemplaza un proveedor (asigna el id si es nuevo). Devuelve el id.
pub fn upsert(items: &mut Vec<Supplier>, editing: Option<u32>, mut item: Supplier) -> u32 {
    match editing.and_then(|id| items.iter().position(|s| s.id == id)) {
        Some(pos) => {
            item.id = items[pos].id;
            items[pos] = item;
            items[pos].id
        }
        None => {
            item.id = next_id(items);
            let id = item.id;
            items.push(item);
            id
        }
    }
}

pub fn remove(items: &mut Vec<Supplier>, id: u32) -> bool {
    let before = items.len();
    items.retain(|s| s.id != id);
    items.len() != before
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    Name,
    Url,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SupplierDraft {
    pub name: String,
    pub url: String,
    pub description: String,
    pub contact: String,
}

impl SupplierDraft {
    pub fn from_supplier(s: &Supplier) -> Self {
        Self {
            name: s.name.clone(),
            url: s.url.clone(),
            description: s.description.clone(),
            contact: s.contact.clone(),
        }
    }

    /// Valida y construye el proveedor (con `id` 0: lo asigna `upsert`).
    pub fn build(&self) -> Result<Supplier, Vec<DraftError>> {
        let mut errors = Vec::new();
        let mut name = self.name.trim().to_owned();
        truncate_chars(&mut name, NAME_MAX);
        if name.is_empty() {
            errors.push(DraftError::Name);
        }
        let mut url = self.url.trim().to_owned();
        truncate_chars(&mut url, URL_MAX);
        if !url.is_empty() && normalized_url(&url).is_none() {
            errors.push(DraftError::Url);
        }
        let mut description = self.description.trim().to_owned();
        truncate_chars(&mut description, DESCRIPTION_MAX);
        let mut contact = self.contact.trim().to_owned();
        truncate_chars(&mut contact, CONTACT_MAX);
        if errors.is_empty() {
            Ok(Supplier {
                id: 0,
                name,
                url,
                description,
                contact,
            })
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sup(name: &str) -> Supplier {
        Supplier {
            name: name.into(),
            ..Supplier::default()
        }
    }

    #[test]
    fn urls_are_normalized_and_restricted() {
        assert_eq!(
            normalized_url("ejemplo.com").as_deref(),
            Some("https://ejemplo.com")
        );
        assert_eq!(
            normalized_url(" HTTP://a.com/x?y=1 ").as_deref(),
            Some("HTTP://a.com/x?y=1")
        );
        assert_eq!(
            normalized_url("www.a.com.ar/p").as_deref(),
            Some("https://www.a.com.ar/p")
        );
        for bad in [
            "",
            "   ",
            "javascript:alert(1)",
            "file:///c:/x",
            "ftp://a.com",
            "mailto:a@b.com",
            "sin punto",
            "a b.com",
            "https://",
            "https://localhost",
            "https://.com",
        ] {
            assert_eq!(normalized_url(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn draft_validates() {
        let mut d = SupplierDraft::default();
        assert_eq!(d.build(), Err(vec![DraftError::Name]));
        d.name = " Distribuidora Sur ".into();
        d.url = "file:///x".into();
        assert_eq!(d.build(), Err(vec![DraftError::Url]));
        d.url = "sur.com.ar".into();
        d.contact = " 11 5555-1234 ".into();
        let s = d.build().unwrap();
        assert_eq!(
            (s.name.as_str(), s.contact.as_str()),
            ("Distribuidora Sur", "11 5555-1234")
        );
        assert_eq!(SupplierDraft::from_supplier(&s).build().unwrap(), s);
    }

    #[test]
    fn upsert_remove_search_sanitize() {
        let mut v = Vec::new();
        assert_eq!(upsert(&mut v, None, sup("A")), 1);
        assert_eq!(upsert(&mut v, None, sup("B")), 2);
        assert_eq!(upsert(&mut v, Some(1), sup("A2")), 1);
        assert_eq!(v[0].name, "A2");
        assert!(remove(&mut v, 2));
        assert!(!remove(&mut v, 2));

        let mut s = sup("Panadería Ñandú");
        s.contact = "ventas@nandu.com".into();
        assert!(matches(&s, "NANDU ventas"));
        assert!(!matches(&s, "otro"));

        let mut bad = vec![
            Supplier {
                id: 0,
                name: "x".repeat(500),
                ..Supplier::default()
            },
            Supplier {
                id: 4,
                ..Supplier::default()
            },
            Supplier {
                id: 4,
                ..Supplier::default()
            },
        ];
        sanitize(&mut bad);
        assert_eq!(bad.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 2, 4]);
        assert_eq!(bad[0].name.chars().count(), NAME_MAX);
    }
}
