use std::path::{Component, Path, PathBuf};

use thiserror::Error;

use crate::path_key::PathKey;

/// Serial number of a disk. Unlike its letter, it does not change when a USB
/// drive is plugged into another port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VolumeId(pub u32);

/// A path inside a disk, counted from its root. It only goes down: it has no
/// drive letter, no `.` and no `..`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelativePath(PathBuf);

/// The path does not go down from the root of a disk.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("\"{}\" is not a path inside the disk", .0.display())]
pub struct NotRelative(pub PathBuf);

impl RelativePath {
    /// Checks that `path` only goes down and is not empty.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, NotRelative> {
        let path = path.into();
        let goes_down = path
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        if goes_down && !path.as_os_str().is_empty() {
            Ok(Self(path))
        } else {
            Err(NotRelative(path))
        }
    }

    /// The part of `path` below `root`.
    pub fn between(root: &Path, path: &Path) -> Result<Self, NotRelative> {
        path.strip_prefix(root)
            .map_err(|_| NotRelative(path.to_owned()))
            .and_then(Self::new)
    }

    /// The path counted from the root of the disk.
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// The absolute path, given where the disk is mounted now.
    pub fn under(&self, root: &Path) -> PathBuf {
        root.join(&self.0)
    }

    /// This path followed by `rest`, which must also go down.
    pub fn join(&self, rest: impl AsRef<Path>) -> Result<Self, NotRelative> {
        Self::new(rest.as_ref()).map(|rest| Self(self.0.join(rest.0)))
    }

    /// The folder that holds it, unless it is the root of the disk.
    pub fn parent(&self) -> Option<Self> {
        self.0.parent().and_then(|parent| Self::new(parent).ok())
    }

    /// Where this ends up when `from` moves to `to`, if it goes along with it.
    pub fn carried(&self, from: &Self, to: &Self) -> Option<Self> {
        let goes_along = self.key().is_in(&from.key());
        goes_along.then(|| {
            let rest = self.0.components().skip(from.0.components().count());
            Self(to.0.components().chain(rest).collect())
        })
    }

    /// The path as Windows compares it.
    pub fn key(&self) -> PathKey {
        PathKey::of(&self.0)
    }

    /// The folders that hold it, from the closest to the furthest.
    pub fn ancestors(&self) -> impl Iterator<Item = Self> {
        std::iter::successors(self.parent(), Self::parent)
    }
}

/// Where something is: in which disk and in which place of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Location {
    /// The disk.
    pub volume: VolumeId,
    /// The place, counted from its root.
    pub path: RelativePath,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_only_goes_down() {
        assert!(RelativePath::new("a/b").is_ok());
        for path in ["", "..", "a/../b", "/a"] {
            assert!(RelativePath::new(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn joining_cannot_escape() {
        let folder = RelativePath::new("a").unwrap();
        assert_eq!(folder.join("b/c").unwrap().as_path(), Path::new("a/b/c"));
        for rest in ["", "..", "/b"] {
            assert!(folder.join(rest).is_err(), "{rest:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn it_has_no_drive() {
        for path in [r"C:\a", "C:a", r"\a", r"\\nas\disk\a"] {
            assert!(RelativePath::new(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn it_survives_a_change_of_drive() {
        let path = RelativePath::between(Path::new("/media/e"), Path::new("/media/e/a/b")).unwrap();
        assert_eq!(path.under(Path::new("/media/f")), Path::new("/media/f/a/b"));
    }

    #[test]
    fn what_is_inside_a_folder_goes_along_with_it() {
        let path = |text| RelativePath::new(text).unwrap();
        let carried = |place| path(place).carried(&path("Music/old"), &path("new"));
        assert_eq!(carried("music/OLD/a/b.wav"), Some(path("new/a/b.wav")));
        assert_eq!(carried("Music/old"), Some(path("new")));
        assert_eq!(carried("Music/older"), None);
        assert_eq!(carried("Music"), None);
    }

    #[test]
    fn ancestors_go_from_the_closest_to_the_furthest() {
        let path = RelativePath::new("a/b/c").unwrap();
        let ancestors: Vec<_> = path.ancestors().map(|folder| folder.0).collect();
        assert_eq!(ancestors, [Path::new("a/b"), Path::new("a")]);
    }
}
