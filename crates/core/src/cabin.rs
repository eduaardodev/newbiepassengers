//! Passenger positions from the passenger cabin file.

use std::path::Path;

use crate::cfg::CfgFile;
use crate::Result;

/// One `[passpos]` block. Coordinates are metres: x right, y forward, z up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassPos {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Seat height above the floor; 0 means standing.
    pub seat_height: f64,
    /// Degrees around the vertical axis; 0 faces the driving direction.
    pub rotation: f64,
    /// One-based line of the tag, for later editing.
    pub line: usize,
}

impl PassPos {
    pub fn is_standing(&self) -> bool {
        self.seat_height == 0.0
    }
}

pub fn load(path: &Path) -> Result<Vec<PassPos>> {
    read(&CfgFile::load(path)?)
}

pub fn read(file: &CfgFile) -> Result<Vec<PassPos>> {
    file.find_all("passpos")
        .map(|tag| {
            Ok(PassPos {
                x: tag.number(1)?,
                y: tag.number(2)?,
                z: tag.number(3)?,
                seat_height: tag.number(4)?,
                rotation: tag.number(5)?,
                line: tag.index + 1,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_standing_from_seated() {
        let text = "1\n[passpos]\n0.9\n3.0\n1.6\n0.37\n0\n\n2\n[passpos]\n0\n1\n0.8\n0\n-90\n";
        let file = CfgFile::from_bytes(Path::new("p.cfg"), text.as_bytes());
        let spots = read(&file).unwrap();
        assert_eq!(spots.len(), 2);
        assert!(!spots[0].is_standing());
        assert!(spots[1].is_standing());
        assert_eq!(spots[1].rotation, -90.0);
    }
}
