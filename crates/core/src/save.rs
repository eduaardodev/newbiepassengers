//! Putting new standing spots into a bus's files.

use std::path::{Component, Path, PathBuf};

use crate::bus::Bus;
use crate::cabin::PassPos;
use crate::cfg::CfgFile;
use crate::history::{self, Change};
use crate::{text, Error, Result};

/// What a save will do, shown to the user before doing it.
#[derive(Debug)]
pub struct Plan {
    /// Other vehicles that use the same cabin file.
    pub shared_with: Vec<PathBuf>,
    /// The new cabin file, when the original must be left alone.
    pub copy: Option<PathBuf>,
    pub changes: Vec<Change>,
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}

fn invalid(path: &Path, message: &str) -> Error {
    Error::Parse {
        path: path.to_owned(),
        line: 1,
        message: message.to_owned(),
    }
}

/// Windows paths ignore case, and so does this.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .replace('\\', "/")
        .eq_ignore_ascii_case(&b.to_string_lossy().replace('\\', "/"))
}

/// Vehicles other than `bus` whose cabin is `cabin`, looking at `known` and at
/// every vehicle beside `bus` or beside the cabin's folder.
fn sharers(bus: &Path, cabin: &Path, known: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates = known.to_vec();
    let folders = [
        bus.parent(),
        cabin.parent(),
        cabin.parent().and_then(Path::parent),
    ];
    for folder in folders.into_iter().flatten() {
        let Ok(files) = std::fs::read_dir(folder) else {
            continue;
        };
        candidates.extend(files.flatten().map(|f| f.path()).filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bus") || e.eq_ignore_ascii_case("ovh"))
        }));
    }
    candidates.sort();
    candidates.dedup();
    candidates.retain(|other| {
        !same_path(other, bus)
            && Bus::load(other)
                .ok()
                .and_then(|b| b.passenger_cabin)
                .is_some_and(|c| same_path(&c, cabin))
    });
    candidates
}

/// `target` as a `.bus` writes it: relative to the bus's folder.
fn relative(from: &Path, target: &Path) -> Option<String> {
    let from: Vec<Component> = from.components().collect();
    let target: Vec<Component> = target.components().collect();
    let common = from
        .iter()
        .zip(&target)
        .take_while(|(a, b)| same_path(a.as_ref(), b.as_ref()))
        .count();
    if common == 0 {
        return None;
    }
    let mut parts = vec!["..".to_owned(); from.len() - common];
    parts.extend(
        target[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    Some(parts.join("\\"))
}

/// The cabin's bytes with the new `[passpos]` blocks at the end.
fn with_spots(original: &[u8], spots: &[PassPos]) -> Vec<u8> {
    let (mut content, format) = text::decode(original);
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if !content.is_empty() && !content.ends_with('\n') {
        content.push_str(newline);
    }
    let number = |v: f64| {
        let text = format!("{v:.6}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text == "-0" { "0" } else { text }.to_owned()
    };
    content.push_str(newline);
    content.push_str("Added by NewbieEditor");
    content.push_str(newline);
    for spot in spots {
        for line in [
            String::new(),
            "[passpos]".to_owned(),
            number(spot.x),
            number(spot.y),
            number(spot.z),
            "0".to_owned(),
            number(spot.rotation),
        ] {
            content.push_str(&line);
            content.push_str(newline);
        }
    }
    text::encode(&content, format)
}

/// The `.bus` bytes with its `[passengercabin]` value replaced.
fn pointing_to(bus: &Path, original: &[u8], written: &str) -> Result<Vec<u8>> {
    let (content, format) = text::decode(original);
    let file = CfgFile::from_bytes(bus, original);
    let tag = file
        .find("passengercabin")
        .ok_or_else(|| invalid(bus, "the .bus has no [passengercabin] entry"))?;
    let target = tag.index + 1;
    let mut out = String::with_capacity(content.len() + written.len());
    for (i, line) in content.split_inclusive('\n').enumerate() {
        if i == target {
            let ending = &line[line.trim_end_matches(['\r', '\n']).len()..];
            out.push_str(written);
            out.push_str(ending);
        } else {
            out.push_str(line);
        }
    }
    Ok(text::encode(&out, format))
}

/// A file name not yet taken, beside the original cabin.
fn copy_name(cabin: &Path, bus: &Path) -> PathBuf {
    let stem = |p: &Path| {
        p.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let base = format!("{}_newbie_{}", stem(cabin), stem(bus));
    let mut path = cabin.with_file_name(format!("{base}.cfg"));
    let mut n = 2;
    while path.exists() {
        path = cabin.with_file_name(format!("{base}_{n}.cfg"));
        n += 1;
    }
    path
}

/// Works out the file changes without writing anything.
///
/// `cabin` is the file the spots were computed from: the bus's own, or one
/// picked by hand. A shared or hand-picked cabin is copied and only this `.bus`
/// is pointed at the copy.
pub fn plan(bus: &Path, cabin: &Path, spots: &[PassPos], known: &[PathBuf]) -> Result<Plan> {
    let own = Bus::load(bus)?.passenger_cabin;
    let original = read(cabin)?;
    let after = with_spots(&original, spots);
    let shared_with = sharers(bus, cabin, known);
    let by_hand = !own.is_some_and(|own| same_path(&own, cabin));

    if shared_with.is_empty() && !by_hand {
        return Ok(Plan {
            shared_with,
            copy: None,
            changes: vec![Change {
                path: cabin.to_owned(),
                before: Some(original),
                after,
            }],
        });
    }

    let copy = copy_name(cabin, bus);
    let bus_dir = bus.parent().unwrap_or(Path::new("."));
    let written = relative(bus_dir, &copy)
        .ok_or_else(|| invalid(bus, "the cabin file is on another drive than the bus"))?;
    let bus_before = read(bus)?;
    let bus_after = pointing_to(bus, &bus_before, &written)?;
    Ok(Plan {
        shared_with,
        copy: Some(copy.clone()),
        // The copy first: the `.bus` must never point at a missing file.
        changes: vec![
            Change {
                path: copy,
                before: None,
                after,
            },
            Change {
                path: bus.to_owned(),
                before: Some(bus_before),
                after: bus_after,
            },
        ],
    })
}

impl Plan {
    pub fn apply(&self, history_root: &Path) -> Result<()> {
        history::apply(history_root, &self.changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cabin;
    use crate::history::Undo;

    const BUS: &str =
        "[friendlyname]\r\nM\u{e9}\r\n\r\n[passengercabin]\r\nModel\\p.cfg\r\nend\r\n";
    const CABIN: &str = "[passpos]\r\n0\r\n1\r\n0.8\r\n0\r\n90\r\n";

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, buses: &[&str]) -> Self {
            let dir =
                std::env::temp_dir().join(format!("newbie-save-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("Bus/Model")).unwrap();
            for bus in buses {
                let bytes = encoding_rs::WINDOWS_1252.encode(BUS).0;
                std::fs::write(dir.join("Bus").join(bus), bytes).unwrap();
            }
            std::fs::write(dir.join("Bus/Model/p.cfg"), CABIN).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn new_spot() -> PassPos {
        PassPos {
            x: -0.5,
            y: 2.25,
            z: 0.8,
            seat_height: 0.0,
            rotation: -90.0,
            line: 0,
        }
    }

    #[test]
    fn edits_an_unshared_cabin_and_undoes_it() {
        let folder = Folder::new("own", &["a.bus"]);
        let bus = folder.0.join("Bus/a.bus");
        let file = folder.0.join("Bus/Model/p.cfg");
        let history = folder.0.join("history");

        let plan = plan(&bus, &file, &[new_spot()], &[]).unwrap();
        assert!(plan.copy.is_none());
        plan.apply(&history).unwrap();
        let spots = cabin::load(&file).unwrap();
        assert_eq!(spots.len(), 2);
        assert_eq!(
            (spots[1].x, spots[1].y, spots[1].rotation),
            (-0.5, 2.25, -90.0)
        );

        let entry = &history::entries(&history)[0];
        assert!(matches!(history::undo(entry).unwrap(), Undo::Done));
        assert_eq!(std::fs::read(&file).unwrap(), CABIN.as_bytes());
        assert!(history::entries(&history).is_empty());
    }

    #[test]
    fn copies_a_shared_cabin_for_this_bus_only() {
        let folder = Folder::new("shared", &["a.bus", "b.bus"]);
        let bus = folder.0.join("Bus/a.bus");
        let file = folder.0.join("Bus/Model/p.cfg");
        let history = folder.0.join("history");
        let bus_before = std::fs::read(&bus).unwrap();

        let plan = plan(&bus, &file, &[new_spot()], &[]).unwrap();
        assert_eq!(plan.shared_with.len(), 1);
        let copy = plan.copy.clone().unwrap();
        plan.apply(&history).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), CABIN.as_bytes());
        assert!(same_path(
            &Bus::load(&bus).unwrap().passenger_cabin.unwrap(),
            &copy
        ));
        // Only the one line changed, in the same encoding.
        let expected = String::from_utf8_lossy(&bus_before)
            .replace("p.cfg", "p_newbie_a.cfg")
            .len();
        assert_eq!(
            String::from_utf8_lossy(&std::fs::read(&bus).unwrap()).len(),
            expected
        );

        let entry = &history::entries(&history)[0];
        assert!(matches!(history::undo(entry).unwrap(), Undo::Done));
        assert_eq!(std::fs::read(&bus).unwrap(), bus_before);
        assert!(!copy.exists());
    }

    #[test]
    fn undo_leaves_files_edited_since_alone() {
        let folder = Folder::new("edited", &["a.bus"]);
        let bus = folder.0.join("Bus/a.bus");
        let file = folder.0.join("Bus/Model/p.cfg");
        let history = folder.0.join("history");
        plan(&bus, &file, &[new_spot()], &[])
            .unwrap()
            .apply(&history)
            .unwrap();
        std::fs::write(&file, "someone else's edit").unwrap();

        let entry = &history::entries(&history)[0];
        assert!(matches!(
            history::undo(entry).unwrap(),
            Undo::ChangedSince(_)
        ));
        assert_eq!(std::fs::read(&file).unwrap(), b"someone else's edit");
    }
}
