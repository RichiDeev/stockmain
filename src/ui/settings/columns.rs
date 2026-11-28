use eframe::egui::{self, Ui};

use crate::domain::Settings;
use crate::i18n::{Key, Lang};
use crate::ui::preview;
use crate::ui::widgets;

pub fn show(ui: &mut Ui, lang: Lang, s: &mut Settings) -> bool {
    widgets::note(ui, lang.t(Key::ColumnsIntro));
    ui.add_space(6.0);

    let c = &mut s.columns;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let items: [(&mut bool, Key); 8] = [
            (&mut c.code, Key::ColCode),
            (&mut c.category, Key::ColCategory),
            (&mut c.unit, Key::ColUnit),
            (&mut c.min_stock, Key::ColMinStock),
            (&mut c.price, Key::ColPrice),
            (&mut c.unit_cost, Key::ColUnitCost),
            (&mut c.supplies_cost, Key::ColSuppliesCost),
            (&mut c.expiry, Key::ColExpiry),
        ];
        for (flag, key) in items {
            changed |= ui.checkbox(flag, lang.t(key)).changed();
        }
    });

    ui.add_space(10.0);
    ui.label(egui::RichText::new(lang.t(Key::Preview)).strong());
    widgets::note(ui, lang.t(Key::PreviewSampleNote));
    preview::show(ui, lang, s);
    changed
}
