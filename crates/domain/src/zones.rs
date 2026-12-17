use std::path::Path;

use crate::path_key::PathKey;
use crate::text_enum::text_enum;

text_enum! {
    /// Why a folder must not be touched.
    pub enum ZoneReason {
        /// Windows itself.
        Windows => "windows",
        /// An installed program.
        Programs => "programs",
        /// Data that programs keep for themselves, such as `AppData`.
        ProgramData => "program_data",
        /// A folder that a program created among the user's documents.
        ProgramDocuments => "program_documents",
        /// A folder synchronised with the cloud.
        Cloud => "cloud",
        /// One of the main folders, such as Downloads. Its content is not protected.
        UserFolder => "user_folder",
        /// System data at the root of a disk.
        DiskSystem => "disk_system",
        /// What SwipeSort has already set aside.
        Review => "review",
        /// A folder protected by the user.
        UserChoice => "user_choice",
    }
}

/// How far the protection of a folder goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The folder and everything inside it.
    Everything,
    /// Only the folder itself: what it holds can be sorted.
    FolderItself,
}

/// A protected folder.
#[derive(Debug, Clone)]
pub struct Zone {
    key: PathKey,
    reach: Reach,
    reason: ZoneReason,
}

impl Zone {
    /// Protects `folder`, which must be a canonical path.
    pub fn new(folder: &Path, reach: Reach, reason: ZoneReason) -> Self {
        Self {
            key: PathKey::of(folder),
            reach,
            reason,
        }
    }

    fn holds(&self, path: &PathKey) -> bool {
        match self.reach {
            Reach::Everything => path.is_in(&self.key),
            Reach::FolderItself => *path == self.key,
        }
    }
}

/// How a path clashes with a protected folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// The path is protected.
    Inside(ZoneReason),
    /// The path holds something protected, so it cannot be moved as a whole.
    Contains(ZoneReason),
}

/// The folders that nothing in SwipeSort may change (RF-20).
#[derive(Debug, Clone, Default)]
pub struct ProtectedZones(Vec<Zone>);

impl ProtectedZones {
    /// Groups the given zones.
    pub fn new(zones: impl IntoIterator<Item = Zone>) -> Self {
        Self(zones.into_iter().collect())
    }

    /// Adds one more zone.
    pub fn protect(&mut self, zone: Zone) {
        self.0.push(zone);
    }

    /// Whether nothing is protected.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Only the zones strictly inside `folder`. They are enough to check anything
    /// inside it, as long as its content is not protected.
    #[must_use]
    pub fn below(&self, folder: &Path) -> Self {
        let key = PathKey::of(folder);
        let below = self.0.iter().filter(|zone| zone.key.is_strictly_in(&key));
        Self(below.cloned().collect())
    }

    /// Why the content of `folder` cannot be sorted, if it is protected.
    pub fn guarding_content(&self, folder: &Path) -> Option<ZoneReason> {
        let key = PathKey::of(folder);
        self.0
            .iter()
            .find(|zone| zone.reach == Reach::Everything && zone.holds(&key))
            .map(|zone| zone.reason)
    }

    /// Why nothing can be put at or taken from `path`, if it is protected.
    pub fn guarding(&self, path: &Path) -> Option<ZoneReason> {
        self.guarding_key(&PathKey::of(path))
    }

    /// Why `path` cannot be moved as a whole, if it is or holds something protected.
    pub fn conflict(&self, path: &Path) -> Option<Conflict> {
        let key = PathKey::of(path);
        if let Some(reason) = self.guarding_key(&key) {
            return Some(Conflict::Inside(reason));
        }
        self.0
            .iter()
            .find(|zone| zone.key.is_strictly_in(&key))
            .map(|zone| Conflict::Contains(zone.reason))
    }

    fn guarding_key(&self, key: &PathKey) -> Option<ZoneReason> {
        self.0
            .iter()
            .find(|zone| zone.holds(key))
            .map(|zone| zone.reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones() -> ProtectedZones {
        let zone = |path: &str, reach, reason| Zone::new(Path::new(path), reach, reason);
        ProtectedZones::new([
            zone("/u/AppData", Reach::Everything, ZoneReason::ProgramData),
            zone("/u/Downloads", Reach::FolderItself, ZoneReason::UserFolder),
        ])
    }

    #[test]
    fn everything_inside_a_zone_is_protected() {
        for path in ["/u/AppData", "/u/appdata", "/u/AppData/Local/x"] {
            assert_eq!(
                zones().conflict(Path::new(path)),
                Some(Conflict::Inside(ZoneReason::ProgramData)),
                "{path}"
            );
        }
    }

    #[test]
    fn what_holds_a_zone_cannot_move_as_a_whole() {
        assert_eq!(
            zones().conflict(Path::new("/u")),
            Some(Conflict::Contains(ZoneReason::ProgramData))
        );
    }

    #[test]
    fn a_main_folder_stays_but_its_content_can_be_sorted() {
        assert_eq!(
            zones().guarding(Path::new("/u/Downloads")),
            Some(ZoneReason::UserFolder)
        );
        assert_eq!(zones().conflict(Path::new("/u/Downloads/a.zip")), None);
    }

    #[test]
    fn the_content_of_a_main_folder_is_not_protected() {
        assert_eq!(zones().guarding_content(Path::new("/u/Downloads")), None);
        assert_eq!(
            zones().guarding_content(Path::new("/u/AppData/Local")),
            Some(ZoneReason::ProgramData)
        );
    }

    #[test]
    fn only_the_zones_below_matter_inside_a_folder() {
        assert!(!zones().below(Path::new("/u")).is_empty());
        assert!(zones().below(Path::new("/u/Downloads")).is_empty());
    }

    #[test]
    fn a_similar_name_is_not_protected() {
        assert_eq!(zones().conflict(Path::new("/u/AppData2")), None);
    }
}
