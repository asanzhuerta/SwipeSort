use std::collections::BTreeSet;
use std::io;
use std::path::{Component, Path};

use swipesort_domain::{Action, Blocked, OperationId, RelativePath, Timestamp, VolumeId};
use swipesort_store::{InReview, Store, StoreError};
pub use swipesort_windows::Removal;

use crate::disk::{Disk, blocked_by};
use crate::review::FOLDER_NAME;
use crate::volumes::MountedVolumes;

/// Where things go when they leave the review folder.
pub trait Trash {
    /// Sends it to the Recycle Bin, or does nothing if it would be for good.
    fn recycle(&self, path: &Path) -> io::Result<Removal>;

    /// Deletes it without the Recycle Bin.
    fn delete_for_good(&self, path: &Path) -> io::Result<Removal>;
}

/// The Recycle Bin of Windows.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsTrash;

impl Trash for WindowsTrash {
    fn recycle(&self, path: &Path) -> io::Result<Removal> {
        swipesort_windows::recycle(path)
    }

    fn delete_for_good(&self, path: &Path) -> io::Result<Removal> {
        swipesort_windows::delete_for_good(path)
    }
}

/// What happened to each thing that was asked to leave the review folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Emptied {
    /// In the Recycle Bin.
    pub recycled: Vec<OperationId>,
    /// Gone for good, as the user confirmed.
    pub deleted: Vec<OperationId>,
    /// Still in review: the Recycle Bin cannot take them, and the user has not
    /// confirmed that they go for good.
    pub would_be_deleted: Vec<OperationId>,
    /// Still in review, and why.
    pub failed: Vec<(OperationId, Blocked)>,
}

/// Takes things out of the review folder, which is the only place SwipeSort
/// sends anything to the Recycle Bin from. Once out, they cannot be undone.
pub struct ReviewBin<'a, D, T> {
    disk: D,
    trash: T,
    store: &'a mut Store,
    volumes: &'a MountedVolumes,
}

impl<'a, D: Disk, T: Trash> ReviewBin<'a, D, T> {
    /// Works on the review folders of the disks that are connected.
    pub fn new(disk: D, trash: T, store: &'a mut Store, volumes: &'a MountedVolumes) -> Self {
        Self {
            disk,
            trash,
            store,
            volumes,
        }
    }

    /// Sends the chosen things to the Recycle Bin. What would be deleted for good
    /// is left where it is, unless `for_good` says that the user has confirmed it.
    pub fn take_out(
        &mut self,
        chosen: &[OperationId],
        for_good: bool,
    ) -> Result<Emptied, StoreError> {
        let in_review = self.store.in_review()?;
        let mut emptied = Emptied::default();
        let mut touched = BTreeSet::new();
        for &id in chosen {
            let Some(entry) = in_review.iter().find(|entry| entry.operation.id == id) else {
                emptied.failed.push((id, Blocked::Missing));
                continue;
            };
            match self.remove(entry, for_good) {
                Ok(Removal::Recycled) => {
                    self.store.record_trashed(id, false, Timestamp::now())?;
                    emptied.recycled.push(id);
                }
                Ok(Removal::Deleted) => {
                    self.store.record_trashed(id, true, Timestamp::now())?;
                    emptied.deleted.push(id);
                }
                Ok(Removal::WouldBeDeleted) => emptied.would_be_deleted.push(id),
                Err(reason) => emptied.failed.push((id, reason)),
            }
            if let Some(folder) = batch_folder(entry) {
                touched.insert((entry.operation.volume, folder));
            }
        }
        self.tidy(&touched)?;
        Ok(emptied)
    }

    fn remove(&self, entry: &InReview, for_good: bool) -> Result<Removal, Blocked> {
        let Action::Relocate { to, stamp, .. } = &entry.operation.action else {
            return Err(Blocked::Unclear);
        };
        // Whatever the journal says, nothing outside the review folder leaves.
        if batch_folder(entry).is_none() {
            return Err(Blocked::Unclear);
        }
        let root = self
            .volumes
            .root_of(entry.operation.volume)
            .ok_or(Blocked::DiskMissing)?;
        let path = to.under(root);
        match self.disk.stamp(&path) {
            Ok(Some(now)) if now.is_same_entry(stamp) => {}
            Ok(Some(_)) => return Err(Blocked::Changed),
            Ok(None) => return Err(Blocked::Missing),
            Err(error) => return Err(blocked_by(&error)),
        }
        match self
            .trash
            .recycle(&path)
            .map_err(|error| blocked_by(&error))?
        {
            Removal::WouldBeDeleted if for_good => self
                .trash
                .delete_for_good(&path)
                .map_err(|error| blocked_by(&error)),
            removal => Ok(removal),
        }
    }

    /// Removes the folders of the batches that have nothing left in review but
    /// their inventory, and the review folder itself when it is empty. What the
    /// user may have put there stops it, and that is fine.
    fn tidy(&mut self, touched: &BTreeSet<(VolumeId, RelativePath)>) -> Result<(), StoreError> {
        let left = self.store.in_review()?;
        for (volume, folder) in touched {
            let still_used = left.iter().any(|entry| {
                entry.operation.volume == *volume && batch_folder(entry).as_ref() == Some(folder)
            });
            let Some(root) = self.volumes.root_of(*volume) else {
                continue;
            };
            if !still_used {
                let path = folder.under(root);
                if self.disk.remove_inventory(&path).is_ok() {
                    let _ = self.disk.remove_empty_folder(&path);
                }
            }
            if let Some(review) = folder.parent() {
                let review = review.under(root);
                if matches!(self.disk.is_empty_folder(&review), Ok(true)) {
                    let _ = self.disk.remove_empty_folder(&review);
                }
            }
        }
        Ok(())
    }
}

/// The folder of the batch, inside the review folder, that holds the entry; or
/// `None` if the entry is not directly in one.
fn batch_folder(entry: &InReview) -> Option<RelativePath> {
    let Action::Relocate { to, .. } = &entry.operation.action else {
        return None;
    };
    let mut parts = to.as_path().components();
    let review = parts.next()?;
    let batch = parts.next()?;
    let name = parts.next();
    let in_review = review == Component::Normal(FOLDER_NAME.as_ref());
    (in_review && name.is_some() && parts.next().is_none())
        .then(|| RelativePath::new(Path::new(FOLDER_NAME).join(batch)).ok())
        .flatten()
}
