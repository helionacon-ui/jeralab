//! Where diagrams, scripts and exported results live. On Android this is the app's folder on
//! shared storage (Android/data/io.github.helionacon.jeralab/files), reachable from a PC over
//! USB or from a file manager; on the desktop preview, a folder under the user's data directory.

use std::fs;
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
            Folder::Diagrams => jeralab_engine::diagram::FILE_EXTENSION,
            Folder::Scripts => "m",
            Folder::Exports => "csv",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    pub root: PathBuf,
    /// The root is in the device's Documents, not in the app's own folder.
    pub shared: bool,
}

/// A file name from what the user typed: letters, digits, `_` and `-` only.
pub fn clean_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if s.is_empty() { "sin_titulo".into() } else { s }
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root, shared: false }
    }

    /// The folder for the user's files: `JeraLab` inside the device's Documents when it can
    /// be written to, so the files show in the system's file manager and outlive the app; else
    /// `fallback`. What was in `fallback` is copied over, once.
    pub fn in_documents(documents: &Path, fallback: PathBuf) -> Self {
        let root = documents.join("JeraLab");
        // The folder the app used under its earlier name becomes this one.
        let earlier = documents.join("OctaveCraft");
        if !root.exists() && earlier.is_dir() {
            fs::rename(&earlier, &root).ok();
        }
        let probe = root.join(".prueba");
        let writable = fs::create_dir_all(&root).is_ok() && fs::write(&probe, b"").is_ok();
        fs::remove_file(&probe).ok();
        if !writable {
            return Self::new(fallback);
        }
        for f in [Folder::Diagrams, Folder::Scripts, Folder::Exports] {
            let (from, to) = (fallback.join(f.dir()), root.join(f.dir()));
            let Ok(entries) = fs::read_dir(&from) else { continue };
            if fs::create_dir_all(&to).is_err() {
                continue;
            }
            for e in entries.flatten() {
                let target = to.join(e.file_name());
                if e.path().is_file() && !target.exists() {
                    fs::copy(e.path(), target).ok();
                }
            }
        }
        Self { root, shared: true }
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
    fn documents_take_over_what_the_app_folder_had_or_are_left_alone() {
        let base = std::env::temp_dir().join(format!("jeralab-files-{}", std::process::id()));
        let old = base.join("app");
        fs::create_dir_all(old.join("scripts")).unwrap();
        fs::write(old.join("scripts/a.m"), "x = 1").unwrap();
        let store = Store::in_documents(&base.join("Documents"), old.clone());
        assert!(store.shared && store.root.starts_with(base.join("Documents")));
        assert_eq!(store.read(Folder::Scripts, "a").unwrap(), "x = 1");
        // A Documents that can't be made (a file is in the way): the app's folder stays.
        fs::write(base.join("blocked"), "").unwrap();
        let store = Store::in_documents(&base.join("blocked"), old.clone());
        assert!(!store.shared && store.root == old);
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        assert!(!clean_name("../../etc/passwd").contains('/'));
        assert!(!clean_name("a\\b").contains('\\'));
        assert_eq!(clean_name("  "), "sin_titulo");
    }
}
