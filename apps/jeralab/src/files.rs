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

    /// The user's files in a `JeraMath` folder inside the app's own storage (no permission needed,
    /// which is what Google Play allows). On a device this is Android/data/<package>/files/JeraMath,
    /// reachable over USB and, on Samsung, from «Mis archivos». Files from the old flat layout
    /// (scripts/ directly under `base`) are moved into it once.
    pub fn app_folder(base: &Path) -> Self {
        let root = base.join("JeraMath");
        if !root.exists() {
            let has_old = [Folder::Diagrams, Folder::Scripts, Folder::Exports].iter().any(|f| base.join(f.dir()).is_dir());
            if has_old && fs::create_dir_all(&root).is_ok() {
                for f in [Folder::Diagrams, Folder::Scripts, Folder::Exports] {
                    let (from, to) = (base.join(f.dir()), root.join(f.dir()));
                    if from.is_dir() {
                        fs::rename(&from, &to).ok();
                    }
                }
            }
        }
        fs::create_dir_all(&root).ok();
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

    /// Names (without the extension), newest first. Scripts copied straight into the main
    /// folder (from a computer, by cable) count as well as those in `scripts`.
    pub fn list(&self, f: Folder) -> Vec<String> {
        let ext = format!(".{}", f.extension());
        let mut dirs = vec![self.folder(f)];
        if f == Folder::Scripts {
            dirs.push(self.root.clone());
        }
        let mut items: Vec<(std::time::SystemTime, String)> = Vec::new();
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            for e in rd.filter_map(Result::ok) {
                let name = e.file_name().to_string_lossy().to_string();
                let Some(stem) = name.strip_suffix(&ext) else { continue };
                if e.path().is_file() && !items.iter().any(|(_, n)| n == stem) {
                    let time = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    items.push((time, stem.to_string()));
                }
            }
        }
        items.sort_by_key(|item| std::cmp::Reverse(item.0));
        items.into_iter().map(|(_, n)| n).collect()
    }

    /// The file as it is named on disk (a name from a computer may have spaces or accents),
    /// in its folder or, for a script, in the main one.
    fn existing(&self, f: Folder, name: &str) -> PathBuf {
        let mut tries = vec![self.path(f, name)];
        // Only a plain file name is looked up as written: nothing that could leave the folder.
        if !name.contains(['/', '\\']) && !name.contains("..") {
            let exact = format!("{}.{}", name.trim(), f.extension());
            tries.insert(0, self.folder(f).join(&exact));
            if f == Folder::Scripts {
                tries.push(self.root.join(&exact));
                tries.push(self.root.join(format!("{}.{}", clean_name(name), f.extension())));
            }
        }
        tries.iter().find(|p| p.is_file()).cloned().unwrap_or_else(|| self.path(f, name))
    }

    pub fn read(&self, f: Folder, name: &str) -> Result<String, String> {
        let p = self.existing(f, name);
        let bytes = std::fs::read(&p).map_err(|e| format!("no se pudo leer {}: {e}", p.display()))?;
        Ok(jeralab_engine::mlang::interp::decode_text(&bytes))
    }

    /// Where a figure PNG goes: the exports folder, so it shows next to the CSVs.
    pub fn image_path(&self, name: &str) -> PathBuf {
        self.folder(Folder::Exports).join(format!("{}.png", clean_name(name)))
    }

    /// Writes raw bytes (a PNG, the manual PDF…) into the exports folder as name.ext.
    pub fn write_bytes(&self, name: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let p = self.folder(Folder::Exports).join(format!("{}.{ext}", clean_name(name)));
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
        }
        std::fs::write(&p, bytes).map_err(|e| format!("no se pudo guardar {}: {e}", p.display()))?;
        Ok(p)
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
        std::fs::remove_file(self.existing(f, name)).map_err(|e| e.to_string())
    }

    /// Every saved file as (file name with extension, bytes), to copy out to Downloads.
    pub fn all_files(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for f in [Folder::Scripts, Folder::Diagrams, Folder::Exports] {
            for name in self.list(f) {
                let p = self.existing(f, &name);
                if let Ok(bytes) = std::fs::read(&p) {
                    let fname = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| format!("{}.{}", clean_name(&name), f.extension()));
                    out.push((fname, bytes));
                }
            }
        }
        out
    }

    /// Saves an imported file, choosing its folder from the name's extension.
    pub fn import_file(&self, filename: &str, bytes: &[u8]) -> Result<Folder, String> {
        let ext = Path::new(filename).extension().and_then(|e| e.to_str()).unwrap_or("");
        let f = [Folder::Scripts, Folder::Diagrams, Folder::Exports]
            .into_iter()
            .find(|fo| fo.extension().eq_ignore_ascii_case(ext))
            .ok_or_else(|| format!("tipo no reconocido: {filename}"))?;
        let stem = Path::new(filename).file_stem().and_then(|s| s.to_str()).unwrap_or(filename);
        let p = self.path(f, stem);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
        }
        std::fs::write(&p, bytes).map_err(|e| format!("no se pudo guardar {}: {e}", p.display()))?;
        Ok(f)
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
    fn a_script_copied_from_a_computer_opens_as_it_was_written() {
        let base = std::env::temp_dir().join(format!("jeralab-usb-{}", std::process::id()));
        let store = Store::new(base.clone());
        fs::create_dir_all(&base).unwrap();
        // Dropped in the main folder, with a space in its name, Windows line ends and the
        // one-byte encoding older programs save accents in.
        fs::write(base.join("mi práctica.m"), b"% N\xFAmero\r\nx = 2;\r\n").unwrap();
        fs::write(base.join("secret.m"), "y = 1").unwrap();
        assert_eq!(store.list(Folder::Scripts).len(), 2);
        assert_eq!(store.read(Folder::Scripts, "mi práctica").unwrap(), "% Número\nx = 2;\n");
        // A name can't reach outside the folder.
        let inner = Store::new(base.join("inner"));
        assert!(inner.read(Folder::Scripts, "../secret").is_err());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        assert!(!clean_name("../../etc/passwd").contains('/'));
        assert!(!clean_name("a\\b").contains('\\'));
        assert_eq!(clean_name("  "), "sin_titulo");
    }
}
