use rusqlite::{
    Connection, OptionalExtension, Row, Transaction, TransactionBehavior, named_params,
};
use swipesort_domain::{
    Action, BatchId, Blocked, DecisionId, EntryKind, Operation, OperationId, OperationState,
    Purpose, Stamp, Timestamp, VolumeId,
};

use crate::sql::{Moment, Named, SqlPath, StoredPath};
use crate::{Store, StoreError};

/// A group of operations applied together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// Its number.
    pub id: BatchId,
    /// Its name, which is also that of its folder in review.
    pub label: String,
    /// When the user confirmed it.
    pub created_at: Timestamp,
}

/// An operation that is not in the journal yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOperation {
    /// The disk it changes.
    pub volume: VolumeId,
    /// What it does.
    pub action: Action,
    /// The decision it carries out, if it comes from one.
    pub decision: Option<DecisionId>,
    /// The operation it reverses, if it is an undo.
    pub undoes: Option<OperationId>,
}

impl Store {
    /// Writes a whole batch, or nothing. The disk has not been touched yet.
    pub fn create_batch(
        &mut self,
        label: &str,
        operations: &[NewOperation],
        at: Timestamp,
    ) -> Result<BatchId, StoreError> {
        let transaction = self.writing()?;
        transaction.execute(
            "INSERT INTO batches (label, created_at) VALUES (?1, ?2)",
            (label, Moment(at)),
        )?;
        let batch = BatchId(transaction.last_insert_rowid());
        for operation in operations {
            insert(&transaction, batch, operation, at)?;
        }
        transaction.commit()?;
        Ok(batch)
    }

    /// Adds operations to a batch, or none of them, and opens it again if it was
    /// closed. Returns them as they are in the journal.
    pub fn extend_batch(
        &mut self,
        batch: BatchId,
        operations: &[NewOperation],
        at: Timestamp,
    ) -> Result<Vec<Operation>, StoreError> {
        let transaction = self.writing()?;
        let found = transaction.execute(
            "UPDATE batches SET closed_at = NULL WHERE id = ?1",
            [batch.0],
        )?;
        if found == 0 {
            return Err(StoreError::UnknownBatch(batch));
        }
        let ids = operations
            .iter()
            .map(|operation| insert(&transaction, batch, operation, at))
            .collect::<Result<Vec<_>, _>>()?;
        transaction.commit()?;
        ids.into_iter().map(|id| self.operation(id)).collect()
    }

    /// Notes that there is nothing left to do or to check in a batch.
    pub fn close_batch(&mut self, batch: BatchId, at: Timestamp) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE batches SET closed_at = ?2 WHERE id = ?1",
            (batch.0, Moment(at)),
        )?;
        Ok(())
    }

    /// A batch by its number.
    pub fn batch(&self, id: BatchId) -> Result<Batch, StoreError> {
        self.connection
            .query_row("SELECT * FROM batches WHERE id = ?1", [id.0], read_batch)
            .optional()?
            .ok_or(StoreError::UnknownBatch(id))
    }

    /// The batches that were cut before finishing, oldest first.
    pub fn open_batches(&self) -> Result<Vec<Batch>, StoreError> {
        let mut query = self
            .connection
            .prepare("SELECT * FROM batches WHERE closed_at IS NULL ORDER BY id")?;
        let batches = query.query_map([], read_batch)?;
        Ok(batches.collect::<Result<_, _>>()?)
    }

    /// The operations of a batch, in the order they are carried out.
    pub fn operations(&self, batch: BatchId) -> Result<Vec<Operation>, StoreError> {
        self.select_operations("batch = ?1", [batch.0])
    }

    /// The operations of a batch that are in a state, in order.
    pub fn operations_in(
        &self,
        batch: BatchId,
        state: OperationState,
    ) -> Result<Vec<Operation>, StoreError> {
        self.select_operations("batch = ?1 AND state = ?2", (batch.0, state.as_str()))
    }

    /// An operation by its number.
    pub fn operation(&self, id: OperationId) -> Result<Operation, StoreError> {
        self.select_operations("id = ?1", [id.0])?
            .pop()
            .ok_or(StoreError::UnknownOperation(id))
    }

    /// The operation that applied a decision, if its effect is still in force.
    pub fn operation_for(&self, decision: DecisionId) -> Result<Option<Operation>, StoreError> {
        Ok(self
            .select_operations("decision = ?1 AND state = 'verified'", [decision.0])?
            .pop())
    }

    /// What has changed place in a disk after an operation and is still there.
    pub fn relocations_after(&self, operation: &Operation) -> Result<Vec<Operation>, StoreError> {
        self.select_operations(
            "id > ?1 AND volume = ?2 AND source IS NOT NULL AND state = 'verified'",
            (operation.id.0, operation.volume.0),
        )
    }

    /// The folders of a disk that SwipeSort created and has not removed.
    pub fn created_folders(&self, volume: VolumeId) -> Result<Vec<Operation>, StoreError> {
        self.select_operations(
            "volume = ?1 AND action = 'create_folder' AND state = 'verified'",
            [volume.0],
        )
    }

    /// Moves an operation one step forward in the journal.
    pub fn advance(
        &mut self,
        id: OperationId,
        next: OperationState,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let transaction = self.writing()?;
        step(&transaction, id, next, None, at)?;
        transaction.commit()?;
        Ok(())
    }

    /// Notes that an operation did not happen, and why.
    pub fn fail(
        &mut self,
        id: OperationId,
        reason: Blocked,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let transaction = self.writing()?;
        step(&transaction, id, OperationState::Failed, Some(reason), at)?;
        transaction.commit()?;
        Ok(())
    }

    /// Notes that the result has been checked. If the operation reversed another,
    /// that one becomes undone at the same time.
    pub fn verify(&mut self, operation: &Operation, at: Timestamp) -> Result<(), StoreError> {
        let transaction = self.writing()?;
        step(
            &transaction,
            operation.id,
            OperationState::Verified,
            None,
            at,
        )?;
        if let Some(original) = operation.undoes {
            step(&transaction, original, OperationState::Undone, None, at)?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn writing(&mut self) -> Result<Transaction<'_>, StoreError> {
        Ok(self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }

    fn select_operations(
        &self,
        condition: &str,
        parameters: impl rusqlite::Params,
    ) -> Result<Vec<Operation>, StoreError> {
        let mut query = self.connection.prepare(&format!(
            "SELECT * FROM operations WHERE {condition} ORDER BY id"
        ))?;
        let operations = query.query_map(parameters, read_operation)?;
        Ok(operations.collect::<Result<_, _>>()?)
    }
}

fn insert(
    connection: &Connection,
    batch: BatchId,
    operation: &NewOperation,
    at: Timestamp,
) -> rusqlite::Result<OperationId> {
    let (action, target, relocation) = match &operation.action {
        Action::CreateFolder { folder } => ("create_folder", folder, None),
        Action::RemoveFolder { folder } => ("remove_folder", folder, None),
        Action::Relocate {
            from,
            to,
            purpose,
            stamp,
        } => (purpose.as_str(), to, Some((from, stamp))),
    };
    let stamp = relocation.map(|(_, stamp)| stamp);
    connection.execute(
        "INSERT INTO operations
            (batch, decision, undoes, volume, action, target, source,
             entry_kind, bytes, modified, created, state, updated_at)
         VALUES
            (:batch, :decision, :undoes, :volume, :action, :target, :source,
             :entry_kind, :bytes, :modified, :created, :state, :at)",
        named_params! {
            ":batch": batch.0,
            ":decision": operation.decision.map(|id| id.0),
            ":undoes": operation.undoes.map(|id| id.0),
            ":volume": operation.volume.0,
            ":action": action,
            ":target": SqlPath(target),
            ":source": relocation.map(|(from, _)| SqlPath(from)),
            ":entry_kind": stamp.map(|stamp| stamp.kind.as_str()),
            ":bytes": stamp.map(|stamp| stamp.bytes.cast_signed()),
            ":modified": stamp.map(|stamp| Moment(stamp.modified)),
            ":created": stamp.map(|stamp| Moment(stamp.created)),
            ":state": OperationState::Planned.as_str(),
            ":at": Moment(at),
        },
    )?;
    Ok(OperationId(connection.last_insert_rowid()))
}

fn step(
    connection: &Connection,
    id: OperationId,
    next: OperationState,
    failure: Option<Blocked>,
    at: Timestamp,
) -> Result<(), StoreError> {
    let current = connection
        .query_row(
            "SELECT state FROM operations WHERE id = ?1",
            [id.0],
            |row| row.get::<_, Named<OperationState>>(0),
        )
        .optional()?
        .ok_or(StoreError::UnknownOperation(id))?
        .0;
    if !current.can_become(next) {
        return Err(StoreError::Transition {
            id,
            from: current,
            to: next,
        });
    }
    connection.execute(
        "UPDATE operations SET state = ?2, failure = ?3, updated_at = ?4 WHERE id = ?1",
        (
            id.0,
            next.as_str(),
            failure.map(|reason| reason.to_string()),
            Moment(at),
        ),
    )?;
    Ok(())
}

fn read_batch(row: &Row<'_>) -> rusqlite::Result<Batch> {
    Ok(Batch {
        id: BatchId(row.get("id")?),
        label: row.get("label")?,
        created_at: row.get::<_, Moment>("created_at")?.0,
    })
}

pub(crate) fn read_operation(row: &Row<'_>) -> rusqlite::Result<Operation> {
    let failure: Option<Named<Blocked>> = row.get("failure")?;
    Ok(Operation {
        id: OperationId(row.get("id")?),
        batch: BatchId(row.get("batch")?),
        volume: VolumeId(row.get("volume")?),
        action: read_action(row)?,
        state: row.get::<_, Named<OperationState>>("state")?.0,
        failure: failure.map(|Named(reason)| reason),
        decision: row.get::<_, Option<i64>>("decision")?.map(DecisionId),
        undoes: row.get::<_, Option<i64>>("undoes")?.map(OperationId),
    })
}

fn read_action(row: &Row<'_>) -> rusqlite::Result<Action> {
    let StoredPath(target) = row.get("target")?;
    let action: String = row.get("action")?;
    Ok(match action.as_str() {
        "create_folder" => Action::CreateFolder { folder: target },
        "remove_folder" => Action::RemoveFolder { folder: target },
        _ => Action::Relocate {
            from: row.get::<_, StoredPath>("source")?.0,
            to: target,
            purpose: row.get::<_, Named<Purpose>>("action")?.0,
            stamp: Stamp {
                kind: row.get::<_, Named<EntryKind>>("entry_kind")?.0,
                bytes: row.get::<_, i64>("bytes")?.cast_unsigned(),
                modified: row.get::<_, Moment>("modified")?.0,
                created: row.get::<_, Moment>("created")?.0,
            },
        },
    })
}
