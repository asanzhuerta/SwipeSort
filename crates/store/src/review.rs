use rusqlite::{OptionalExtension, Row};
use swipesort_domain::{
    BatchId, Blocked, Decision, ItemKind, Operation, OperationId, OperationState, Timestamp,
};

use crate::decisions::{WITHDRAWN, read_decision};
use crate::journal::read_operation;
use crate::sql::{Moment, Named};
use crate::{Store, StoreError};

/// Something that was set aside and is still in the review folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InReview {
    /// The step that took it there. Its target is where it is now.
    pub operation: Operation,
    /// What it is.
    pub kind: ItemKind,
    /// How much it takes, with all it holds.
    pub bytes: u64,
    /// How many files it holds; one if it is a file.
    pub files: u64,
    /// The name of its batch, which is also its folder in review.
    pub batch_label: String,
}

/// A decision of the history and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The decision. If it was taken back, the choice is the one it took back.
    pub decision: Decision,
    /// Whether this entry takes back an earlier decision about the same thing.
    pub withdraws: bool,
    /// The state of the last step that carried it out, if there was one.
    pub state: Option<OperationState>,
    /// Why that step failed.
    pub failure: Option<Blocked>,
    /// The batch of that step.
    pub batch: Option<BatchId>,
    /// Whether it left the review folder, so it can no longer be undone.
    pub trashed: bool,
}

impl Store {
    /// What is in the review folders of every disk, in the order it went in.
    pub fn in_review(&self) -> Result<Vec<InReview>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT operations.*,
                    decisions.kind  AS item_kind,
                    decisions.bytes AS total_bytes,
                    decisions.files AS total_files,
                    batches.label   AS batch_label
             FROM operations
             JOIN batches ON batches.id = operations.batch
             JOIN decisions ON decisions.id = operations.decision
             WHERE operations.action = 'set_aside' AND operations.state = 'verified'
               AND NOT EXISTS (SELECT 1 FROM trashed WHERE trashed.operation = operations.id)
             ORDER BY operations.id",
        )?;
        let entries = query.query_map([], |row| {
            let Named(kind) = row.get("item_kind")?;
            Ok(InReview {
                operation: read_operation(row)?,
                kind,
                bytes: row.get::<_, i64>("total_bytes")?.cast_unsigned(),
                files: row.get::<_, i64>("total_files")?.cast_unsigned(),
                batch_label: row.get("batch_label")?,
            })
        })?;
        Ok(entries.collect::<Result<_, _>>()?)
    }

    /// Notes that what an operation set aside has left the review folder.
    pub fn record_trashed(
        &mut self,
        operation: OperationId,
        permanent: bool,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO trashed (operation, trashed_at, permanent) VALUES (?1, ?2, ?3)",
            (operation.0, Moment(at), i64::from(permanent)),
        )?;
        Ok(())
    }

    /// How much space has really been freed: what left the review folders.
    pub fn freed_bytes(&self) -> Result<u64, StoreError> {
        let total: i64 = self.connection.query_row(
            "SELECT coalesce(sum(decisions.bytes), 0)
             FROM trashed
             JOIN operations ON operations.id = trashed.operation
             JOIN decisions ON decisions.id = operations.decision",
            [],
            |row| row.get(0),
        )?;
        Ok(total.cast_unsigned())
    }

    /// When the oldest thing still in review went in, if there is anything.
    pub fn oldest_in_review(&self) -> Result<Option<Timestamp>, StoreError> {
        let oldest: Option<Moment> = self
            .connection
            .query_row(
                "SELECT min(updated_at) FROM operations
                 WHERE action = 'set_aside' AND state = 'verified'
                   AND NOT EXISTS (SELECT 1 FROM trashed WHERE trashed.operation = operations.id)",
                [],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(oldest.map(|Moment(at)| at))
    }

    /// Every decision, the newest first, with how it ended. `limit` keeps the
    /// screen quick; the export asks for all of them.
    pub fn history(&self, limit: Option<u32>) -> Result<Vec<Entry>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT decisions.*,
                    previous.choice      AS previous_choice,
                    previous.destination AS previous_destination,
                    step.state           AS step_state,
                    step.failure         AS step_failure,
                    step.batch           AS step_batch,
                    EXISTS (SELECT 1 FROM trashed WHERE trashed.operation = step.id) AS was_trashed
             FROM decisions
             LEFT JOIN decisions AS previous ON previous.id = (
                 SELECT max(earlier.id) FROM decisions AS earlier
                 WHERE earlier.volume = decisions.volume AND earlier.source = decisions.source
                   AND earlier.id < decisions.id AND earlier.choice <> ?1)
             LEFT JOIN operations AS step ON step.id = (
                 SELECT max(operations.id) FROM operations
                 WHERE operations.decision = decisions.id)
             ORDER BY decisions.id DESC
             LIMIT ?2",
        )?;
        let limit = limit.map_or(-1, i64::from);
        let entries = query.query_map((WITHDRAWN, limit), read_entry)?;
        Ok(entries.collect::<Result<_, _>>()?)
    }
}

fn read_entry(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let choice: String = row.get("choice")?;
    let withdraws = choice == WITHDRAWN;
    let mut decision = read_decision(row)?;
    if withdraws {
        // The entry repeats the item; what it takes back is the choice before it.
        let previous: Option<String> = row.get("previous_choice")?;
        let destination = row.get("previous_destination")?;
        decision.choice = crate::decisions::read_choice(previous.as_deref(), destination);
    }
    let state: Option<Named<OperationState>> = row.get("step_state")?;
    let failure: Option<Named<Blocked>> = row.get("step_failure")?;
    Ok(Entry {
        decision,
        withdraws,
        state: state.map(|Named(state)| state),
        failure: failure.map(|Named(failure)| failure),
        batch: row.get::<_, Option<i64>>("step_batch")?.map(BatchId),
        trashed: row.get("was_trashed")?,
    })
}
