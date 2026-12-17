//! Invented disks to test SwipeSort, difficult cases included.
//!
//! Everything is created in a temporary folder that disappears with the test. No
//! link ever points outside it.

#![cfg(windows)]
#![allow(
    clippy::disallowed_methods,
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "a test that cannot prepare its disk must stop"
)]

mod difficult;
mod tree;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

pub use difficult::{DeniedFolder, add_difficult_cases, deny_reading};
pub use tree::{Node, Tree, read_tree};

/// A folder that plays the part of a whole disk.
#[derive(Debug)]
pub struct Sandbox {
    root: PathBuf,
    _folder: TempDir,
}

impl Sandbox {
    /// An empty disk.
    pub fn new() -> Self {
        let folder = TempDir::with_prefix("swipesort-").expect("a temporary folder");
        Self {
            // Canonical, like every path the engine handles: it allows long paths
            // and names that Windows would otherwise change.
            root: fs::canonicalize(folder.path()).expect("its canonical path"),
            _folder: folder,
        }
    }

    /// The root of the disk.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The absolute path of something in this disk.
    pub fn path(&self, relative: impl AsRef<Path>) -> PathBuf {
        relative
            .as_ref()
            .components()
            .fold(self.root.clone(), |path, part| path.join(part))
    }

    /// Creates a file, with the folders it needs.
    pub fn file(&self, relative: impl AsRef<Path>, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("it is inside the disk")).expect("its folder");
        fs::write(&path, content).expect("the file");
        path
    }

    /// Creates a folder, with the ones that hold it.
    pub fn folder(&self, relative: impl AsRef<Path>) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(&path).expect("the folder");
        path
    }

    /// Creates a junction to another folder of this disk.
    pub fn junction(&self, link: impl AsRef<Path>, target: impl AsRef<Path>) -> PathBuf {
        let (link, target) = (self.path(link), self.path(target));
        fs::create_dir_all(link.parent().expect("it is inside the disk")).expect("its folder");
        let output = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([without_prefix(&link), without_prefix(&target)])
            .output()
            .expect("cmd");
        assert!(output.status.success(), "{output:?}");
        link
    }

    /// Everything on the disk, to compare before and after.
    pub fn tree(&self) -> Tree {
        read_tree(&self.root)
    }
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new()
    }
}

/// `cmd` and `icacls` do not understand the `\\?\` prefix.
fn without_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disk_disappears_with_the_test() {
        let disk = Sandbox::new();
        add_difficult_cases(&disk);
        let root = disk.root().to_owned();
        assert!(root.exists());
        drop(disk);
        assert!(!root.exists());
    }

    #[test]
    fn a_junction_does_not_drag_its_target_away() {
        let kept = Sandbox::new();
        kept.file("real/a.txt", "x");
        kept.junction("link", "real");
        fs::remove_dir(kept.path("link")).expect("only the link");
        assert!(kept.path("real/a.txt").exists());
    }
}
