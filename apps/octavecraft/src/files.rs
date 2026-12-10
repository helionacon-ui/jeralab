//! Where diagrams, scripts and exported results live. On Android this is the app's folder on
//! shared storage (Android/data/io.github.helionacon.octavecraft/files), reachable from a PC over
//! USB or from a file manager; on the desktop preview, a folder under the user's data directory.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Diagrams,
    Scripts,
    Exports,
}

impl Folder {
    fn dir(self) -> &'static str {
        match self {
            Folder::Diagrams => "diagramas",
            Folder::Scripts => "scripts",
            Folder::Exports => "exportados",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Folder::Diagrams => octavecraft_engine::diagram::FILE_EXTENSION,
            Folder::Scripts => "m",
            Folder::Exports => "csv",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    pub root: PathBuf,
}

/// A file name from what the user typed: letters, digits, `_` and `-` only.
pub fn clean_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if s.is_empty() { "sin_titulo".into() } else { s }
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn folder(&self, f: Folder) -> PathBuf {
        self.root.join(f.dir())
    }

    pub fn path(&self, f: Folder, name: &str) -> PathBuf {
        self.folder(f).join(format!("{}.{}", clean_name(name), f.extension()))
    }

    /// Names (without the extension), newest first.
    pub fn list(&self, f: Folder) -> Vec<String> {
        let ext = format!(".{}", f.extension());
        let Ok(rd) = std::fs::read_dir(self.folder(f)) else { return Vec::new() };
        let mut items: Vec<(std::time::SystemTime, String)> = rd
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let stem = name.strip_suffix(&ext)?.to_string();
                let time = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                Some((time, stem))
            })
            .collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.0));
        items.into_iter().map(|(_, n)| n).collect()
    }

    pub fn read(&self, f: Folder, name: &str) -> Result<String, String> {
        let p = self.path(f, name);
        std::fs::read_to_string(&p).map_err(|e| format!("no se pudo leer {}: {e}", p.display()))
    }

    pub fn write(&self, f: Folder, name: &str, text: &str) -> Result<PathBuf, String> {
        let p = self.path(f, name);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
        }
        std::fs::write(&p, text).map_err(|e| format!("no se pudo guardar {}: {e}", p.display()))?;
        Ok(p)
    }

    pub fn delete(&self, f: Folder, name: &str) -> Result<(), String> {
        std::fs::remove_file(self.path(f, name)).map_err(|e| e.to_string())
    }

    pub fn display(&self, p: &Path) -> String {
        p.strip_prefix(&self.root).map(|r| r.display().to_string()).unwrap_or_else(|_| p.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_leave_the_folder() {
        assert!(!clean_name("../../etc/passwd").contains('/'));
        assert!(!clean_name("a\\b").contains('\\'));
        assert_eq!(clean_name("  "), "sin_titulo");
    }
}
