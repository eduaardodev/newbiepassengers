//! The `.bus` file: names the bus and points to its passenger cabin.

use std::path::{Path, PathBuf};

use crate::cfg::CfgFile;
use crate::Result;

#[derive(Debug, Clone, Default)]
pub struct Bus {
    pub path: PathBuf,
    /// Manufacturer, type and paint, as far as the file gives them.
    pub friendly_name: Vec<String>,
    pub passenger_cabin: Option<PathBuf>,
}

impl Bus {
    pub fn load(path: &Path) -> Result<Self> {
        Self::from_cfg(&CfgFile::load(path)?)
    }

    pub fn from_cfg(file: &CfgFile) -> Result<Self> {
        let friendly_name = match file.find("friendlyname") {
            Some(tag) => (1..=3)
                .filter_map(|i| tag.value(i).ok())
                .take_while(|v| !v.is_empty() && !v.starts_with('['))
                .map(str::to_owned)
                .collect(),
            None => Vec::new(),
        };
        let passenger_cabin = match file.find("passengercabin") {
            Some(tag) => Some(CfgFile::resolve(file.dir(), tag.value(1)?)),
            None => None,
        };
        Ok(Self {
            path: file.path.clone(),
            friendly_name,
            passenger_cabin,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_name_and_cabin() {
        let text = "[friendlyname]\nMaker\nType\nWhite\n\n[passengercabin]\nModel\\p.cfg\n";
        let file = CfgFile::from_bytes(Path::new("V/B/x.bus"), text.as_bytes());
        let bus = Bus::from_cfg(&file).unwrap();
        assert_eq!(bus.friendly_name, ["Maker", "Type", "White"]);
        assert_eq!(bus.passenger_cabin.unwrap(), Path::new("V/B/Model/p.cfg"));
    }
}
