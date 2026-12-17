use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use swipesort_domain::{
    Action, BatchId, Blocked, DecisionId, EntryKind, Operation, OperationId, OperationState,
    ProtectedZones, Purpose, RelativePath, Stamp, Timestamp, VolumeId, display_path,
};
use swipesort_store::{NewOperation, Store, StoreError};

use crate::disk::{Disk, blocked_by};
use crate::planner::{Plan, missing_folders};
use crate::review;
use crate::volumes::MountedVolumes;

/// What has changed place in a run, and what could not. When undoing, these are
/// the operations that are undone, not the ones that undo them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The batch.
    pub batch: BatchId,
    /// What changed place and was checked.
    pub completed: Vec<OperationId>,
    /// What did not, and why. If the disk has gone, it may have changed place, and
    /// [`Engine::recover`] will find out when it is back.
    pub failed: Vec<(OperationId, Blocked)>,
    /// Why the inventory of the review folder is not up to date, if it is not. The
    /// files are in their place and the journal knows where they come from.
    pub inventory: Option<Blocked>,
}

/// A batch that was cut before finishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interrupted {
    /// The batch.
    pub batch: BatchId,
    /// Steps that had not been taken. The user decides whether to go on or undo.
    pub waiting: usize,
    /// Steps that cannot be checked until their disk is connected again.
    pub unreachable: usize,
}

/// What the disk says about a step that may have been cut halfway.
enum Observation {
    Happened,
    DidNotHappen,
    Unclear,
    Unreachable,
}

/// Carries out plans, undoes them and picks them up after a cut.
///
/// Each step is written in the journal as started before touching the disk. If
/// the PC turns off at any point, the journal and the disk are enough to know
/// what happened.
///
/// It works with the disks that are connected when it is created. If one comes
/// or goes, create another.
pub struct Engine<'a, D> {
    disk: D,
    store: &'a mut Store,
    zones: &'a ProtectedZones,
    volumes: &'a MountedVolumes,
}

impl<'a, D: Disk> Engine<'a, D> {
    /// An engine that writes to that journal and respects those zones. The review
    /// folder is not one of them: the engine is who fills and empties it.
    pub fn new(
        disk: D,
        store: &'a mut Store,
        zones: &'a ProtectedZones,
        volumes: &'a MountedVolumes,
    ) -> Self {
        Self {
            disk,
            store,
            zones,
            volumes,
        }
    }

    /// Carries out a plan that the user has confirmed. What fails does not stop
    /// the rest.
    pub fn apply(&mut self, plan: &Plan) -> Result<Report, StoreError> {
        let batch = self
            .store
            .create_batch(&plan.label, &plan.operations, Timestamp::now())?;
        self.resume(batch)
    }

    /// Takes the steps of a batch that are still waiting.
    pub fn resume(&mut self, batch: BatchId) -> Result<Report, StoreError> {
        let mut report = self.settled(batch)?;
        let waiting = self.store.operations_in(batch, OperationState::Planned)?;
        self.perform_all(&waiting, &mut report)?;
        self.finish(&mut report)?;
        Ok(report)
    }

    /// Puts back what a decision moved. `None` if it has no effect in force.
    pub fn undo_decision(&mut self, decision: DecisionId) -> Result<Option<Report>, StoreError> {
        let Some(operation) = self.store.operation_for(decision)? else {
            return Ok(None);
        };
        let report = Report::new(operation.batch);
        self.undo(&[operation], report).map(Some)
    }

    /// Puts back everything a batch moved, and cancels what it had not done yet.
    pub fn undo_batch(&mut self, batch: BatchId) -> Result<Report, StoreError> {
        let report = self.settled(batch)?;
        for operation in self.store.operations_in(batch, OperationState::Planned)? {
            self.advance(&operation, OperationState::Undone)?;
        }
        // Backwards, so that a folder is in its place before what was inside it.
        let mut moved = self.store.operations_in(batch, OperationState::Verified)?;
        moved.retain(|operation| {
            matches!(
                purpose_of(operation),
                Some(Purpose::Move | Purpose::SetAside)
            )
        });
        moved.reverse();
        self.undo(&moved, report)
    }

    /// Finds out how the batches that were cut ended up. It must run before
    /// anything else when the program starts. It puts nothing in another place: it
    /// compares the journal with the disk, and tidies up the review folder.
    pub fn recover(&mut self) -> Result<Vec<Interrupted>, StoreError> {
        let mut interrupted = Vec::new();
        for batch in self.store.open_batches()? {
            let unreachable = self.settle(batch.id)?.len();
            let waiting = self
                .store
                .operations_in(batch.id, OperationState::Planned)?
                .len();
            self.finish(&mut Report::new(batch.id))?;
            interrupted.push(Interrupted {
                batch: batch.id,
                waiting,
                unreachable,
            });
        }
        Ok(interrupted)
    }

    fn undo(&mut self, operations: &[Operation], mut report: Report) -> Result<Report, StoreError> {
        for operation in operations {
            match self.steps_to_undo(operation)? {
                Ok(steps) => {
                    let steps = self
                        .store
                        .extend_batch(report.batch, &steps, Timestamp::now())?;
                    self.perform_all(&steps, &mut report)?;
                }
                Err(reason) => report.failed.push((operation.id, reason)),
            }
        }
        self.finish(&mut report)?;
        Ok(report)
    }

    /// The steps that put something back, or why it cannot be done now.
    fn steps_to_undo(
        &self,
        operation: &Operation,
    ) -> Result<Result<Vec<NewOperation>, Blocked>, StoreError> {
        let Action::Relocate {
            from,
            to,
            stamp: expected,
            ..
        } = &operation.action
        else {
            return Ok(Ok(Vec::new()));
        };
        let Some(root) = self.root_of(operation.volume) else {
            return Ok(Err(Blocked::DiskMissing));
        };
        let later = self.store.relocations_after(operation)?;
        let current = where_it_is_now(to, &later);
        let stamp = match self.disk.stamp(&current.under(&root)) {
            Ok(Some(stamp)) if stamp.kind == expected.kind => stamp,
            // Something else has taken its place.
            Ok(Some(_)) => return Ok(Err(Blocked::Changed)),
            Ok(None) => return Ok(Err(Blocked::Missing)),
            Err(error) => return Ok(Err(blocked_by(&error))),
        };

        // A folder that SwipeSort took somewhere else has to come back first. One
        // that the user removed is created again.
        let missing = missing_folders(&self.disk, from, &root);
        let left = |folder: &RelativePath| {
            later
                .iter()
                .filter_map(origin_of)
                .any(|origin| origin.key() == folder.key())
        };
        if missing.iter().any(left) {
            return Ok(Err(Blocked::OriginMoved));
        }
        let step = |action, undoes| NewOperation {
            volume: operation.volume,
            action,
            decision: None,
            undoes,
        };
        let restore = Action::Relocate {
            from: current,
            to: from.clone(),
            purpose: Purpose::Restore,
            stamp,
        };
        Ok(Ok(missing
            .into_iter()
            .map(|folder| step(Action::CreateFolder { folder }, None))
            .chain([step(restore, Some(operation.id))])
            .collect()))
    }

    fn perform_all(
        &mut self,
        operations: &[Operation],
        report: &mut Report,
    ) -> Result<(), StoreError> {
        for operation in operations {
            let outcome = self.perform(operation)?;
            if purpose_of(operation).is_some() {
                let subject = operation.undoes.unwrap_or(operation.id);
                match outcome {
                    Ok(()) => report.completed.push(subject),
                    Err(reason) => report.failed.push((subject, reason)),
                }
            }
        }
        Ok(())
    }

    /// One step: check, note that it starts, act, note that it is done, check again.
    fn perform(&mut self, operation: &Operation) -> Result<Result<(), Blocked>, StoreError> {
        let Some(root) = self.root_of(operation.volume) else {
            return self.fail(operation, Blocked::DiskMissing);
        };
        if let Err(reason) = self.check(operation, &root)? {
            return self.fail(operation, reason);
        }
        if self.is_needless(operation, &root) {
            self.advance(operation, OperationState::Undone)?;
            return Ok(Ok(()));
        }

        self.advance(operation, OperationState::Started)?;
        let error = self.act(&operation.action, &root).err();
        if error.is_none() {
            self.advance(operation, OperationState::Done)?;
        }
        match (self.observe(operation), error.as_ref().map(blocked_by)) {
            // It stays as it is, and it will be checked when the disk is back.
            (Observation::Unreachable, _) => Ok(Err(Blocked::DiskMissing)),
            // There was already something there, so it is not the result of this.
            (_, Some(Blocked::NameTaken)) => self.fail(operation, Blocked::NameTaken),
            // What counts is the disk, even if Windows says that it failed.
            (Observation::Happened, _) => {
                if error.is_some() {
                    self.advance(operation, OperationState::Done)?;
                }
                self.store.verify(operation, Timestamp::now())?;
                Ok(Ok(()))
            }
            (Observation::DidNotHappen | Observation::Unclear, reason) => {
                self.fail(operation, reason.unwrap_or(Blocked::Unclear))
            }
        }
    }

    fn act(&self, action: &Action, root: &Path) -> io::Result<()> {
        match action {
            Action::CreateFolder { folder } => self.disk.create_folder(&folder.under(root)),
            Action::RemoveFolder { folder } => self.disk.remove_empty_folder(&folder.under(root)),
            Action::Relocate { from, to, .. } => {
                self.disk.relocate(&from.under(root), &to.under(root))
            }
        }
    }

    /// Looks at the disk one last time before acting. Time has passed since the
    /// plan, and these rules hold no matter who asks for the step (RF-20).
    fn check(&self, operation: &Operation, root: &Path) -> Result<Result<(), Blocked>, StoreError> {
        let (from, to, purpose, stamp) = match &operation.action {
            Action::CreateFolder { folder } | Action::RemoveFolder { folder } => {
                return Ok(self.check_place(&folder.under(root)));
            }
            Action::Relocate {
                from,
                to,
                purpose,
                stamp,
            } => (from, to, *purpose, stamp),
        };
        if let Some(reason) = self.blocked_by_another(operation, from, to, root)? {
            return Ok(Err(reason));
        }
        let (from, to) = (from.under(root), to.under(root));
        Ok(self
            .check_source(&from, stamp, purpose)
            .and_then(|()| self.check_place(&to))
            .and_then(|()| self.check_vacant(&to)))
    }

    fn check_source(&self, path: &Path, expected: &Stamp, purpose: Purpose) -> Result<(), Blocked> {
        if let Some(conflict) = self.zones.conflict(path) {
            return Err(conflict.into());
        }
        self.check_direct(path)?;
        let found = self
            .disk
            .stamp(path)
            .map_err(|error| blocked_by(&error))?
            .ok_or(Blocked::Missing)?;
        let is_expected = match purpose {
            // What was edited after moving it can go back all the same.
            Purpose::Restore => found.kind == expected.kind,
            Purpose::Move | Purpose::SetAside => found.is_same_entry(expected),
        };
        if is_expected {
            Ok(())
        } else {
            Err(Blocked::Changed)
        }
    }

    fn check_place(&self, path: &Path) -> Result<(), Blocked> {
        if let Some(reason) = self.zones.guarding(path) {
            return Err(Blocked::Protected(reason));
        }
        self.check_direct(path)
    }

    fn check_direct(&self, path: &Path) -> Result<(), Blocked> {
        match self.disk.goes_through_link(path) {
            Ok(false) => Ok(()),
            Ok(true) => Err(Blocked::ThroughLink),
            Err(error) => Err(blocked_by(&error)),
        }
    }

    fn check_vacant(&self, path: &Path) -> Result<(), Blocked> {
        match self.disk.stamp(path) {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err(Blocked::NameTaken),
            Err(error) => Err(blocked_by(&error)),
        }
    }

    /// Why a step cannot be taken because another of its batch failed before:
    /// something that had to leave the folder first, or a folder for it to go to.
    fn blocked_by_another(
        &self,
        operation: &Operation,
        from: &RelativePath,
        to: &RelativePath,
        root: &Path,
    ) -> Result<Option<Blocked>, StoreError> {
        let has_where_to_go = to.parent().is_none_or(|folder| {
            let found = self.disk.stamp(&folder.under(root));
            matches!(found, Ok(Some(_)))
        });
        let (from, to) = (from.key(), to.key());
        let failed = self
            .store
            .operations_in(operation.batch, OperationState::Failed)?;
        Ok(failed
            .iter()
            .filter(|failed| failed.volume == operation.volume)
            .find_map(|failed| match &failed.action {
                Action::Relocate { from: stuck, .. } if stuck.key().is_strictly_in(&from) => {
                    Some(Blocked::ContainsBlocked)
                }
                Action::CreateFolder { folder }
                    if !has_where_to_go && to.is_strictly_in(&folder.key()) =>
                {
                    failed.failure
                }
                _ => None,
            }))
    }

    /// Whether the folder that was going to be created exists by now. It does not
    /// count as created by SwipeSort, so undoing will not remove it.
    fn is_needless(&self, operation: &Operation, root: &Path) -> bool {
        let Action::CreateFolder { folder } = &operation.action else {
            return false;
        };
        let found = self.disk.stamp(&folder.under(root));
        matches!(found, Ok(Some(stamp)) if stamp.kind == EntryKind::Folder)
    }

    /// A report of a batch whose cut steps have been checked. The ones that cannot
    /// be checked yet are already in it.
    fn settled(&mut self, batch: BatchId) -> Result<Report, StoreError> {
        let mut report = Report::new(batch);
        for operation in self.settle(batch)? {
            let subject = operation.undoes.unwrap_or(operation.id);
            report.failed.push((subject, Blocked::DiskMissing));
        }
        Ok(report)
    }

    /// Finds out how the steps that were cut halfway ended up, and returns the ones
    /// that cannot be checked because their disk is not there.
    fn settle(&mut self, batch: BatchId) -> Result<Vec<Operation>, StoreError> {
        let mut unreachable = Vec::new();
        for state in [OperationState::Started, OperationState::Done] {
            let was_started = state == OperationState::Started;
            for operation in self.store.operations_in(batch, state)? {
                match self.observe(&operation) {
                    Observation::Happened => {
                        if was_started {
                            self.advance(&operation, OperationState::Done)?;
                        }
                        self.store.verify(&operation, Timestamp::now())?;
                    }
                    Observation::DidNotHappen if was_started => {
                        self.advance(&operation, OperationState::Planned)?;
                    }
                    Observation::DidNotHappen | Observation::Unclear => {
                        self.store
                            .fail(operation.id, Blocked::Unclear, Timestamp::now())?;
                    }
                    Observation::Unreachable => unreachable.push(operation),
                }
            }
        }
        Ok(unreachable)
    }

    /// Compares a step with the disk. Within a disk, moving is all or nothing, so
    /// the entry is at one end or at the other.
    fn observe(&self, operation: &Operation) -> Observation {
        let Some(root) = self.root_of(operation.volume) else {
            return Observation::Unreachable;
        };
        let look = |path: &RelativePath| self.disk.stamp(&path.under(&root));
        match &operation.action {
            Action::CreateFolder { folder } => match look(folder) {
                Ok(Some(stamp)) if stamp.kind == EntryKind::Folder => Observation::Happened,
                Ok(None) => Observation::DidNotHappen,
                Ok(Some(_)) => Observation::Unclear,
                Err(_) => Observation::Unreachable,
            },
            Action::RemoveFolder { folder } => match look(folder) {
                Ok(None) => Observation::Happened,
                Ok(Some(_)) => Observation::DidNotHappen,
                Err(_) => Observation::Unreachable,
            },
            Action::Relocate {
                from, to, stamp, ..
            } => match (look(from), look(to)) {
                (Err(_), _) | (_, Err(_)) => Observation::Unreachable,
                (Ok(Some(source)), _) if source.is_same_entry(stamp) => Observation::DidNotHappen,
                (_, Ok(Some(target))) if target.is_same_entry(stamp) => Observation::Happened,
                // It has been edited since, but there is only one candidate.
                (Ok(Some(_)), Ok(None)) => Observation::DidNotHappen,
                (Ok(None), Ok(Some(_))) => Observation::Happened,
                _ => Observation::Unclear,
            },
        }
    }

    /// Leaves the review folder in order and closes the batch, unless there is
    /// something left to do or to check.
    fn finish(&mut self, report: &mut Report) -> Result<(), StoreError> {
        let batch = self.store.batch(report.batch)?;
        let operations = self.store.operations(batch.id)?;
        let is_open = |operation: &Operation| {
            matches!(
                operation.state,
                OperationState::Planned | OperationState::Started | OperationState::Done
            )
        };
        if operations.iter().any(is_open) {
            return Ok(());
        }

        let volumes: BTreeSet<_> = operations
            .iter()
            .map(|operation| operation.volume)
            .collect();
        for volume in volumes {
            if let Err(reason) = self.refresh_inventory(&batch, volume, &operations) {
                report.inventory = Some(reason);
            }
        }
        for (volume, folder) in folders_left_behind(&operations) {
            self.remove_if_left_over(batch.id, volume, &folder)?;
        }
        self.store.close_batch(batch.id, Timestamp::now())
    }

    /// Writes the list of what a batch has in review, or removes it if there is
    /// nothing left.
    fn refresh_inventory(
        &self,
        batch: &swipesort_store::Batch,
        volume: VolumeId,
        operations: &[Operation],
    ) -> Result<(), Blocked> {
        let root = self.root_of(volume).ok_or(Blocked::DiskMissing)?;
        let folder = review::batch_folder(&batch.label)
            .map_err(|_| Blocked::Unclear)?
            .under(&root);
        let blocked = |error: std::io::Error| blocked_by(&error);
        if self.disk.stamp(&folder).map_err(blocked)?.is_none() {
            return Ok(());
        }

        let entries: Vec<_> = operations
            .iter()
            .filter(|operation| {
                operation.volume == volume && operation.state == OperationState::Verified
            })
            .filter_map(|operation| match &operation.action {
                Action::Relocate {
                    from,
                    to,
                    purpose: Purpose::SetAside,
                    ..
                } => Some((
                    to.as_path().file_name()?.to_string_lossy().into_owned(),
                    display_path(&from.under(&root)),
                )),
                _ => None,
            })
            .collect();
        if entries.is_empty() {
            self.disk.remove_inventory(&folder).map_err(blocked)
        } else {
            let text = review::inventory(batch.created_at, &entries);
            self.disk.write_inventory(&folder, &text).map_err(blocked)
        }
    }

    /// Removes `folder` and the ones that hold it, as long as SwipeSort created
    /// them and they are empty.
    fn remove_if_left_over(
        &mut self,
        batch: BatchId,
        volume: VolumeId,
        folder: &RelativePath,
    ) -> Result<(), StoreError> {
        let Some(root) = self.root_of(volume) else {
            return Ok(());
        };
        let created = self.store.created_folders(volume)?;
        for folder in std::iter::once(folder.clone()).chain(folder.ancestors()) {
            let path = folder.under(&root);
            // It was not created in the end, or the user has removed it.
            if matches!(self.disk.stamp(&path), Ok(None)) {
                continue;
            }
            let creation = created.iter().find(|creation| {
                matches!(&creation.action, Action::CreateFolder { folder: created }
                    if created.key() == folder.key())
            });
            let Some(creation) = creation else {
                break;
            };
            if !matches!(self.disk.is_empty_folder(&path), Ok(true)) {
                break;
            }
            let removal = NewOperation {
                volume,
                action: Action::RemoveFolder { folder },
                decision: None,
                undoes: Some(creation.id),
            };
            let removal = self
                .store
                .extend_batch(batch, &[removal], Timestamp::now())?;
            self.perform_all(&removal, &mut Report::new(batch))?;
        }
        Ok(())
    }

    /// Where a disk is, if it is still there.
    fn root_of(&self, volume: VolumeId) -> Option<PathBuf> {
        self.volumes
            .root_of(volume)
            .filter(|root| matches!(self.disk.stamp(root), Ok(Some(_))))
            .map(Path::to_owned)
    }

    fn advance(&mut self, operation: &Operation, next: OperationState) -> Result<(), StoreError> {
        self.store.advance(operation.id, next, Timestamp::now())
    }

    /// Notes that a step has not been taken, and answers with the reason.
    fn fail(
        &mut self,
        operation: &Operation,
        reason: Blocked,
    ) -> Result<Result<(), Blocked>, StoreError> {
        self.store.fail(operation.id, reason, Timestamp::now())?;
        Ok(Err(reason))
    }
}

impl Report {
    fn new(batch: BatchId) -> Self {
        Self {
            batch,
            completed: Vec::new(),
            failed: Vec::new(),
            inventory: None,
        }
    }
}

fn purpose_of(operation: &Operation) -> Option<Purpose> {
    match operation.action {
        Action::Relocate { purpose, .. } => Some(purpose),
        Action::CreateFolder { .. } | Action::RemoveFolder { .. } => None,
    }
}

fn origin_of(operation: &Operation) -> Option<&RelativePath> {
    match &operation.action {
        Action::Relocate { from, .. } => Some(from),
        Action::CreateFolder { .. } | Action::RemoveFolder { .. } => None,
    }
}

/// The folders that something has left, or was going to and did not, from the
/// innermost to the outermost.
fn folders_left_behind(operations: &[Operation]) -> impl Iterator<Item = (VolumeId, RelativePath)> {
    let folders: BTreeMap<_, _> = operations
        .iter()
        .filter(|operation| {
            matches!(
                operation.state,
                OperationState::Undone | OperationState::Failed
            )
        })
        .filter_map(|operation| match &operation.action {
            Action::Relocate { to, .. } => Some((operation.volume, to.parent()?)),
            Action::CreateFolder { .. } | Action::RemoveFolder { .. } => None,
        })
        .map(|(volume, folder)| ((volume, folder.key()), folder))
        .collect();
    folders
        .into_iter()
        .rev()
        .map(|((volume, _), folder)| (volume, folder))
}

/// Follows something through later moves, its own and those of its folders.
fn where_it_is_now(place: &RelativePath, later: &[Operation]) -> RelativePath {
    later.iter().fold(place.clone(), |place, operation| {
        let carried = match &operation.action {
            Action::Relocate { from, to, .. } => place.carried(from, to),
            Action::CreateFolder { .. } | Action::RemoveFolder { .. } => None,
        };
        carried.unwrap_or(place)
    })
}
