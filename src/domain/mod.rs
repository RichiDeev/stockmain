// src/domain/mod.rs
//! Lógica de dominio: modelos de datos y reglas. No depende de la UI ni del disco.

pub mod calculator;
pub mod finance;
pub mod format;
pub mod orders;
pub mod products;
pub mod replenish;
pub mod settings;
pub mod stock;
pub mod suppliers;

use serde::{Deserialize, Serialize};

pub use calculator::Scenario;
pub use finance::FinanceEntry;
pub use orders::{Order, OrderLayout};
pub use products::Product;
pub use settings::Settings;
pub use stock::StockItem;
pub use suppliers::Supplier;

/// Versión actual del esquema del archivo `.json`.
/// v1: sólo configuración. v2: agrega la lista de stock. v3: agrega productos.
/// v4: agrega la vista preferida (detalle/mosaicos) y la foto de carátula de cada ítem.
/// v5: agrega los pedidos (planilla) y sus columnas personalizadas.
/// v6: los pedidos tienen fecha, varias líneas de producto, ajuste, seña y la vista preferida.
/// v7: agrega los registros manuales de gastos e ingresos.
/// v8: agrega proveedores y escenarios guardados de la calculadora.
/// v9: descuentos por cantidad en productos y pedidos, y stock consumido / cancelaciones
/// de pedidos.
pub const SCHEMA_VERSION: u32 = 9;

/// Máximo de caracteres del nombre de archivo de una imagen.
pub const IMAGE_NAME_MAX: usize = 100;

/// Forma de mostrar un listado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    /// Tabla con columnas.
    #[default]
    Detail,
    /// Tarjetas (mosaicos) con foto.
    Tiles,
}

/// Vista preferida de cada módulo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewModes {
    pub stock: ViewMode,
    pub products: ViewMode,
    pub orders: ViewMode,
}

/// Deja `name` como un nombre de archivo simple y seguro (sin rutas ni `..`) o lo vacía.
/// Evita que un `.json` manipulado apunte fuera de la carpeta de imágenes.
pub fn clean_image_name(name: &mut String) {
    let ok = !name.is_empty()
        && name.chars().count() <= IMAGE_NAME_MAX
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !ok {
        name.clear();
    }
}

/// Contenido completo del archivo `data.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub schema_version: u32,
    pub settings: Settings,
    pub stock: Vec<StockItem>,
    pub products: Vec<Product>,
    pub view_modes: ViewModes,
    pub orders: Vec<Order>,
    pub order_layout: OrderLayout,
    pub finance: Vec<FinanceEntry>,
    pub suppliers: Vec<Supplier>,
    pub scenarios: Vec<Scenario>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            stock: Vec::new(),
            products: Vec::new(),
            view_modes: ViewModes::default(),
            orders: Vec::new(),
            order_layout: OrderLayout::default(),
            finance: Vec::new(),
            suppliers: Vec::new(),
            scenarios: Vec::new(),
        }
    }
}

impl AppData {
    /// Deja todos los datos en un estado coherente (límites, números únicos, sin NaN, productos válidos).
    pub fn sanitize(&mut self) {
        self.settings.sanitize();
        stock::sanitize(&mut self.stock);
        products::sanitize(&mut self.products);
        orders::sanitize(&mut self.orders, &mut self.order_layout);
        finance::sanitize(&mut self.finance);
        suppliers::sanitize(&mut self.suppliers);
        calculator::sanitize(&mut self.scenarios);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{Currency, Theme};

    #[test]
    fn legacy_business_fields_are_ignored() {
        let d: AppData = serde_json::from_str(
            r#"{"schema_version":1,"settings":{"business":{"name":"X","tax_id":"1"},"theme":"dark"}}"#,
        )
        .unwrap();
        assert_eq!(d.settings.theme, Theme::Dark);
        assert!(d.stock.is_empty());
    }

    #[test]
    fn missing_fields_use_defaults() {
        let d: AppData = serde_json::from_str("{}").unwrap();
        assert_eq!(d, AppData::default());
        let d: AppData = serde_json::from_str(r#"{"settings":{"theme":"dark"}}"#).unwrap();
        assert_eq!(d.settings.theme, Theme::Dark);
        assert_eq!(d.settings.currency, Currency::default());
    }

    #[test]
    fn sanitize_cleans_stock() {
        let mut d = AppData::default();
        d.stock.push(StockItem {
            number: 0,
            quantity: f64::NAN,
            ..StockItem::default()
        });
        d.sanitize();
        assert_eq!(d.stock[0].number, 1);
        assert_eq!(d.stock[0].quantity, 0.0);
    }

    #[test]
    fn v2_files_without_products_load() {
        let d: AppData = serde_json::from_str(
            r#"{"schema_version":2,"stock":[{"number":1,"name":"a","unit_price":5}]}"#,
        )
        .unwrap();
        assert_eq!(d.stock.len(), 1);
        assert!(d.products.is_empty());
    }

    #[test]
    fn view_mode_defaults_and_roundtrips() {
        let d: AppData = serde_json::from_str(r#"{"schema_version":3}"#).unwrap();
        assert_eq!(d.view_modes, ViewModes::default());
        let d: AppData = serde_json::from_str(r#"{"view_modes":{"products":"tiles"}}"#).unwrap();
        assert_eq!(d.view_modes.products, ViewMode::Tiles);
        assert_eq!(d.view_modes.stock, ViewMode::Detail);
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("\"tiles\""));
    }

    #[test]
    fn v4_files_load_without_orders() {
        let d: AppData = serde_json::from_str(r#"{"schema_version":4,"stock":[]}"#).unwrap();
        assert!(d.orders.is_empty());
        assert_eq!(d.order_layout, OrderLayout::default());
    }

    #[test]
    fn v6_files_load_without_finance() {
        let d: AppData = serde_json::from_str(r#"{"schema_version":6}"#).unwrap();
        assert!(d.finance.is_empty());
    }

    #[test]
    fn v7_files_load_without_suppliers_or_scenarios() {
        let d: AppData = serde_json::from_str(r#"{"schema_version":7}"#).unwrap();
        assert!(d.suppliers.is_empty() && d.scenarios.is_empty());
    }

    #[test]
    fn image_names_are_cleaned() {
        for bad in [
            "../x.png", "a/b.png", "a\\b.png", ".hidden", "", "C:x.png", "a b.png",
        ] {
            let mut s = bad.to_owned();
            clean_image_name(&mut s);
            assert!(s.is_empty(), "{bad:?} debería vaciarse");
        }
        let mut ok = "img_20260101_120000.png".to_owned();
        clean_image_name(&mut ok);
        assert_eq!(ok, "img_20260101_120000.png");
    }
}
