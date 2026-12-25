//! Backups. Every save is one entry holding each file as it was before and
//! after, so it can be undone, newest first.
//!
//! An entry is a folder with a `manifest.txt` of `<kind>\t<path>` lines, where
//! line N has its contents in `N.before` and `N.after`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Error, Result};

const MANIFEST: &str = "manifest.txt";

/// A file a save is about to write.
#[derive(Debug, Clone)]
pub struct Change {
    pub path: PathBuf,
    /// `None` when the file does not exist yet.
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub dir: PathBuf,
    /// Seconds since 1970.
    pub time: u64,
    pub files: Vec<PathBuf>,
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_owned(),
        source,
    }
}

/// Writes next to the target and renames over it, so a crash never leaves a
/// half-written file.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".newbie-tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, bytes).map_err(io(&temporary))?;
    std::fs::rename(&temporary, path).map_err(|source| {
        let _ = std::fs::remove_file(&temporary);
        io(path)(source)
    })
}

/// Backs the changes up under `root`, then writes them in order. If a write
/// fails, the files already written are put back.
pub fn apply(root: &Path, changes: &[Change]) -> Result<()> {
    // Never overwrite an edit made after the changes were worked out.
    for change in changes {
        if std::fs::read(&change.path).ok() != change.before {
            return Err(Error::Parse {
                path: change.path.clone(),
                line: 1,
                message: "the file changed just now; try again".to_owned(),
            });
        }
    }
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    std::fs::create_dir_all(root).map_err(io(root))?;
    let mut number = time.as_millis();
    let dir = loop {
        // Fixed width, so that sorting by name sorts by age.
        let dir = root.join(format!("{number:020}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(io(&dir)(e)),
        }
    };

    let mut manifest = String::new();
    for (i, change) in changes.iter().enumerate() {
        let kind = match &change.before {
            Some(before) => {
                let copy = dir.join(format!("{i}.before"));
                std::fs::write(&copy, before).map_err(io(&copy))?;
                "modified"
            }
            None => "created",
        };
        let copy = dir.join(format!("{i}.after"));
        std::fs::write(&copy, &change.after).map_err(io(&copy))?;
        manifest.push_str(&format!("{kind}\t{}\n", change.path.display()));
    }
    let file = dir.join(MANIFEST);
    std::fs::write(&file, manifest).map_err(io(&file))?;

    for (i, change) in changes.iter().enumerate() {
        if let Err(error) = replace(&change.path, &change.after) {
            for done in changes[..i].iter().rev() {
                // Best effort: the backup stays on disk either way.
                let _ = match &done.before {
                    Some(before) => replace(&done.path, before),
                    None => std::fs::remove_file(&done.path).map_err(io(&done.path)),
                };
            }
            let _ = std::fs::remove_dir_all(&dir);
            return Err(error);
        }
    }
    Ok(())
}

/// The saves that can still be undone, newest first.
pub fn entries(root: &Path) -> Vec<Entry> {
    let Ok(folders) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = folders
        .flatten()
        .filter_map(|folder| {
            let dir = folder.path();
            let millis: u128 = folder.file_name().to_str()?.parse().ok()?;
            let manifest = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
            let files = manifest
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(_, path)| PathBuf::from(path))
                .collect();
            Some(Entry {
                dir,
                time: (millis / 1000) as u64,
                files,
            })
        })
        .collect();
    entries.sort_by(|a, b| b.dir.cmp(&a.dir));
    entries
}

#[derive(Debug)]
pub enum Undo {
    Done,
    /// These files were changed by something else since the save; nothing was
    /// touched.
    ChangedSince(Vec<PathBuf>),
}

pub fn undo(entry: &Entry) -> Result<Undo> {
    let manifest = entry.dir.join(MANIFEST);
    let text = std::fs::read_to_string(&manifest).map_err(io(&manifest))?;
    let mut restore = Vec::new();
    let mut changed = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some((kind, path)) = line.split_once('\t') else {
            continue;
        };
        let path = PathBuf::from(path);
        let read = |suffix: &str| {
            let copy = entry.dir.join(format!("{i}.{suffix}"));
            std::fs::read(&copy).map_err(io(&copy))
        };
        let before = (kind == "modified").then(|| read("before")).transpose()?;
        let now = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(io(&path)(e)),
        };
        // Already as it was before (an interrupted undo) is fine too.
        if now != before && now != Some(read("after")?) {
            changed.push(path.clone());
        }
        restore.push((path, before, now));
    }
    if !changed.is_empty() {
        return Ok(Undo::ChangedSince(changed));
    }
    // Last written, first restored.
    for (path, before, now) in restore.into_iter().rev() {
        match before {
            Some(before) => replace(&path, &before)?,
            None if now.is_some() => std::fs::remove_file(&path).map_err(io(&path))?,
            None => {}
        }
    }
    std::fs::remove_dir_all(&entry.dir).map_err(io(&entry.dir))?;
    Ok(Undo::Done)
}
