//! Reads every bus in an OMSI 2 folder and reports how many more standing
//! passengers fit. Writes nothing.
//! Usage: cargo run --release --example scan -- "<OMSI 2 folder>" [name filter]

use std::path::PathBuf;

use newbie_core::vehicle::{Cabin, Vehicle};
use newbie_core::{discover, placement, Result};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let Some(omsi) = args.next().map(PathBuf::from) else {
        eprintln!("usage: scan <OMSI 2 folder> [name filter]");
        std::process::exit(2);
    };
    let filter = args.next().map(|f| f.to_string_lossy().to_lowercase());

    let (mut absent, mut failed, mut no_pattern, mut full, mut room) = (0, 0, 0, 0, Vec::new());
    for path in discover::bus_files(&omsi)? {
        let name = path
            .strip_prefix(&omsi)
            .unwrap_or(&path)
            .display()
            .to_string();
        match Vehicle::load(&path, None).map(|v| v.cabin) {
            Ok(Cabin::Absent) => absent += 1,
            Ok(Cabin::Failed(_)) | Err(_) => failed += 1,
            Ok(Cabin::Ok { spots, extra, .. }) => {
                let standing: Vec<_> = spots.into_iter().filter(|s| s.is_standing()).collect();
                if standing.is_empty() {
                    no_pattern += 1;
                } else if extra.is_empty() {
                    full += 1;
                } else {
                    room.push(extra.len());
                }
                if filter
                    .as_ref()
                    .is_some_and(|f| name.to_lowercase().contains(f))
                {
                    println!(
                        "{name}: {} standing, spacing {:?}, {} more fit",
                        standing.len(),
                        placement::spacing(&standing),
                        extra.len()
                    );
                }
            }
        }
    }
    room.sort_unstable();
    println!("no cabin {absent}, unreadable {failed}, no standing spots {no_pattern}, full {full}");
    println!(
        "with room {}: median {:?}, most {:?}",
        room.len(),
        room.get(room.len() / 2),
        room.last()
    );
    Ok(())
}
