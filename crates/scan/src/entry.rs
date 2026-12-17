use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

use swipesort_domain::{EntryKind, Stamp};

/// What can be read about an entry without opening it, or `None` if there is
/// nothing at `path`. A link is described itself, not what it points to.
pub fn stamp(path: &Path) -> io::Result<Option<Stamp>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => stamp_of(&metadata).map(Some),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The stamp of an entry whose metadata does not follow links.
pub(crate) fn stamp_of(metadata: &Metadata) -> io::Result<Stamp> {
    let kind = if metadata.is_symlink() {
        EntryKind::Link
    } else if metadata.is_dir() {
        EntryKind::Folder
    } else {
        EntryKind::File
    };
    Ok(Stamp {
        kind,
        bytes: match kind {
            EntryKind::File => metadata.len(),
            EntryKind::Folder | EntryKind::Link => 0,
        },
        modified: metadata.modified()?.into(),
        created: metadata.created()?.into(),
    })
}

/// Windows tells apart a missing entry from a missing folder on the way to it.
/// Here both mean that there is nothing.
fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use swipesort_fixtures::Sandbox;

    #[test]
    fn what_is_missing_has_no_stamp() {
        let disk = Sandbox::new();
        disk.file("file", "x");
        for path in ["nothing", "no folder/nothing", "file/inside a file"] {
            assert_eq!(stamp(&disk.path(path)).unwrap(), None, "{path}");
        }
    }

    #[test]
    fn a_junction_is_a_link_and_not_a_folder() {
        let disk = Sandbox::new();
        disk.file("real/a.txt", "x");
        let link = disk.junction("link", "real");
        assert_eq!(stamp(&link).unwrap().unwrap().kind, EntryKind::Link);
    }
}
