//! The line-based format shared by `.bus`, `.cfg`, `.cti` and constfiles.
//!
//! A tag is a line holding only `[name]`, starting in the first column. Its
//! values are on the following lines. Any other text is a comment.

use std::path::{Path, PathBuf};

use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct CfgFile {
    pub path: PathBuf,
    pub lines: Vec<String>,
}

/// One occurrence of a tag.
#[derive(Debug, Clone, Copy)]
pub struct Tag<'a> {
    file: &'a CfgFile,
    pub name: &'a str,
    /// Zero-based index of the tag line.
    pub index: usize,
}

impl CfgFile {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        Ok(Self::from_bytes(path, &bytes))
    }

    pub fn from_bytes(path: &Path, bytes: &[u8]) -> Self {
        // OMSI files are Windows-1252; `decode` switches to UTF-8/16 on a BOM.
        let (text, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
        Self {
            path: path.to_owned(),
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    pub fn tags(&self) -> impl Iterator<Item = Tag<'_>> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(move |(index, line)| {
                let name = line.trim_end().strip_prefix('[')?.strip_suffix(']')?;
                Some(Tag {
                    file: self,
                    name,
                    index,
                })
            })
    }

    pub fn find_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Tag<'a>> {
        self.tags()
            .filter(move |t| t.name.eq_ignore_ascii_case(name))
    }

    pub fn find(&self, name: &str) -> Option<Tag<'_>> {
        self.tags().find(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// Resolves a path written inside this file, relative to `base`.
    pub fn resolve(base: &Path, written: &str) -> PathBuf {
        let mut out = base.to_owned();
        for part in written.trim().split(['\\', '/']) {
            match part {
                "" | "." => {}
                ".." => {
                    out.pop();
                }
                other => out.push(other),
            }
        }
        out
    }

    pub fn dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }
}

impl<'a> Tag<'a> {
    /// The value `offset` lines after the tag (1 is the first), trimmed.
    pub fn value(&self, offset: usize) -> Result<&'a str> {
        self.file
            .lines
            .get(self.index + offset)
            .map(|l| l.trim())
            .ok_or_else(|| self.error(offset, "file ends early"))
    }

    pub fn number(&self, offset: usize) -> Result<f64> {
        let text = self.value(offset)?;
        text.parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.error(offset, &format!("expected a number, found {text:?}")))
    }

    /// A count on the first line followed by that many paths.
    pub fn list(&self) -> Result<Vec<&'a str>> {
        let text = self.value(1)?;
        let count: usize = text
            .parse()
            .map_err(|_| self.error(1, &format!("expected a count, found {text:?}")))?;
        (0..count).map(|i| self.value(i + 2)).collect()
    }

    fn error(&self, offset: usize, message: &str) -> Error {
        Error::Parse {
            path: self.file.path.clone(),
            line: self.index + offset + 1,
            message: message.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> CfgFile {
        CfgFile::from_bytes(Path::new("x.cfg"), text.as_bytes())
    }

    #[test]
    fn indented_or_annotated_tags_are_comments() {
        let f = file("\t[passpos]\tdocs\n[passpos] docs\n  [passpos]\n[passpos]  \n1\n");
        let found: Vec<_> = f.find_all("passpos").map(|t| t.index).collect();
        assert_eq!(found, [3]);
    }

    #[test]
    fn decodes_windows_1252() {
        let f = CfgFile::from_bytes(Path::new("x"), b"Em P\xe9");
        assert_eq!(f.lines[0], "Em Pé");
    }

    #[test]
    fn resolves_backslashes_and_parents() {
        let got = CfgFile::resolve(Path::new("Vehicles/Bus"), r"..\Other\Model\a.cfg");
        assert_eq!(got, Path::new("Vehicles/Other/Model/a.cfg"));
    }

    #[test]
    fn bad_number_reports_its_line() {
        let f = file("[pnt]\nabc\n");
        let error = f.find("pnt").unwrap().number(1).unwrap_err();
        assert!(error.to_string().contains("line 2"), "{error}");
    }
}
