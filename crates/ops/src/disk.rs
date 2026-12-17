use std::fs;
use std::io;
use std::path::Path;

use swipesort_domain::{Blocked, EntryKind, PathKey, Stamp};

use crate::review::{INVENTORY_DRAFT, INVENTORY_NAME};

/// Everything the engine can ask of a disk. There is no way to delete a file that
/// belongs to the user, because no function does it.
pub trait Disk {
    /// What is at `path`, or `None` if there is nothing.
    fn stamp(&self, path: &Path) -> io::Result<Option<Stamp>>;

    /// Whether some folder on the way to `path` is a link, so that the entry is
    /// really somewhere else.
    fn goes_through_link(&self, path: &Path) -> io::Result<bool>;

    /// Whether a folder has nothing inside.
    fn is_empty_folder(&self, folder: &Path) -> io::Result<bool>;

    /// Creates a folder inside another that exists.
    fn create_folder(&self, folder: &Path) -> io::Result<()>;

    /// Removes a folder, only if it is empty.
    fn remove_empty_folder(&self, folder: &Path) -> io::Result<()>;

    /// Changes the place of an entry within its disk. It never replaces another.
    fn relocate(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Writes the inventory of a review folder, or replaces it.
    fn write_inventory(&self, folder: &Path, text: &str) -> io::Result<()>;

    /// Removes the inventory of a review folder, if there is one.
    fn remove_inventory(&self, folder: &Path) -> io::Result<()>;
}

/// The real disks of this PC.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsDisk;

#[allow(
    clippy::disallowed_methods,
    reason = "this is the implementation that the rest of the code must go through"
)]
impl Disk for WindowsDisk {
    fn stamp(&self, path: &Path) -> io::Result<Option<Stamp>> {
        swipesort_scan::stamp(path)
    }

    fn goes_through_link(&self, path: &Path) -> io::Result<bool> {
        for folder in path.ancestors().skip(1) {
            if self.stamp(folder)?.is_some() {
                let real = fs::canonicalize(folder)?;
                return Ok(PathKey::of(&real) != PathKey::of(folder));
            }
        }
        Ok(false)
    }

    fn is_empty_folder(&self, folder: &Path) -> io::Result<bool> {
        Ok(fs::read_dir(folder)?.next().is_none())
    }

    fn create_folder(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir(folder)
    }

    fn remove_empty_folder(&self, folder: &Path) -> io::Result<()> {
        // Windows would also remove a link to a folder, whatever it points to.
        match self.stamp(folder)? {
            Some(stamp) if stamp.kind == EntryKind::Folder => fs::remove_dir(folder),
            Some(_) => Err(io::ErrorKind::NotADirectory.into()),
            None => Ok(()),
        }
    }

    fn relocate(&self, from: &Path, to: &Path) -> io::Result<()> {
        swipesort_windows::relocate(from, to).map_err(|error| {
            // For a folder with an open file inside, Windows says "access denied".
            let is_allowed = || swipesort_windows::check_relocatable(from).is_ok();
            if error.raw_os_error() == Some(ACCESS_DENIED) && is_allowed() {
                io::Error::from_raw_os_error(SHARING_VIOLATION)
            } else {
                error
            }
        })
    }

    fn write_inventory(&self, folder: &Path, text: &str) -> io::Result<()> {
        let draft = folder.join(INVENTORY_DRAFT);
        fs::write(&draft, text)?;
        fs::rename(&draft, folder.join(INVENTORY_NAME))
    }

    fn remove_inventory(&self, folder: &Path) -> io::Result<()> {
        for name in [INVENTORY_DRAFT, INVENTORY_NAME] {
            match fs::remove_file(folder.join(name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

const ACCESS_DENIED: i32 = 5;
const SHARING_VIOLATION: i32 = 32;

/// What a Windows error means for the user.
pub(crate) fn blocked_by(error: &io::Error) -> Blocked {
    let Some(code) = error.raw_os_error() else {
        return match error.kind() {
            io::ErrorKind::NotFound => Blocked::Missing,
            _ => Blocked::Unclear,
        };
    };
    match code {
        // File, folder or network name not found.
        2 | 3 => Blocked::Missing,
        // Access denied, and disk protected against writing.
        ACCESS_DENIED | 19 => Blocked::AccessDenied,
        // Open in another program, whole or in part.
        SHARING_VIOLATION | 33 => Blocked::InUse,
        // Disk full, and no space on the device.
        39 | 112 => Blocked::DiskFull,
        // File exists, and already exists.
        80 | 183 => Blocked::NameTaken,
        // Not ready, no such device, and device not connected.
        21 | 433 | 1167 => Blocked::DiskMissing,
        other => Blocked::System(other),
    }
}
