use std::path::PathBuf;
use std::str::FromStr;

use crate::stamp::{EntryKind, Stamp, Timestamp};
use crate::text_enum::{UnknownName, text_enum};
use crate::zones::ZoneReason;

text_enum! {
    /// A folder that only makes sense as a whole.
    pub enum ProjectKind {
        /// A git repository.
        Git => "git",
        /// A git worktree, which depends on a repository somewhere else.
        GitWorktree => "git_worktree",
        /// A Python environment. It stops working when it moves.
        PythonEnvironment => "python_environment",
        /// A REAPER project with its audio.
        Reaper => "reaper",
        /// A project of another music program.
        Music => "music",
        /// A game made with Unity, Godot or Unreal.
        Game => "game",
        /// A video or photo project.
        Media => "media",
        /// Source code that is not in a repository.
        Code => "code",
        /// A program that runs without being installed.
        PortableProgram => "portable_program",
    }
}

/// What kind of card an entry deserves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// A loose file.
    File,
    /// A folder that can be entered card by card.
    Folder,
    /// A folder that is one single thing (RF-16).
    Project(ProjectKind),
    /// A symbolic link or a junction.
    Link,
}

impl ItemKind {
    /// The stable name kept in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => EntryKind::File.as_str(),
            Self::Folder => EntryKind::Folder.as_str(),
            Self::Link => EntryKind::Link.as_str(),
            Self::Project(project) => project.as_str(),
        }
    }
}

impl From<ItemKind> for EntryKind {
    fn from(kind: ItemKind) -> Self {
        match kind {
            ItemKind::File => Self::File,
            ItemKind::Folder | ItemKind::Project(_) => Self::Folder,
            ItemKind::Link => Self::Link,
        }
    }
}

impl From<EntryKind> for ItemKind {
    fn from(kind: EntryKind) -> Self {
        match kind {
            EntryKind::File => Self::File,
            EntryKind::Folder => Self::Folder,
            EntryKind::Link => Self::Link,
        }
    }
}

impl FromStr for ItemKind {
    type Err = UnknownName;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        EntryKind::from_str(name)
            .map(Self::from)
            .or_else(|_| ProjectKind::from_str(name).map(Self::Project))
            .map_err(|unknown| UnknownName {
                kind: "ItemKind",
                ..unknown
            })
    }
}

/// What an entry holds. For a file, itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    /// Files at any depth.
    pub files: u64,
    /// Folders at any depth, without counting the entry itself.
    pub folders: u64,
    /// Bytes of all those files.
    pub bytes: u64,
    /// Last change of any of those files.
    pub newest: Option<Timestamp>,
    /// Projects inside, without counting the entry itself.
    pub projects: u64,
    /// Entries that could not be read, so the figures above fall short.
    pub unreadable: u64,
    /// A protected folder inside, if there is one.
    pub protected: Option<ZoneReason>,
}

impl Contents {
    /// Adds what another entry holds.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            files: self.files + other.files,
            folders: self.folders + other.folders,
            bytes: self.bytes + other.bytes,
            newest: self.newest.max(other.newest),
            projects: self.projects + other.projects,
            unreadable: self.unreadable + other.unreadable,
            protected: self.protected.or(other.protected),
        }
    }
}

/// One entry of a folder as it was when it was scanned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Canonical path.
    pub path: PathBuf,
    /// Which card it deserves.
    pub kind: ItemKind,
    /// The entry itself.
    pub stamp: Stamp,
    /// The entry and everything inside it.
    pub contents: Contents,
}

impl Item {
    /// What has to stay the same between deciding and acting.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            kind: self.kind,
            stamp: self.stamp,
            files: self.contents.files,
            bytes: self.contents.bytes,
        }
    }
}

/// What the user saw when deciding. If the disk says otherwise when the time
/// comes to act, the decision no longer applies (RN-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    /// Which card was shown.
    pub kind: ItemKind,
    /// The entry itself.
    pub stamp: Stamp,
    /// Files it held.
    pub files: u64,
    /// Bytes it held.
    pub bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_can_be_stored_and_read_back() {
        let projects = ProjectKind::ALL.iter().copied().map(ItemKind::Project);
        let entries = EntryKind::ALL.iter().copied().map(ItemKind::from);
        for kind in projects.chain(entries) {
            assert_eq!(kind.as_str().parse(), Ok(kind));
        }
    }

    #[test]
    fn adding_up_keeps_the_newest_date_and_the_warnings() {
        let quiet = Contents {
            files: 1,
            bytes: 10,
            newest: Some(Timestamp::from_micros(5)),
            ..Contents::default()
        };
        let guarded = Contents {
            protected: Some(ZoneReason::Cloud),
            unreadable: 1,
            ..Contents::default()
        };
        let sum = quiet.and(guarded);
        assert_eq!((sum.files, sum.bytes, sum.unreadable), (1, 10, 1));
        assert_eq!(sum.newest, quiet.newest);
        assert_eq!(sum.protected, Some(ZoneReason::Cloud));
    }
}
