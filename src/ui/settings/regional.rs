use eframe::egui::{self, Ui};

use crate::domain::Settings;
use crate::domain::format::{format_money, format_quantity};
use crate::domain::settings::{
    DecimalSeparator, Lang as L, MAX_DECIMALS, SymbolPosition, ThousandsSeparator,
};
use crate::i18n::{Key, Lang};
use crate::ui::labels;
use crate::ui::widgets::{self, combo_row, int_row, text_row};

pub fn show(ui: &mut Ui, lang: Lang, s: &mut Settings) -> bool {
    let mut changed = false;

    egui::Grid::new("regional_grid")
        .num_columns(2)
        .show(ui, |ui| {
            changed |= combo_row(
                ui,
                lang,
                "lang",
                lang.t(Key::Language),
                &mut s.language,
                &[L::Es, L::En],
                labels::lang,
            );
            changed |= text_row(ui, lang.t(Key::CurrencyCode), &mut s.currency.code, 5);
            changed |= text_row(ui, lang.t(Key::CurrencySymbol), &mut s.currency.symbol, 5);
            changed |= combo_row(
                ui,
                lang,
                "pos",
                lang.t(Key::SymbolPosition),
                &mut s.currency.position,
                &[SymbolPosition::Before, SymbolPosition::After],
                labels::position,
            );
            changed |= int_row(
                ui,
                lang.t(Key::MoneyDecimals),
                &mut s.currency.decimals,
                0,
                MAX_DECIMALS,
            );
            changed |= int_row(
                ui,
                lang.t(Key::QuantityDecimals),
                &mut s.number_format.quantity_decimals,
                0,
                MAX_DECIMALS,
            );
            changed |= combo_row(
                ui,
                lang,
                "dec",
                lang.t(Key::DecimalSeparator),
                &mut s.number_format.decimal,
                &[DecimalSeparator::Comma, DecimalSeparator::Dot],
                labels::decimal,
            );
            changed |= combo_row(
                ui,
                lang,
                "thou",
                lang.t(Key::ThousandsSeparator),
                &mut s.number_format.thousands,
                &[
                    ThousandsSeparator::Dot,
                    ThousandsSeparator::Comma,
                    ThousandsSeparator::Space,
                    ThousandsSeparator::Apostrophe,
                    ThousandsSeparator::None,
                ],
                labels::thousands,
            );
        });

    if changed {
        s.fix_separators();
    }
    widgets::note(ui, lang.t(Key::SepHint));

    ui.add_space(10.0);
    ui.label(egui::RichText::new(lang.t(Key::Preview)).strong());
    ui.label(format_money(1234567.891, &s.currency, &s.number_format));
    ui.label(format_quantity(1234.5, &s.number_format));
    changed
}
