//! The batch (RF-04, RF-49, RF-71, RF-75), the review folder (RF-72 to RF-74,
//! RF-90) and the history (RF-05, RF-113), as the window sees them.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use swipesort_domain::{
    BatchId, Blocked, Choice, Decision, DecisionId, ItemKind, Location, OperationId,
    OperationState, Timestamp, VolumeId,
};
use swipesort_ops::{MountedVolumes, Planner, ReviewBin, WindowsDisk, WindowsTrash, batch_label};
use swipesort_store::InReview;
use ts_rs::TS;

use crate::app::App;
use crate::error::AppError;
use crate::hints::Caution;
use crate::view::{Problem, millis, shown};
use crate::words::{Tongue, Word, csv_row};

/// What a decision is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ThingKind {
    /// A file.
    File,
    /// A folder.
    Folder,
    /// A project.
    Project,
    /// A link.
    Link,
}

impl From<ItemKind> for ThingKind {
    fn from(kind: ItemKind) -> Self {
        match kind {
            ItemKind::File => Self::File,
            ItemKind::Folder => Self::Folder,
            ItemKind::Project(_) => Self::Project,
            ItemKind::Link => Self::Link,
        }
    }
}

/// The four decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChoiceName {
    /// It stays.
    Keep,
    /// To review.
    Out,
    /// To another folder.
    Move,
    /// Next session.
    Later,
}

impl From<&Choice> for ChoiceName {
    fn from(choice: &Choice) -> Self {
        match choice {
            Choice::Keep => Self::Keep,
            Choice::SetAside => Self::Out,
            Choice::Move { .. } => Self::Move,
            Choice::Later => Self::Later,
        }
    }
}

/// A decision of the batch, in its summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BatchRow {
    /// Its number, to correct it.
    #[ts(type = "number")]
    pub decision: i64,
    /// Its name.
    pub name: String,
    /// Where it is.
    pub folder: String,
    /// What it is.
    pub kind: ThingKind,
    /// What was decided.
    pub choice: ChoiceName,
    /// Where it goes, if it moves.
    pub destination: Option<String>,
    /// What it takes.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Why it will not be done, if it will not.
    pub blocked: Option<Problem>,
    /// Why it deserves care (RF-75).
    pub cautions: Vec<Caution>,
}

/// The summary of the batch, before it is applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BatchSummary {
    /// Every decision.
    pub rows: Vec<BatchRow>,
    /// What would go to review.
    #[ts(type = "number")]
    pub out_bytes: u64,
    /// What would move.
    #[ts(type = "number")]
    pub moved_bytes: u64,
}

/// How a decision of the batch is corrected in its summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Revision {
    /// It stays.
    Keep,
    /// To review.
    Out,
    /// Next session.
    Later,
    /// Out of the batch: the card will come back.
    Withdraw,
}

/// What happened when the batch was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApplyOutcome {
    /// The batch, to undo it whole.
    #[ts(type = "number | null")]
    pub batch: Option<i64>,
    /// Things now in review.
    pub out: u32,
    /// What they take.
    #[ts(type = "number")]
    pub out_bytes: u64,
    /// Things moved.
    pub moved: u32,
    /// What could not be done (RF-49).
    pub failed: Vec<FailedRow>,
    /// Why the inventory of the review folder could not be written, if it could not.
    pub inventory: Option<Problem>,
}

/// Something that could not be done, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FailedRow {
    /// Its name.
    pub name: String,
    /// Where it is.
    pub folder: String,
    /// What was decided.
    pub choice: ChoiceName,
    /// Why it could not be done.
    pub reason: Problem,
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) blocked: Option<Blocked>,
}

/// What the review folders hold, in short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewTotals {
    /// Things in review.
    pub items: u32,
    /// What they take. That space is not free yet (RF-74).
    #[ts(type = "number")]
    pub bytes: u64,
    /// What has really been freed: what left review (RF-90).
    #[ts(type = "number")]
    pub freed: u64,
    /// When the oldest went in.
    #[ts(type = "number | null")]
    pub oldest: Option<i64>,
    /// Whether it is time to remind the user (RF-73).
    pub remind: bool,
}

/// Something in review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewItem {
    /// Its number, to take it out.
    #[ts(type = "number")]
    pub id: i64,
    /// Its name.
    pub name: String,
    /// Where it was.
    pub from: String,
    /// Where it is now.
    pub path: String,
    /// The batch it went with.
    pub batch: String,
    /// What it is.
    pub kind: ThingKind,
    /// What it takes.
    #[ts(type = "number")]
    pub bytes: u64,
    /// How many files.
    #[ts(type = "number")]
    pub files: u64,
}

/// The review screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewView {
    /// Everything in review.
    pub items: Vec<ReviewItem>,
    /// The totals.
    pub totals: ReviewTotals,
}

/// What happened when things were taken out of review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmptyOutcome {
    /// In the Recycle Bin.
    pub recycled: u32,
    /// Gone for good, as confirmed.
    pub deleted: u32,
    /// Waiting for a second yes: they would be deleted for good.
    pub would_be_deleted: Vec<ReviewItem>,
    /// What stays, and why.
    pub failed: Vec<(ReviewItem, Problem)>,
    /// The review folder now.
    pub review: ReviewView,
}

/// How a decision ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Status {
    /// Waiting in the batch.
    Pending,
    /// Done.
    Applied,
    /// It could not be done.
    Failed,
    /// It was put back.
    Undone,
    /// This entry takes back an earlier decision.
    Withdrawal,
    /// It left review for the Recycle Bin.
    Trashed,
    /// It needs no step: it stays, or waits.
    NothingToDo,
}

/// A decision of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryRow {
    /// Its number, to undo it.
    #[ts(type = "number")]
    pub id: i64,
    /// When.
    #[ts(type = "number")]
    pub at: i64,
    /// Its name.
    pub name: String,
    /// Where it was.
    pub folder: String,
    /// What was decided.
    pub choice: ChoiceName,
    /// Where it went, if it moved.
    pub destination: Option<String>,
    /// How it ended.
    pub status: Status,
    /// Why it failed.
    pub reason: Option<Problem>,
    /// Its batch, to undo it whole.
    #[ts(type = "number | null")]
    pub batch: Option<i64>,
    /// Whether it can still be undone.
    pub can_undo: bool,
}

/// What happened when something was undone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UndoOutcome {
    /// Steps taken back.
    pub done: u32,
    /// Why some could not be.
    pub failed: Vec<Problem>,
}

/// Days after which the review folder is remembered (RF-73).
const REMIND_DAYS: i64 = 30;

impl App {
    /// The summary of the batch, with what the engine would refuse and why.
    pub fn summary(&mut self) -> Result<BatchSummary, AppError> {
        let batch = self.batch()?;
        let blocked = self.plan(&batch)?.rejected;
        let mut summary = BatchSummary {
            rows: Vec::new(),
            out_bytes: 0,
            moved_bytes: 0,
        };
        for decision in &batch {
            let reason = blocked
                .iter()
                .find(|rejection| rejection.decision == decision.id)
                .map(|rejection| rejection.reason);
            if reason.is_none() {
                match decision.choice {
                    Choice::SetAside => summary.out_bytes += decision.snapshot.bytes,
                    Choice::Move { .. } => summary.moved_bytes += decision.snapshot.bytes,
                    Choice::Keep | Choice::Later => {}
                }
            }
            summary.rows.push(self.row_of(decision, reason));
        }
        Ok(summary)
    }

    fn row_of(&self, decision: &Decision, reason: Option<Blocked>) -> BatchRow {
        let (name, folder) = name_and_folder(&decision.source, &self.disks.mounted);
        let snapshot = &decision.snapshot;
        let mut cautions = Vec::new();
        if matches!(decision.choice, Choice::SetAside) {
            let big = snapshot.kind != ItemKind::File
                && (snapshot.bytes > 5 * 1024 * 1024 * 1024 || snapshot.files > 1000);
            if big {
                cautions.push(Caution::Big {
                    bytes: snapshot.bytes,
                    files: snapshot.files,
                });
            }
            match snapshot.kind {
                ItemKind::Project(
                    swipesort_domain::ProjectKind::Reaper | swipesort_domain::ProjectKind::Music,
                ) => {
                    cautions.push(Caution::MusicProject);
                }
                ItemKind::Project(
                    swipesort_domain::ProjectKind::Git | swipesort_domain::ProjectKind::GitWorktree,
                ) => {
                    cautions.push(Caution::Repository);
                }
                _ => {}
            }
        }
        BatchRow {
            decision: decision.id.0,
            name,
            folder,
            kind: ThingKind::from(snapshot.kind),
            choice: ChoiceName::from(&decision.choice),
            destination: destination_of(decision, &self.disks.mounted),
            bytes: snapshot.bytes,
            blocked: reason.map(Problem::from),
            cautions,
        }
    }

    /// The plan of a batch. It needs every decision to keep something, so that a
    /// folder does not take away what the user wanted to keep.
    fn plan(&self, batch: &[Decision]) -> Result<swipesort_ops::Plan, AppError> {
        let mut decisions = batch.to_vec();
        let ids: HashSet<DecisionId> = batch.iter().map(|decision| decision.id).collect();
        for (decision, _) in self.store.latest_decisions()? {
            if decision.choice == Choice::Keep && !ids.contains(&decision.id) {
                decisions.push(decision);
            }
        }
        let planner = Planner::new(self.disks.zones.clone(), &self.disks.mounted)?;
        Ok(planner.plan(&decisions, &batch_label(Timestamp::now())))
    }

    /// Corrects a decision of the batch from its summary.
    pub fn revise(&mut self, decision: i64, revision: Revision) -> Result<BatchSummary, AppError> {
        let id = DecisionId(decision);
        let found = self
            .batch()?
            .into_iter()
            .find(|pending| pending.id == id)
            .ok_or(AppError::UnknownCard)?;
        let now = Timestamp::now();
        self.store.withdraw_decision(id, now)?;
        self.unapplied.retain(|kept| *kept != id);
        if let Some(session) = &mut self.session {
            session.forget_taken();
        }
        let choice = match revision {
            Revision::Keep => Some(Choice::Keep),
            Revision::Out => Some(Choice::SetAside),
            Revision::Later => Some(Choice::Later),
            Revision::Withdraw => None,
        };
        if let Some(choice) = choice {
            let new = self
                .store
                .record_decision(&found.source, &found.snapshot, &choice, now)?;
            if matches!(choice, Choice::Keep | Choice::Later) {
                self.unapplied.push(new);
            }
        }
        self.summary()
    }

    /// Carries out the batch that the user confirmed in its summary. What could
    /// not be done is taken back, so that its card comes back another day.
    pub fn apply(&mut self) -> Result<ApplyOutcome, AppError> {
        let batch = self.batch()?;
        if batch.is_empty() {
            return Err(AppError::EmptyBatch);
        }
        let plan = self.plan(&batch)?;
        let mut failed: Vec<(DecisionId, Blocked)> = plan
            .rejected
            .iter()
            .filter(|rejection| {
                batch
                    .iter()
                    .any(|decision| decision.id == rejection.decision)
            })
            .map(|rejection| (rejection.decision, rejection.reason))
            .collect();
        let mut outcome = ApplyOutcome {
            batch: None,
            out: 0,
            out_bytes: 0,
            moved: 0,
            failed: Vec::new(),
            inventory: None,
        };
        if !plan.operations.is_empty() {
            let report = self.engine().apply(&plan)?;
            outcome.batch = Some(report.batch.0);
            outcome.inventory = report.inventory.map(Problem::from);
            for (operation, reason) in &report.failed {
                if let Some(decision) = self.store.operation(*operation)?.decision {
                    failed.push((decision, *reason));
                }
            }
            for operation in &report.completed {
                let Some(decision) = self.store.operation(*operation)?.decision else {
                    continue;
                };
                let Some(found) = batch.iter().find(|pending| pending.id == decision) else {
                    continue;
                };
                match found.choice {
                    Choice::SetAside => {
                        outcome.out += 1;
                        outcome.out_bytes += found.snapshot.bytes;
                    }
                    Choice::Move { .. } => outcome.moved += 1,
                    Choice::Keep | Choice::Later => {}
                }
            }
        }
        let now = Timestamp::now();
        for (decision, reason) in &failed {
            self.store.withdraw_decision(*decision, now)?;
            if let Some(found) = batch.iter().find(|pending| pending.id == *decision) {
                let (name, folder) = name_and_folder(&found.source, &self.disks.mounted);
                outcome.failed.push(FailedRow {
                    name,
                    folder,
                    choice: ChoiceName::from(&found.choice),
                    reason: Problem::from(*reason),
                    blocked: Some(*reason),
                });
            }
        }
        self.unapplied.clear();
        if let Some(session) = &mut self.session {
            session.forget_taken();
        }
        self.last_failed.clone_from(&outcome.failed);
        Ok(outcome)
    }

    /// The list of what could not be done in the last batch, to save as a file.
    pub fn failed_report(&self, spanish: bool) -> String {
        let tongue = Tongue::of(spanish);
        let mut text = format!("{}\r\n\r\n", tongue.word(Word::CouldNotMove));
        for row in &self.last_failed {
            let reason = row
                .blocked
                .map(|reason| tongue.reason(reason))
                .unwrap_or_default();
            let advice = row
                .blocked
                .map(|reason| tongue.advice(reason))
                .unwrap_or_default();
            let _ = write!(
                text,
                "{}\r\n  {}\r\n  {}: {reason}\r\n  {}: {advice}\r\n\r\n",
                row.name,
                row.folder,
                tongue.word(Word::Reason),
                tongue.word(Word::WhatToDo),
            );
        }
        text
    }

    /// What the review folders hold, in short.
    pub(crate) fn review_totals(&self) -> Result<ReviewTotals, AppError> {
        let in_review = self.store.in_review()?;
        let oldest = self.store.oldest_in_review()?;
        let now = Timestamp::now();
        let remind = oldest.is_some_and(|oldest| {
            (now.as_micros() - oldest.as_micros()) / (24 * 60 * 60 * 1_000_000) >= REMIND_DAYS
        });
        Ok(ReviewTotals {
            items: u32::try_from(in_review.len()).unwrap_or(u32::MAX),
            bytes: in_review.iter().map(|entry| entry.bytes).sum(),
            freed: self.store.freed_bytes()?,
            oldest: oldest.map(millis),
            remind,
        })
    }

    /// The review screen.
    pub fn review(&self) -> Result<ReviewView, AppError> {
        let items = self
            .store
            .in_review()?
            .iter()
            .filter_map(|entry| review_item(entry, &self.disks.mounted))
            .collect();
        Ok(ReviewView {
            items,
            totals: self.review_totals()?,
        })
    }

    /// Sends things from review to the Recycle Bin, after the user saw them
    /// listed and confirmed (RF-71, RF-72). `for_good` is the second yes, for
    /// what the Recycle Bin cannot take.
    pub fn empty_review(&mut self, ids: &[i64], for_good: bool) -> Result<EmptyOutcome, AppError> {
        let before = self.store.in_review()?;
        let chosen: Vec<OperationId> = ids.iter().map(|id| OperationId(*id)).collect();
        let emptied = ReviewBin::new(
            WindowsDisk,
            WindowsTrash,
            &mut self.store,
            &self.disks.mounted,
        )
        .take_out(&chosen, for_good)?;
        let item_of = |id: &OperationId| {
            before
                .iter()
                .find(|entry| entry.operation.id == *id)
                .and_then(|entry| review_item(entry, &self.disks.mounted))
        };
        Ok(EmptyOutcome {
            recycled: u32::try_from(emptied.recycled.len()).unwrap_or(u32::MAX),
            deleted: u32::try_from(emptied.deleted.len()).unwrap_or(u32::MAX),
            would_be_deleted: emptied
                .would_be_deleted
                .iter()
                .filter_map(item_of)
                .collect(),
            failed: emptied
                .failed
                .iter()
                .filter_map(|(id, reason)| Some((item_of(id)?, Problem::from(*reason))))
                .collect(),
            review: self.review()?,
        })
    }

    /// The history, the newest first.
    pub fn history(&self, limit: u32) -> Result<Vec<HistoryRow>, AppError> {
        let entries = self.store.history(Some(limit))?;
        let mut latest = HashSet::new();
        let mut rows = Vec::new();
        for entry in entries {
            let source = &entry.decision.source;
            let first = latest.insert((source.volume, source.path.key()));
            let status = status_of(&entry);
            let (name, folder) = name_and_folder(source, &self.disks.mounted);
            let can_undo = first
                && !entry.withdraws
                && matches!(
                    status,
                    Status::Pending | Status::Applied | Status::NothingToDo
                );
            rows.push(HistoryRow {
                id: entry.decision.id.0,
                at: millis(entry.decision.decided_at),
                name,
                folder,
                choice: ChoiceName::from(&entry.decision.choice),
                destination: destination_of(&entry.decision, &self.disks.mounted),
                status,
                reason: entry.failure.map(Problem::from),
                batch: entry.batch.map(|batch| batch.0),
                can_undo,
            });
        }
        Ok(rows)
    }

    /// Undoes a decision of the history (RF-05): it leaves the batch if it was
    /// waiting, or what it moved is put back.
    pub fn undo_decision(&mut self, id: i64) -> Result<UndoOutcome, AppError> {
        let id = DecisionId(id);
        let mut outcome = UndoOutcome {
            done: 0,
            failed: Vec::new(),
        };
        if self.store.operation_for(id)?.is_some() {
            if let Some(report) = self.engine().undo_decision(id)? {
                outcome.done = u32::try_from(report.completed.len()).unwrap_or(u32::MAX);
                outcome.failed = report
                    .failed
                    .iter()
                    .map(|(_, reason)| Problem::from(*reason))
                    .collect();
            }
        } else if self.store.decision(id)?.is_some() {
            self.store.withdraw_decision(id, Timestamp::now())?;
            self.unapplied.retain(|kept| *kept != id);
            outcome.done = 1;
        }
        if let Some(session) = &mut self.session {
            session.forget_taken();
        }
        Ok(outcome)
    }

    /// Puts back everything a batch moved.
    pub fn undo_batch(&mut self, batch: i64) -> Result<UndoOutcome, AppError> {
        let report = self.engine().undo_batch(BatchId(batch))?;
        self.interrupted.retain(|cut| cut.batch != BatchId(batch));
        Ok(UndoOutcome {
            done: u32::try_from(report.completed.len()).unwrap_or(u32::MAX),
            failed: report
                .failed
                .iter()
                .map(|(_, reason)| Problem::from(*reason))
                .collect(),
        })
    }

    /// Takes the steps of a batch that a cut left waiting.
    pub fn finish_batch(&mut self, batch: i64) -> Result<UndoOutcome, AppError> {
        let report = self.engine().resume(BatchId(batch))?;
        self.interrupted.retain(|cut| cut.batch != BatchId(batch));
        Ok(UndoOutcome {
            done: u32::try_from(report.completed.len()).unwrap_or(u32::MAX),
            failed: report
                .failed
                .iter()
                .map(|(_, reason)| Problem::from(*reason))
                .collect(),
        })
    }

    /// The whole history as CSV, in the user's language (RF-113).
    pub fn history_csv(&self, spanish: bool) -> Result<String, AppError> {
        let tongue = Tongue::of(spanish);
        let separator = tongue.separator();
        // The mark lets Excel know the text is UTF-8.
        let mut text = String::from('\u{FEFF}');
        text.push_str(&csv_row(
            &[
                tongue.word(Word::Date),
                tongue.word(Word::Decision),
                tongue.word(Word::Source),
                tongue.word(Word::Destination),
                tongue.word(Word::Result),
                tongue.word(Word::Reason),
            ],
            separator,
        ));
        for entry in self.store.history(None)? {
            let decision = &entry.decision;
            let at = chrono::DateTime::from_timestamp_micros(decision.decided_at.as_micros())
                .map(|at| {
                    at.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string()
                })
                .unwrap_or_default();
            let choice = match ChoiceName::from(&decision.choice) {
                ChoiceName::Keep => Word::Keep,
                ChoiceName::Out => Word::Out,
                ChoiceName::Move => Word::Move,
                ChoiceName::Later => Word::Later,
            };
            let result = match status_of(&entry) {
                Status::Pending => Word::Pending,
                Status::Applied => Word::Applied,
                Status::Failed => Word::Failed,
                Status::Undone => Word::Undone,
                Status::Withdrawal => Word::Withdrawn,
                Status::Trashed => Word::Trashed,
                Status::NothingToDo => Word::NothingToDo,
            };
            let source = full_path(&decision.source, &self.disks.mounted);
            let destination = destination_of(decision, &self.disks.mounted).unwrap_or_default();
            let reason = entry
                .failure
                .map(|reason| tongue.reason(reason))
                .unwrap_or_default();
            text.push_str(&csv_row(
                &[
                    &at,
                    tongue.word(choice),
                    &source,
                    &destination,
                    tongue.word(result),
                    &reason,
                ],
                separator,
            ));
        }
        Ok(text)
    }
}

fn status_of(entry: &swipesort_store::Entry) -> Status {
    if entry.withdraws {
        return Status::Withdrawal;
    }
    if entry.trashed {
        return Status::Trashed;
    }
    match entry.state {
        None if matches!(entry.decision.choice, Choice::Keep | Choice::Later) => {
            Status::NothingToDo
        }
        None | Some(OperationState::Planned | OperationState::Started | OperationState::Done) => {
            Status::Pending
        }
        Some(OperationState::Verified) => Status::Applied,
        Some(OperationState::Failed) => Status::Failed,
        Some(OperationState::Undone) => Status::Undone,
    }
}

fn review_item(entry: &InReview, volumes: &MountedVolumes) -> Option<ReviewItem> {
    let swipesort_domain::Action::Relocate { from, to, .. } = &entry.operation.action else {
        return None;
    };
    let volume = entry.operation.volume;
    let place = |path: &swipesort_domain::RelativePath| Location {
        volume,
        path: path.clone(),
    };
    let (name, folder) = name_and_folder(&place(from), volumes);
    Some(ReviewItem {
        id: entry.operation.id.0,
        name,
        from: folder,
        path: full_path(&place(to), volumes),
        batch: entry.batch_label.clone(),
        kind: ThingKind::from(entry.kind),
        bytes: entry.bytes,
        files: entry.files,
    })
}

/// The name of a place and the folder that holds it, as the user writes them.
fn name_and_folder(place: &Location, volumes: &MountedVolumes) -> (String, String) {
    let full = full_path(place, volumes);
    let path = Path::new(&full);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = path
        .parent()
        .map(|folder| folder.display().to_string())
        .unwrap_or_default();
    (name, folder)
}

/// The whole path, if its disk is connected; else the path on the disk.
fn full_path(place: &Location, volumes: &MountedVolumes) -> String {
    volumes.root_of(place.volume).map_or_else(
        || disk_path(place.volume, place.path.as_path()),
        |root| shown(&place.path.under(root)),
    )
}

fn disk_path(volume: VolumeId, path: &Path) -> String {
    format!("[{:08X}]\\{}", volume.0, path.display())
}

fn destination_of(decision: &Decision, volumes: &MountedVolumes) -> Option<String> {
    match &decision.choice {
        Choice::Move { to } => Some(full_path(
            &Location {
                volume: decision.source.volume,
                path: to.clone(),
            },
            volumes,
        )),
        _ => None,
    }
}
