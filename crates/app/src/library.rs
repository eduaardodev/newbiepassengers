//! The list of buses, read in the background so the window stays responsive.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use newbie_core::vehicle::{Cabin, Vehicle};
use newbie_core::{discover, Result};

pub struct Row {
    pub path: PathBuf,
    /// The vehicle folder's name.
    pub folder: String,
    pub file: String,
    pub vehicle: Result<Vehicle>,
    /// A cabin file chosen by hand.
    pub picked: Option<PathBuf>,
    /// How many passengers the user wants to add.
    pub add: usize,
    /// Lower-case text the search box matches against.
    search: String,
}

impl Row {
    pub fn load(path: PathBuf) -> Self {
        let name = |p: Option<&std::ffi::OsStr>| {
            p.map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let folder = name(path.parent().and_then(Path::file_name));
        let file = name(path.file_name());
        let vehicle = Vehicle::load(&path, None);
        let friendly = vehicle
            .as_ref()
            .map(|v| v.bus.friendly_name.join(" "))
            .unwrap_or_default();
        let search = format!("{folder} {file} {friendly}").to_lowercase();
        Self {
            path,
            folder,
            file,
            vehicle,
            picked: None,
            add: 0,
            search,
        }
    }

    /// Reads the files again, keeping the one picked by hand.
    pub fn reload(&mut self) {
        self.vehicle = Vehicle::load(&self.path, self.picked.as_deref());
    }

    /// The cabin file being shown, readable or not.
    pub fn cabin_file(&self) -> Option<&Path> {
        self.picked
            .as_deref()
            .or(self.vehicle.as_ref().ok()?.bus.passenger_cabin.as_deref())
    }

    pub fn unreadable(&self) -> bool {
        !matches!(
            &self.vehicle,
            Ok(Vehicle {
                cabin: Cabin::Ok { .. } | Cabin::Absent,
                ..
            })
        )
    }

    pub fn matches(&self, lowercase_query: &str) -> bool {
        self.search.contains(lowercase_query)
    }

    pub fn title(&self) -> String {
        match &self.vehicle {
            Ok(v) if !v.bus.friendly_name.is_empty() => v.bus.friendly_name.join(" · "),
            _ => self.file.clone(),
        }
    }
}

/// A scan of an OMSI 2 folder running on another thread.
pub struct Scan(Receiver<Result<Vec<Row>>>);

impl Scan {
    pub fn start(omsi_dir: PathBuf, ctx: egui::Context) -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let rows = discover::bus_files(&omsi_dir)
                .map(|paths| paths.into_iter().map(Row::load).collect());
            // The window may have closed; then nobody is waiting.
            let _ = sender.send(rows);
            ctx.request_repaint();
        });
        Self(receiver)
    }

    pub fn poll(&self) -> Option<Result<Vec<Row>>> {
        self.0.try_recv().ok()
    }
}
