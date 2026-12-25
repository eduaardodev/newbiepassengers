//! NewbieEditor's window: add standing passengers to OMSI 2 buses.

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod details;
mod dialogs;
mod lang;
mod library;
mod preview;

use std::path::PathBuf;

use eframe::egui;
use newbie_core::history::{self, Undo};
use newbie_core::save::{self, Plan};
use newbie_core::vehicle::Cabin;
use newbie_core::{discover, Error};

use lang::Lang;
use library::{Row, Scan};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "NewbieEditor",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

struct App {
    lang: Lang,
    omsi_dir: Option<PathBuf>,
    rows: Vec<Row>,
    selected: Option<PathBuf>,
    search: String,
    scan: Option<Scan>,
    scan_error: Option<Error>,
    /// Where backups are kept.
    history: PathBuf,
    /// A save waiting for the user's yes, with its passenger count.
    pending: Option<(Plan, usize)>,
    show_backups: bool,
    message: Option<Message>,
}

enum Message {
    Saved(usize),
    Undone,
    ChangedSince(Vec<PathBuf>),
    Failed(Error),
}

/// `%APPDATA%\NewbieEditor\history`.
fn history_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("NewbieEditor")
        .join("history")
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let saved = |key| cc.storage.and_then(|s| s.get_string(key));
        // Windows sets no LANG variable, so the first run starts in English
        // unless one is present.
        let lang = saved("lang")
            .or_else(|| std::env::var("LANG").ok())
            .map(|code| Lang::from_code(&code))
            .unwrap_or(Lang::En);
        let omsi_dir = saved("omsi_dir")
            .map(PathBuf::from)
            .filter(|dir| dir.join("Vehicles").is_dir())
            .or_else(|| discover::steam_omsi_dirs().into_iter().next());
        let mut app = Self {
            lang,
            omsi_dir,
            rows: Vec::new(),
            selected: None,
            search: String::new(),
            scan: None,
            scan_error: None,
            history: history_dir(),
            pending: None,
            show_backups: false,
            message: None,
        };
        app.rescan(&cc.egui_ctx);
        // `newbie-editor some.bus` opens that bus.
        if let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) {
            app.rows.push(Row::load(path.clone()));
            app.selected = Some(path);
        }
        app
    }

    fn rescan(&mut self, ctx: &egui::Context) {
        self.scan_error = None;
        self.scan = self
            .omsi_dir
            .clone()
            .map(|dir| Scan::start(dir, ctx.clone()));
    }

    fn open_bus(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter("bus", &["bus"]);
        if let Some(dir) = &self.omsi_dir {
            dialog = dialog.set_directory(dir.join("Vehicles"));
        }
        if let Some(path) = dialog.pick_file() {
            if !self.rows.iter().any(|r| r.path == path) {
                self.rows.insert(0, Row::load(path.clone()));
            }
            self.search.clear();
            self.selected = Some(path);
        }
    }

    /// Reads the selected bus again and works out what saving would change.
    fn prepare_save(&mut self) {
        let known: Vec<PathBuf> = self.rows.iter().map(|r| r.path.clone()).collect();
        let selected = self.selected.as_ref();
        let Some(row) = self.rows.iter_mut().find(|r| Some(&r.path) == selected) else {
            return;
        };
        row.reload();
        let Ok(vehicle) = &row.vehicle else {
            return;
        };
        let Cabin::Ok { file, extra, .. } = &vehicle.cabin else {
            return;
        };
        let count = row.add.min(extra.len());
        if count == 0 {
            return;
        }
        match save::plan(&row.path, file, &extra[..count], &known) {
            Ok(plan) => self.pending = Some((plan, count)),
            Err(error) => self.message = Some(Message::Failed(error)),
        }
    }

    /// Reads again every bus that uses one of these files.
    fn reload_users(&mut self, files: &[PathBuf]) {
        for row in &mut self.rows {
            let uses = files
                .iter()
                .any(|f| *f == row.path || row.cabin_file() == Some(f));
            if uses || self.selected.as_ref() == Some(&row.path) {
                row.add = 0;
                row.reload();
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some((plan, count)) = &self.pending {
            let count = *count;
            if let Some(yes) = dialogs::confirm(ctx, self.lang, plan, count) {
                let plan = self.pending.take().map(|p| p.0);
                if let (true, Some(plan)) = (yes, plan) {
                    match plan.apply(&self.history) {
                        Ok(()) => {
                            self.message = Some(Message::Saved(count));
                            let selected = self.selected.as_ref();
                            if let Some(row) =
                                self.rows.iter_mut().find(|r| Some(&r.path) == selected)
                            {
                                // The bus now points at its own file.
                                row.picked = None;
                            }
                            let files: Vec<PathBuf> =
                                plan.changes.into_iter().map(|c| c.path).collect();
                            self.reload_users(&files);
                        }
                        Err(error) => self.message = Some(Message::Failed(error)),
                    }
                }
            }
        }
        if self.show_backups {
            let undo = dialogs::backups(ctx, self.lang, &self.history, &mut self.show_backups);
            if let Some(entry) = undo {
                self.message = Some(match history::undo(&entry) {
                    Ok(Undo::Done) => Message::Undone,
                    Ok(Undo::ChangedSince(files)) => Message::ChangedSince(files),
                    Err(error) => Message::Failed(error),
                });
                self.reload_users(&entry.files);
                self.show_backups = false;
            }
        }
    }

    fn message_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let Some(message) = &self.message else {
            return;
        };
        let mut close = false;
        match message {
            Message::Saved(count) => {
                ui.colored_label(
                    preview::ADDED,
                    format!(
                        "{}: {count}. {}",
                        lang.t("Passengers added", "Passageiros adicionados"),
                        lang.t(
                            "Reload the bus in OMSI to see them.",
                            "Recarregue o ônibus no OMSI para vê-los."
                        )
                    ),
                );
            }
            Message::Undone => {
                ui.label(lang.t("Save undone.", "Alteração desfeita."));
            }
            Message::ChangedSince(files) => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    lang.t(
                        "Not undone: these files were changed by something else afterwards.",
                        "Não desfeito: estes arquivos foram alterados por outra coisa depois.",
                    ),
                );
                for file in files {
                    ui.weak(file.display().to_string());
                }
            }
            Message::Failed(error) => details::problem(ui, lang, error),
        }
        if ui.small_button("OK").clicked() {
            close = true;
        }
        if close {
            self.message = None;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            if ui.button(lang.t("Open .bus…", "Abrir .bus…")).clicked() {
                self.open_bus();
            }
            if ui
                .button(lang.t("OMSI 2 folder…", "Pasta do OMSI 2…"))
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.omsi_dir = Some(dir);
                    self.rows.clear();
                    self.message = None;
                    self.selected = None;
                    self.rescan(ui.ctx());
                }
            }
            if ui.button(lang.t("Reload", "Recarregar")).clicked() {
                self.rescan(ui.ctx());
            }
            if ui.button(lang.t("Undo…", "Desfazer…")).clicked() {
                self.show_backups = true;
            }
            ui.separator();
            ui.selectable_value(&mut self.lang, Lang::En, "English");
            ui.selectable_value(&mut self.lang, Lang::Pt, "Português");
        });
    }

    fn bus_list(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text(lang.t("Search buses", "Buscar ônibus"))
                .desired_width(f32::INFINITY),
        );
        if self.scan.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(lang.t("Reading buses…", "Lendo os ônibus…"));
            });
        }
        if let Some(error) = &self.scan_error {
            details::problem(ui, lang, error);
        }
        if self.omsi_dir.is_none() {
            ui.label(lang.t(
                "OMSI 2 was not found. Choose its folder above.",
                "O OMSI 2 não foi encontrado. Escolha a pasta acima.",
            ));
        }

        let query = self.search.to_lowercase();
        let shown: Vec<&Row> = self.rows.iter().filter(|r| r.matches(&query)).collect();
        ui.weak(format!(
            "{} {}",
            shown.len(),
            if shown.len() == 1 {
                lang.t("bus", "ônibus")
            } else {
                lang.t("buses", "ônibus")
            }
        ));
        let height = ui.text_style_height(&egui::TextStyle::Body) * 2.0 + 6.0;
        let mut clicked = None;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            height,
            shown.len(),
            |ui, range| {
                for row in &shown[range] {
                    let selected = self.selected.as_ref() == Some(&row.path);
                    if bus_row(ui, row, selected, height).clicked() {
                        clicked = Some(row.path.clone());
                    }
                }
            },
        );
        if clicked.is_some() {
            self.selected = clicked;
        }
    }
}

/// One entry of the list: the bus's name over its folder, each cut to the
/// width on its own so that neither hides the other.
fn bus_row(ui: &mut egui::Ui, row: &Row, selected: bool, height: f32) -> egui::Response {
    let size = egui::vec2(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let title = row.title();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &title));
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let visuals = ui.style().interact_selectable(&response, selected);
    if selected || response.hovered() {
        ui.painter()
            .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
    }

    let unreadable = row.unreadable();
    let mark = if unreadable { "⚠ " } else { "" };
    let weak = ui.visuals().weak_text_color();
    let strong = if unreadable {
        weak
    } else {
        visuals.text_color()
    };
    let width = rect.width() - 12.0;
    let mut top = rect.top() + 3.0;
    for (text, color) in [
        (format!("{mark}{title}"), strong),
        (format!("{} \\ {}", row.folder, row.file), weak),
    ] {
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width,
            egui::TextStyle::Body,
        );
        let line = galley.size().y;
        ui.painter()
            .galley(egui::pos2(rect.left() + 6.0, top), galley, color);
        top += line;
    }
    response.on_hover_text(format!("{title}\n{}\\{}", row.folder, row.file))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(result) = self.scan.as_ref().and_then(Scan::poll) {
            self.scan = None;
            match result {
                Ok(mut rows) => {
                    for opened in self.rows.drain(..) {
                        if !rows.iter().any(|r| r.path == opened.path) {
                            rows.insert(0, opened);
                        }
                    }
                    self.rows = rows;
                }
                Err(error) => self.scan_error = Some(error),
            }
        }

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::left("buses")
            .resizable(true)
            .default_size(380.0)
            .show(ui, |ui| self.bus_list(ui));
        let mut save = false;
        egui::CentralPanel::default().show(ui, |ui| {
            self.message_bar(ui);
            let can_save = self.scan.is_none();
            let selected = self.selected.as_ref();
            match self.rows.iter_mut().find(|r| Some(&r.path) == selected) {
                Some(row) => {
                    egui::ScrollArea::vertical()
                        .id_salt(&row.path)
                        .auto_shrink(false)
                        .show(ui, |ui| save = details::show(ui, self.lang, row, can_save));
                }
                None => {
                    ui.label(
                        self.lang
                            .t("Choose a bus on the left.", "Escolha um ônibus à esquerda."),
                    );
                }
            }
        });
        if save {
            self.message = None;
            self.prepare_save();
        }
        self.dialogs(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("lang", self.lang.code().to_owned());
        if let Some(dir) = &self.omsi_dir {
            storage.set_string("omsi_dir", dir.to_string_lossy().into_owned());
        }
    }
}
