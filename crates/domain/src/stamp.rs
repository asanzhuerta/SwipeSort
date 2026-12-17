use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::text_enum::text_enum;

/// A moment, in microseconds since 1970. Earlier dates are negative.
///
/// Microseconds fit any date a disk can hold in an `i64` and are fine enough to
/// notice that a file has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    /// The moment `micros` microseconds after 1970.
    pub const fn from_micros(micros: i64) -> Self {
        Self(micros)
    }

    /// Microseconds since 1970.
    pub const fn as_micros(self) -> i64 {
        self.0
    }

    /// The current moment.
    pub fn now() -> Self {
        SystemTime::now().into()
    }
}

impl From<SystemTime> for Timestamp {
    fn from(time: SystemTime) -> Self {
        let micros = |span: Duration| i64::try_from(span.as_micros()).unwrap_or(i64::MAX);
        match time.duration_since(UNIX_EPOCH) {
            Ok(after) => Self(micros(after)),
            Err(before) => Self(-micros(before.duration())),
        }
    }
}

text_enum! {
    /// What a directory entry is, before looking inside it.
    pub enum EntryKind {
        /// A regular file.
        File => "file",
        /// A folder that can be entered.
        Folder => "folder",
        /// A symbolic link or a junction. It is never followed.
        Link => "link",
    }
}

/// What can be read about an entry without opening it. It tells whether the
/// entry is still the one the user decided about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stamp {
    /// File, folder or link.
    pub kind: EntryKind,
    /// Size in bytes. Zero for folders and links.
    pub bytes: u64,
    /// Last change of its content or, in a folder, of its list of entries.
    pub modified: Timestamp,
    /// When it was created on this disk. Moving within a disk keeps it.
    pub created: Timestamp,
}

impl Stamp {
    /// Whether both describe the same entry, even if a folder has gained or
    /// lost entries in between.
    pub fn is_same_entry(&self, other: &Self) -> bool {
        match self.kind {
            EntryKind::Folder => other.kind == EntryKind::Folder && self.created == other.created,
            EntryKind::File | EntryKind::Link => self == other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(kind: EntryKind, modified: i64) -> Stamp {
        Stamp {
            kind,
            bytes: 0,
            modified: Timestamp(modified),
            created: Timestamp(7),
        }
    }

    #[test]
    fn dates_before_1970_are_negative() {
        let before = UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(Timestamp::from(before).as_micros(), -1_000_000);
    }

    #[test]
    fn the_first_windows_date_fits() {
        let first = UNIX_EPOCH - Duration::from_hours(3_234_576);
        assert_eq!(Timestamp::from(first).as_micros(), -11_644_473_600_000_000);
    }

    #[test]
    fn a_folder_that_gains_a_file_is_still_the_same_folder() {
        assert!(stamp(EntryKind::Folder, 1).is_same_entry(&stamp(EntryKind::Folder, 2)));
    }

    #[test]
    fn a_file_that_changes_is_no_longer_the_one_decided() {
        assert!(!stamp(EntryKind::File, 1).is_same_entry(&stamp(EntryKind::File, 2)));
        assert!(!stamp(EntryKind::File, 1).is_same_entry(&stamp(EntryKind::Folder, 1)));
    }
}
