use eframe::egui::{self, Ui};

use crate::domain::Settings;
use crate::domain::settings::{Density, Theme};
use crate::i18n::{Key, Lang};
use crate::ui::labels;
use crate::ui::preview;
use crate::ui::widgets::{self, combo_row};

pub fn show(ui: &mut Ui, lang: Lang, s: &mut Settings) -> bool {
    let mut changed = false;
    egui::Grid::new("appearance_grid")
        .num_columns(2)
        .show(ui, |ui| {
            changed |= combo_row(
                ui,
                lang,
                "theme",
                lang.t(Key::Theme),
                &mut s.theme,
                &[Theme::Light, Theme::Dark],
                labels::theme,
            );
            changed |= combo_row(
                ui,
                lang,
                "density",
                lang.t(Key::Density),
                &mut s.density,
                &[Density::Compact, Density::Spacious],
                labels::density,
            );
        });

    ui.add_space(10.0);
    ui.label(egui::RichText::new(lang.t(Key::Preview)).strong());
    widgets::note(ui, lang.t(Key::PreviewSampleNote));
    preview::show(ui, lang, s);
    changed
}
