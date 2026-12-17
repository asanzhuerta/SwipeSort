use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuildError, ThreadPoolBuilder};
use swipesort_domain::{
    Contents, EntryKind, Item, ItemKind, ProtectedZones, ZoneReason, display_path,
};
use swipesort_windows::is_in_cloud;
use thiserror::Error;

use crate::entry::stamp_of;
use crate::project::{self, Child};

/// Windows allows thousands of nested folders, and each level takes some stack.
const STACK_BYTES: usize = 64 * 1024 * 1024;

/// Why something could not be looked at.
#[derive(Debug, Error)]
pub enum ScanError {
    /// Its content is protected, so there is nothing to sort in it.
    #[error("\"{}\" is protected ({})", display_path(.path), .reason.as_str())]
    Protected {
        /// The folder.
        path: PathBuf,
        /// Why.
        reason: ZoneReason,
    },
    /// Windows did not let it be read.
    #[error("cannot read \"{}\": {source}", display_path(.path))]
    Read {
        /// The file or folder.
        path: PathBuf,
        /// The reason Windows gives.
        source: io::Error,
    },
    /// The threads could not be created.
    #[error("cannot start the scanner")]
    Start(#[from] ThreadPoolBuildError),
}

/// The canonical form of a path the user has chosen: absolute, without links and
/// with the `\\?\` prefix. Every other function expects paths like this one.
pub fn canonical(path: &Path) -> Result<PathBuf, ScanError> {
    fs::canonicalize(path).map_err(|source| ScanError::Read {
        path: path.to_owned(),
        source,
    })
}

/// Looks at folders with several threads.
#[derive(Debug)]
pub struct Scanner {
    zones: ProtectedZones,
    threads: ThreadPool,
}

impl Scanner {
    /// A scanner that does not enter the protected folders.
    pub fn new(zones: ProtectedZones) -> Result<Self, ScanError> {
        let threads = ThreadPoolBuilder::new()
            .stack_size(STACK_BYTES)
            .thread_name(|number| format!("scan-{number}"))
            .build()?;
        Ok(Self { zones, threads })
    }

    /// The folders it does not enter.
    pub fn zones(&self) -> &ProtectedZones {
        &self.zones
    }

    /// The entries of `folder`, each one with the total of what it holds.
    pub fn scan(&self, folder: &Path) -> Result<Vec<Item>, ScanError> {
        if let Some(reason) = self.zones.guarding_content(folder) {
            return Err(ScanError::Protected {
                path: folder.to_owned(),
                reason,
            });
        }
        let read_error = |source| ScanError::Read {
            path: folder.to_owned(),
            source,
        };
        let paths = fs::read_dir(folder)
            .and_then(|entries| {
                entries
                    .map(|entry| entry.map(|entry| entry.path()))
                    .collect::<io::Result<Vec<_>>>()
            })
            .map_err(read_error)?;
        let zones = self.zones.below(folder);
        self.threads
            .install(|| paths.par_iter().map(|path| inspect(path, &zones)).collect())
    }

    /// A single entry, seen the same way as [`Scanner::scan`] sees it.
    pub fn inspect(&self, path: &Path) -> Result<Item, ScanError> {
        self.threads.install(|| inspect(path, &self.zones))
    }
}

/// Asks the entry itself for its details. The list of its folder has them too,
/// but Windows updates that list late, and an old date would look like a change.
fn inspect(path: &Path, zones: &ProtectedZones) -> Result<Item, ScanError> {
    let metadata = fs::symlink_metadata(path).map_err(|source| ScanError::Read {
        path: path.to_owned(),
        source,
    })?;
    let path = path.to_owned();
    examine(Entry { path, metadata }, zones)
}

struct Entry {
    path: PathBuf,
    metadata: Metadata,
}

fn read_folder(folder: &Path) -> io::Result<Vec<io::Result<Entry>>> {
    let entries = fs::read_dir(folder)?.map(|entry| {
        let entry = entry?;
        Ok(Entry {
            path: entry.path(),
            metadata: entry.metadata()?,
        })
    });
    Ok(entries.collect())
}

fn examine(entry: Entry, zones: &ProtectedZones) -> Result<Item, ScanError> {
    let Entry { path, metadata } = entry;
    let read_error = |source| ScanError::Read {
        path: path.clone(),
        source,
    };
    let stamp = stamp_of(&metadata).map_err(read_error)?;
    let guard = match zones.guarding(&path) {
        Some(reason) => Some(reason),
        None if is_in_cloud(&path, &metadata).map_err(read_error)? => Some(ZoneReason::Cloud),
        None => None,
    };

    let (kind, contents) = match (stamp.kind, guard) {
        (kind, Some(reason)) => (
            kind.into(),
            Contents {
                bytes: stamp.bytes,
                protected: Some(reason),
                ..Contents::default()
            },
        ),
        (EntryKind::File, None) => (
            ItemKind::File,
            Contents {
                files: 1,
                bytes: stamp.bytes,
                newest: Some(stamp.modified),
                ..Contents::default()
            },
        ),
        (EntryKind::Link, None) => (ItemKind::Link, Contents::default()),
        (EntryKind::Folder, None) => examine_folder(&path, zones),
    };
    Ok(Item {
        path,
        kind,
        stamp,
        contents,
    })
}

/// What a folder is and what it holds. What cannot be read is counted, not hidden.
fn examine_folder(folder: &Path, zones: &ProtectedZones) -> (ItemKind, Contents) {
    let Ok(entries) = read_folder(folder) else {
        return (ItemKind::Folder, unreadable());
    };
    let names: Vec<Child> = entries.iter().flatten().filter_map(child_of).collect();
    let kind = project::detect(&names).map_or(ItemKind::Folder, ItemKind::Project);

    let zones = zones.below(folder);
    let contents = entries
        .into_par_iter()
        .map(|entry| {
            entry
                .ok()
                .and_then(|entry| examine(entry, &zones).ok())
                .map_or_else(unreadable, |item| as_part_of_its_folder(&item))
        })
        .reduce(Contents::default, Contents::and);
    (kind, contents)
}

fn unreadable() -> Contents {
    Contents {
        unreadable: 1,
        ..Contents::default()
    }
}

fn child_of(entry: &Entry) -> Option<Child> {
    let name = entry.path.file_name()?.to_string_lossy().to_lowercase();
    Some((name, stamp_of(&entry.metadata).ok()?.kind))
}

/// What an entry adds to the folder that holds it. A project counts as one, no
/// matter how many more it has inside.
fn as_part_of_its_folder(item: &Item) -> Contents {
    let itself = Contents {
        folders: u64::from(item.stamp.kind == EntryKind::Folder),
        ..Contents::default()
    };
    let projects = match item.kind {
        ItemKind::Project(_) => 1,
        ItemKind::File | ItemKind::Folder | ItemKind::Link => item.contents.projects,
    };
    itself.and(Contents {
        projects,
        ..item.contents
    })
}
