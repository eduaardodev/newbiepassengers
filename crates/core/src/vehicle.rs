//! A bus and its passenger cabin. An unreadable cabin leaves the bus listed.

use std::path::{Path, PathBuf};

use crate::bus::Bus;
use crate::cabin::{self, PassPos};
use crate::{placement, Error, Result};

#[derive(Debug)]
pub enum Cabin {
    Ok {
        file: PathBuf,
        spots: Vec<PassPos>,
        /// Standing spots that still fit, emptiest gaps first.
        extra: Vec<PassPos>,
    },
    /// The bus names no cabin file.
    Absent,
    Failed(Error),
}

#[derive(Debug)]
pub struct Vehicle {
    pub bus: Bus,
    pub cabin: Cabin,
}

impl Vehicle {
    /// `picked` is a cabin file chosen by hand in place of the bus's own.
    pub fn load(path: &Path, picked: Option<&Path>) -> Result<Self> {
        let bus = Bus::load(path)?;
        let cabin = match picked.or(bus.passenger_cabin.as_deref()) {
            Some(file) => match cabin::load(file) {
                Ok(spots) => Cabin::Ok {
                    file: file.to_owned(),
                    extra: placement::extra_spots(&spots),
                    spots,
                },
                Err(error) => Cabin::Failed(error),
            },
            None => Cabin::Absent,
        };
        Ok(Self { bus, cabin })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_cabin_can_be_picked_by_hand() {
        let dir = std::env::temp_dir().join(format!("newbie-vehicle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bus = dir.join("a.bus");
        std::fs::write(&bus, "[passengercabin]\nmissing.cfg\n").unwrap();

        let vehicle = Vehicle::load(&bus, None).unwrap();
        assert!(matches!(vehicle.cabin, Cabin::Failed(_)));

        let picked = dir.join("picked.cfg");
        std::fs::write(&picked, "[passpos]\n0\n0\n0\n0\n0\n").unwrap();
        let vehicle = Vehicle::load(&bus, Some(&picked)).unwrap();
        assert!(matches!(vehicle.cabin, Cabin::Ok { spots, .. } if spots.len() == 1));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
