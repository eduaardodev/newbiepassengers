//! The right-hand panel: the selected bus and adding passengers to it.

use std::path::Path;

use eframe::egui::{self, RichText};
use newbie_core::vehicle::Cabin;
use newbie_core::Error;

use crate::lang::Lang;
use crate::library::Row;
use crate::preview;

/// Returns `true` when the user asks to save the passengers they chose.
pub fn show(ui: &mut egui::Ui, lang: Lang, row: &mut Row, can_save: bool) -> bool {
    ui.heading(row.title());
    ui.weak(row.path.display().to_string());
    ui.add_space(8.0);

    let mut save = false;
    let mut pick = false;
    match &row.vehicle {
        Err(error) => problem(ui, lang, error),
        Ok(vehicle) => match &vehicle.cabin {
            Cabin::Absent => {
                unavailable(
                    ui,
                    lang,
                    lang.t(
                        "This bus has no passenger positions.",
                        "Este ônibus não tem posições de passageiros.",
                    ),
                );
                pick = choose_button(ui, lang);
            }
            Cabin::Failed(error) => {
                unavailable(ui, lang, "");
                problem(ui, lang, error);
                pick = choose_button(ui, lang);
            }
            Cabin::Ok { file, spots, extra } => {
                let standing = spots.iter().filter(|s| s.is_standing()).count();
                ui.label(format!(
                    "{}: {}   ·   {}: {standing}",
                    lang.t("Seated", "Sentados"),
                    spots.len() - standing,
                    lang.t("Standing", "Em pé"),
                ));
                ui.weak(file.display().to_string());
                ui.add_space(8.0);

                row.add = row.add.min(extra.len());
                if standing == 0 {
                    unavailable(
                        ui,
                        lang,
                        lang.t(
                            "This bus has no standing spots to copy the pattern from.",
                            "Este ônibus não tem lugares em pé para copiar o padrão.",
                        ),
                    );
                } else if extra.is_empty() {
                    unavailable(
                        ui,
                        lang,
                        lang.t(
                            "No more passengers fit without crowding more than this bus already does.",
                            "Não cabem mais passageiros sem apertar mais do que este ônibus já aperta.",
                        ),
                    );
                } else {
                    let title = lang.t("Add standing passengers", "Adicionar passageiros em pé");
                    ui.label(RichText::new(title).size(16.0).strong());
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut row.add, 0..=extra.len()));
                        ui.weak(format!("{} {}", lang.t("up to", "cabem até"), extra.len()));
                    });
                    let button = egui::Button::new(lang.t("Save…", "Salvar…"));
                    save = ui.add_enabled(can_save && row.add > 0, button).clicked();
                    if !can_save {
                        ui.weak(lang.t(
                            "Saving waits until every bus has been read.",
                            "Para salvar, aguarde a leitura de todos os ônibus.",
                        ));
                    }
                }
                ui.add_space(8.0);
                preview::show(ui, lang, spots, &extra[..row.add]);
            }
        },
    }

    let mut reset = false;
    if row.picked.is_some() {
        ui.separator();
        ui.label(lang.t(
            "The passenger file was chosen by hand.",
            "O arquivo de passageiros foi escolhido manualmente.",
        ));
        reset = ui
            .button(lang.t("Use the bus's own file", "Usar o arquivo do ônibus"))
            .clicked();
    }

    if reset {
        row.picked = None;
        row.reload();
    } else if pick {
        let mut dialog = rfd::FileDialog::new()
            .set_title(lang.t("Passenger cabin file", "Arquivo da cabine de passageiros"))
            .add_filter("cfg", &["cfg"]);
        if let Some(folder) = row.path.parent().map(Path::to_owned) {
            dialog = dialog.set_directory(folder);
        }
        if let Some(file) = dialog.pick_file() {
            row.picked = Some(file);
            row.reload();
        }
    }
    save
}

/// A greyed-out heading with the reason under it.
fn unavailable(ui: &mut egui::Ui, lang: Lang, reason: &str) {
    let title = lang.t("Add standing passengers", "Adicionar passageiros em pé");
    let weak = ui.visuals().weak_text_color();
    ui.label(RichText::new(title).size(16.0).color(weak));
    if !reason.is_empty() {
        ui.weak(reason);
    }
}

fn choose_button(ui: &mut egui::Ui, lang: Lang) -> bool {
    ui.button(lang.t("Choose file…", "Escolher arquivo…"))
        .clicked()
}

/// A read or write error: a plain sentence in the user's language, then the
/// details.
pub fn problem(ui: &mut egui::Ui, lang: Lang, error: &Error) {
    let (summary, detail) = match error {
        Error::Io { path, source } => (
            lang.t(
                "A file or folder could not be opened or written.",
                "Não foi possível abrir ou gravar um arquivo ou pasta.",
            ),
            format!("{}\n{source}", path.display()),
        ),
        Error::Parse {
            path,
            line,
            message,
        } => (
            lang.t(
                "A file has something unexpected in it.",
                "Um arquivo tem um conteúdo inesperado.",
            ),
            format!(
                "{}\n{} {line}: {message}",
                path.display(),
                lang.t("line", "linha")
            ),
        ),
    };
    ui.colored_label(ui.visuals().warn_fg_color, summary);
    ui.weak(detail);
}
