//! Finding buses in an OMSI 2 folder.

use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// Every `Vehicles/<folder>/*.bus`, sorted. A vehicle folder that cannot be
/// listed is skipped; a missing `Vehicles` folder is an error.
pub fn bus_files(omsi_dir: &Path) -> Result<Vec<PathBuf>> {
    let vehicles = omsi_dir.join("Vehicles");
    let folders = std::fs::read_dir(&vehicles).map_err(|source| Error::Io {
        path: vehicles.clone(),
        source,
    })?;
    let mut found = Vec::new();
    for folder in folders.flatten() {
        let Ok(files) = std::fs::read_dir(folder.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bus"))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// OMSI 2 folders found in the Steam libraries of this computer.
pub fn steam_omsi_dirs() -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for variable in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(steam) = std::env::var_os(variable).map(|p| PathBuf::from(p).join("Steam")) else {
            continue;
        };
        if let Ok(text) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
            libraries.extend(library_paths(&text));
        }
        libraries.push(steam);
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for library in libraries {
        let omsi = library.join("steamapps").join("common").join("OMSI 2");
        if omsi.join("Vehicles").is_dir() && !found.contains(&omsi) {
            found.push(omsi);
        }
    }
    found
}

/// The `"path"  "..."` entries of Steam's `libraryfolders.vdf`.
fn library_paths(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let value = line.trim().strip_prefix("\"path\"")?.trim();
            let value = value.strip_prefix('"')?.strip_suffix('"')?;
            Some(PathBuf::from(value.replace("\\\\", "\\")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_library_paths() {
        let vdf =
            "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(library_paths(vdf), [PathBuf::from(r"E:\SteamLibrary")]);
    }
}
