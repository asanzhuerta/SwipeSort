//! Entries invented for the unit tests, which never touch a disk.

use std::path::PathBuf;

use swipesort_domain::{Contents, EntryKind, Item, ItemKind, ProjectKind, Stamp, Timestamp};

fn at(millis: i64) -> Timestamp {
    Timestamp::from_micros(millis * 1000)
}

/// A file called `name`, of that size, last changed at that millisecond.
pub(crate) fn file(name: &str, bytes: u64, changed: i64) -> Item {
    Item {
        path: PathBuf::from(r"C:\Users\Ejemplo\Downloads").join(name),
        kind: ItemKind::File,
        stamp: Stamp {
            kind: EntryKind::File,
            bytes,
            modified: at(changed),
            created: at(changed),
        },
        contents: Contents {
            files: 1,
            bytes,
            newest: Some(at(changed)),
            ..Contents::default()
        },
    }
}

/// A folder called `name` that holds that much, last changed at that millisecond.
pub(crate) fn folder(name: &str, bytes: u64, changed: i64) -> Item {
    Item {
        path: PathBuf::from(r"C:\Users\Ejemplo\Downloads").join(name),
        kind: ItemKind::Folder,
        stamp: Stamp {
            kind: EntryKind::Folder,
            bytes: 0,
            modified: at(changed),
            created: at(changed),
        },
        contents: Contents {
            files: 3,
            folders: 1,
            bytes,
            newest: Some(at(changed)),
            ..Contents::default()
        },
    }
}

/// A project of that kind.
pub(crate) fn project(name: &str, kind: ProjectKind) -> Item {
    Item {
        kind: ItemKind::Project(kind),
        ..folder(name, 1000, 0)
    }
}
