// src/ui/section.rs
//! Vista base de un apartado operativo (su contenido llega en etapas siguientes).

use eframe::egui::Ui;

use crate::i18n::{Key, Lang};
use crate::ui::{Section, widgets};

pub fn show(ui: &mut Ui, lang: Lang, section: Section) {
    widgets::section_title(ui, lang.t(section.title()));
    ui.label(lang.t(section.description()));
    ui.add_space(8.0);
    widgets::note(ui, lang.t(Key::SectionNotAvailable));
}