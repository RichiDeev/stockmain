use std::path::PathBuf;

use eframe::egui::{self, Ui};

use super::DataAction;
use crate::i18n::{Key, Lang};
use crate::storage::{MAX_BACKUPS, Storage};
use crate::ui::widgets;

#[derive(Default)]
pub struct State {
    /// Respaldo seleccionado para restaurar, pendiente de confirmación.
    pending_restore: Option<(PathBuf, String)>,
}

pub fn show(ui: &mut Ui, lang: Lang, state: &mut State, storage: &Storage) -> Option<DataAction> {
    let mut action = None;

    egui::Grid::new("data_grid").num_columns(2).show(ui, |ui| {
        ui.label(lang.t(Key::DataFolder));
        ui.label(storage.dir().display().to_string());
        ui.end_row();
    });
    ui.add_space(4.0);
    widgets::note(
        ui,
        &lang.tf(Key::DataSafetyNote, &[&MAX_BACKUPS.to_string()]),
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if ui.button(lang.t(Key::BtnOpenFolder)).clicked() {
            action = Some(DataAction::OpenFolder);
        }
        if ui.button(lang.t(Key::BtnBackupNow)).clicked() {
            action = Some(DataAction::BackupNow);
        }
    });

    ui.add_space(10.0);
    ui.label(egui::RichText::new(lang.t(Key::BackupList)).strong());
    let backups = storage.list_backups();
    if backups.is_empty() {
        widgets::note(ui, lang.t(Key::NoBackups));
    }

    if let Some((path, name)) = state.pending_restore.clone() {
        let still_exists = backups.iter().any(|b| b.path == path);
        if !still_exists {
            state.pending_restore = None;
        } else {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(lang.tf(Key::RestoreConfirm, &[&name]));
                ui.horizontal(|ui| {
                    if ui.button(lang.t(Key::BtnConfirm)).clicked() {
                        action = Some(DataAction::Restore(path.clone()));
                        state.pending_restore = None;
                    }
                    if ui.button(lang.t(Key::BtnCancel)).clicked() {
                        state.pending_restore = None;
                    }
                });
            });
        }
    }

    egui::Grid::new("backups_grid")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for b in &backups {
                ui.label(&b.file_name);
                if ui.button(lang.t(Key::BtnRestore)).clicked() {
                    state.pending_restore = Some((b.path.clone(), b.file_name.clone()));
                }
                ui.end_row();
            }
        });
    action
}
