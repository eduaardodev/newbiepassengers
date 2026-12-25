//! The confirmation before saving, and the list of saves to undo.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;
use newbie_core::history::{self, Entry};
use newbie_core::save::Plan;

use crate::lang::Lang;

/// `Some(true)` to go ahead, `Some(false)` to cancel.
pub fn confirm(ctx: &egui::Context, lang: Lang, plan: &Plan, count: usize) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.heading(format!(
            "{} {count} {}",
            lang.t("Add", "Adicionar"),
            lang.t("standing passengers?", "passageiros em pé?")
        ));
        if !plan.shared_with.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                lang.t(
                    "Other vehicles use the same passenger file. They will not change:",
                    "Outros veículos usam o mesmo arquivo de passageiros. Eles não mudam:",
                ),
            );
            egui::ScrollArea::vertical()
                .max_height(120.0)
                .show(ui, |ui| {
                    for other in &plan.shared_with {
                        ui.weak(other.display().to_string());
                    }
                });
        }
        if plan.copy.is_some() {
            ui.label(lang.t(
                "A copy of the file will be made for this bus only.",
                "Será feita uma cópia do arquivo só para este ônibus.",
            ));
        }
        ui.add_space(8.0);
        ui.label(lang.t("Files written:", "Arquivos gravados:"));
        for change in &plan.changes {
            ui.weak(change.path.display().to_string());
        }
        ui.add_space(8.0);
        ui.weak(lang.t(
            "A backup is made first. You can undo this later.",
            "Um backup é feito antes. Você pode desfazer depois.",
        ));
        ui.horizontal(|ui| {
            if ui.button(lang.t("Save", "Salvar")).clicked() {
                answer = Some(true);
            }
            if ui.button(lang.t("Cancel", "Cancelar")).clicked() {
                answer = Some(false);
            }
        });
    });
    if modal.should_close() {
        answer = Some(false);
    }
    answer
}

fn age(lang: Lang, time: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(time);
    let seconds = now.saturating_sub(time);
    let (amount, unit) = match seconds {
        0..=59 => return lang.t("just now", "agora mesmo").to_owned(),
        60..=3599 => (seconds / 60, lang.t("min", "min")),
        3600..=86_399 => (seconds / 3600, lang.t("h", "h")),
        _ => (seconds / 86_400, lang.t("days", "dias")),
    };
    match lang {
        Lang::En => format!("{amount} {unit} ago"),
        Lang::Pt => format!("há {amount} {unit}"),
    }
}

/// The saves, newest first. Only the newest can be undone, so that an older
/// backup never overwrites a later change. Returns the one to undo.
pub fn backups(ctx: &egui::Context, lang: Lang, root: &Path, open: &mut bool) -> Option<Entry> {
    let mut undo = None;
    let modal = egui::Modal::new(egui::Id::unique("backups")).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.heading(lang.t("Undo saves", "Desfazer alterações"));
        let entries = history::entries(root);
        if entries.is_empty() {
            ui.weak(lang.t("Nothing to undo.", "Nada para desfazer."));
        }
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                for (i, entry) in entries.into_iter().enumerate() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong(age(lang, entry.time));
                        let button = egui::Button::new(lang.t("Undo", "Desfazer"));
                        let clicked = ui.add_enabled(i == 0, button).clicked();
                        for file in &entry.files {
                            if let Some(name) = file.file_name() {
                                ui.weak(name.to_string_lossy());
                            }
                        }
                        if clicked {
                            undo = Some(entry.clone());
                        }
                    });
                }
            });
        ui.separator();
        if ui.button(lang.t("Close", "Fechar")).clicked() {
            *open = false;
        }
    });
    if modal.should_close() {
        *open = false;
    }
    undo
}
