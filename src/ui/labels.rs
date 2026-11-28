//! Traducción de enums del dominio a claves de `i18n`.

use crate::domain::settings::{
    DecimalSeparator, Density, Lang, SymbolPosition, Theme, ThousandsSeparator,
};
use crate::i18n::Key;

pub fn lang(v: Lang) -> Key {
    match v {
        Lang::Es => Key::LangEs,
        Lang::En => Key::LangEn,
    }
}

pub fn theme(v: Theme) -> Key {
    match v {
        Theme::Light => Key::ThemeLight,
        Theme::Dark => Key::ThemeDark,
    }
}

pub fn density(v: Density) -> Key {
    match v {
        Density::Compact => Key::DensityCompact,
        Density::Spacious => Key::DensitySpacious,
    }
}

pub fn position(v: SymbolPosition) -> Key {
    match v {
        SymbolPosition::Before => Key::PosBefore,
        SymbolPosition::After => Key::PosAfter,
    }
}

pub fn decimal(v: DecimalSeparator) -> Key {
    match v {
        DecimalSeparator::Comma => Key::SepComma,
        DecimalSeparator::Dot => Key::SepDot,
    }
}

pub fn thousands(v: ThousandsSeparator) -> Key {
    match v {
        ThousandsSeparator::None => Key::SepNone,
        ThousandsSeparator::Dot => Key::SepDot,
        ThousandsSeparator::Comma => Key::SepComma,
        ThousandsSeparator::Space => Key::SepSpace,
        ThousandsSeparator::Apostrophe => Key::SepApostrophe,
    }
}
