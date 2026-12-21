use std::{
    borrow::Borrow,
    path::{Path, PathBuf},
};

use anyhow::Result;
use rustc_hash::FxHashSet;

use crate::Language;

#[derive(Debug)]
pub struct DistroFile(PathBuf);

impl DistroFile {
    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn name(&self) -> &str {
        self.0.file_name().unwrap().to_str().unwrap()
    }
}

impl PartialEq for DistroFile {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Eq for DistroFile {}

impl std::hash::Hash for DistroFile {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name().hash(state)
    }
}

impl Borrow<str> for DistroFile {
    fn borrow(&self) -> &str {
        self.name()
    }
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct FileNameDB {
    files: FxHashSet<DistroFile>,
}

impl FileNameDB {
    pub(crate) fn insert(&mut self, path: PathBuf) {
        self.files.insert(DistroFile(path));
    }

    pub fn get(&self, name: &str) -> Option<&Path> {
        self.files.get(name).map(|file| file.path())
    }

    pub fn get_relative(&self, source: &Path, name: &str) -> Option<&Path> {
        let name = Path::new(name);
        let target = self.get(name.file_name()?.to_str()?)?;
        if !self.contains(source) {
            return None;
        }

        // The index is keyed by basename, so verify the entire relative path.
        let relative = target.strip_prefix(source.parent()?).ok()?;
        (relative == name.strip_prefix(".").unwrap_or(name)).then_some(target)
    }

    pub fn contains(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| self.get(name))
            == Some(path)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Path)> + '_ {
        self.files.iter().map(|file| (file.name(), file.path()))
    }

    pub fn parse(
        root_dirs: &[PathBuf],
        reader: &mut dyn FnMut(&Path) -> Result<Vec<PathBuf>>,
    ) -> Result<Self> {
        let files = root_dirs
            .iter()
            .flat_map(|dir| reader(dir))
            .flatten()
            .filter_map(|rel_path| {
                Language::from_path(&rel_path)?;
                rel_path.file_name()?.to_str()?;
                let abs_path = root_dirs
                    .iter()
                    .rev()
                    .map(|dir| dir.join(&rel_path))
                    .find_map(|path| std::fs::canonicalize(path).ok())?;
                Some(DistroFile(abs_path))
            })
            .collect();

        Ok(Self { files })
    }

    pub fn read_dir(&mut self, dir: impl AsRef<Path>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for file in entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|ty| ty.is_file()))
                .map(|entry| entry.path())
            {
                self.insert(file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_subpackages_only_under_the_including_package() {
        let mut db = FileNameDB::default();
        let source = Path::new("texmf/style/style.sty");
        let target = Path::new("texmf/style/submodules/commands.sty");
        db.insert(source.to_owned());
        db.insert(target.to_owned());

        assert_eq!(db.get("commands.sty"), Some(target));
        for name in ["submodules/commands.sty", "./submodules/commands.sty"] {
            assert_eq!(db.get_relative(source, name), Some(target));
        }
        assert_eq!(db.get_relative(source, "other/commands.sty"), None);
        assert_eq!(db.get_relative(source, "../submodules/commands.sty"), None);
        assert_eq!(
            db.get_relative(Path::new("texmf/style/main.tex"), "submodules/commands.sty"),
            None
        );
    }
}
