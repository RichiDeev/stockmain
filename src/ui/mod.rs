// src/ui/mod.rs
//! Capa visual (egui). No contiene lógica de dominio ni acceso a disco.

pub mod calculator;
pub mod charts;
pub mod finance;
pub mod home;
pub mod icons;
pub mod images;
pub mod labels;
pub mod orders;
pub mod preview;
pub mod products;
pub mod settings;
pub mod sidebar;
pub mod stock;
pub mod suppliers;
pub mod theme;
pub mod widgets;

use crate::i18n::Key;
use crate::ui::icons::Icon;

/// Apartados operativos del negocio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Stock,
    Products,
    Finance,
    Orders,
    Calculator,
    Suppliers,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Stock,
        Section::Products,
        Section::Finance,
        Section::Orders,
        Section::Calculator,
        Section::Suppliers,
    ];

    pub fn title(self) -> Key {
        match self {
            Section::Stock => Key::SecStock,
            Section::Products => Key::SecProducts,
            Section::Finance => Key::SecFinance,
            Section::Orders => Key::SecOrders,
            Section::Calculator => Key::SecCalculator,
            Section::Suppliers => Key::SecSuppliers,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::Stock => Icon::Stock,
            Section::Products => Icon::Products,
            Section::Finance => Icon::Finance,
            Section::Orders => Icon::Orders,
            Section::Calculator => Icon::Calculator,
            Section::Suppliers => Icon::Suppliers,
        }
    }

    pub fn description(self) -> Key {
        match self {
            Section::Stock => Key::DescStock,
            Section::Products => Key::DescProducts,
            Section::Finance => Key::DescFinance,
            Section::Orders => Key::DescOrders,
            Section::Calculator => Key::DescCalculator,
            Section::Suppliers => Key::DescSuppliers,
        }
    }
}

/// Pantalla activa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Section(Section),
    Settings,
}
