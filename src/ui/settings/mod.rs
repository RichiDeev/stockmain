// src/ui/settings/mod.rs
//! Pantalla de Configuración con pestañas.

mod appearance;
mod columns;
mod data;
mod regional;

use std::path::PathBuf;

use eframe::egui::{self, Ui};

use crate::domain::Settings;
use crate::i18n::{Key, Lang};
use crate::storage::Storage;
use crate::ui::widgets;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Regional,
    Appearance,
    Columns,
    Data,
}

const TABS: [(Tab, Key); 4] = [
    (Tab::Regional, Key::TabRegional),
    (Tab::Appearance, Key::TabAppearance),
    (Tab::Columns, Key::TabColumns),
    (Tab::Data, Key::TabData),
];

/// Acción solicitada por la pestaña de datos; la ejecuta la aplicación.
pub enum DataAction {
    OpenFolder,
    BackupNow,
    Restore(PathBuf),
}

pub struct Output {
    pub changed: bool,
    pub action: Option<DataAction>,
}

#[derive(Default)]
pub struct SettingsView {
    tab: Tab,
    data: data::State,
}

impl SettingsView {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        settings: &mut Settings,
        storage: &Storage,
    ) -> Output {
        let mut out = Output {
            changed: false,
            action: None,
        };

        widgets::section_title(ui, lang.t(Key::SettingsTitle));
        ui.horizontal_wrapped(|ui| {
            for (tab, key) in TABS {
                ui.selectable_value(&mut self.tab, tab, lang.t(key));
            }
        });
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match self.tab {
                Tab::Regional => out.changed |= regional::show(ui, lang, settings),
                Tab::Appearance => out.changed |= appearance::show(ui, lang, settings),
                Tab::Columns => out.changed |= columns::show(ui, lang, settings),
                Tab::Data => out.action = data::show(ui, lang, &mut self.data, storage),
            });
        out
    }
}
