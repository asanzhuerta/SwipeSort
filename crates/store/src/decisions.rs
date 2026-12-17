use rusqlite::{OptionalExtension, Row, named_params};
use swipesort_domain::{
    Choice, Decision, DecisionId, EntryKind, ItemKind, Location, OperationState, Snapshot, Stamp,
    Timestamp, VolumeId,
};

use crate::sql::{Moment, Named, SqlPath, StoredPath};
use crate::{Store, StoreError};

pub(crate) const WITHDRAWN: &str = "withdrawn";

impl Store {
    /// Adds a decision to the history (RF-06). If there was another about the same
    /// thing, this one takes its place, but both remain.
    pub fn record_decision(
        &mut self,
        source: &Location,
        snapshot: &Snapshot,
        choice: &Choice,
        at: Timestamp,
    ) -> Result<DecisionId, StoreError> {
        let (choice, destination) = match choice {
            Choice::Keep => ("keep", None),
            Choice::SetAside => ("set_aside", None),
            Choice::Later => ("later", None),
            Choice::Move { to } => ("move", Some(SqlPath(to))),
        };
        self.connection.execute(
            "INSERT INTO decisions
                (decided_at, volume, source, kind, files, bytes, modified, created, choice, destination)
             VALUES
                (:at, :volume, :source, :kind, :files, :bytes, :modified, :created, :choice, :destination)",
            named_params! {
                ":at": Moment(at),
                ":volume": source.volume.0,
                ":source": SqlPath(&source.path),
                ":kind": snapshot.kind.as_str(),
                ":files": snapshot.files.cast_signed(),
                ":bytes": snapshot.bytes.cast_signed(),
                ":modified": Moment(snapshot.stamp.modified),
                ":created": Moment(snapshot.stamp.created),
                ":choice": choice,
                ":destination": destination,
            },
        )?;
        Ok(DecisionId(self.connection.last_insert_rowid()))
    }

    /// Takes back a decision that has not been applied. The card becomes undecided
    /// again and the history keeps both steps.
    pub fn withdraw_decision(&mut self, id: DecisionId, at: Timestamp) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO decisions
                (decided_at, volume, source, kind, files, bytes, modified, created, choice)
             SELECT ?1, volume, source, kind, files, bytes, modified, created, ?2
             FROM decisions WHERE id = ?3",
            (Moment(at), WITHDRAWN, id.0),
        )?;
        Ok(())
    }

    /// A decision by its number. Those that take back another are not returned.
    pub fn decision(&self, id: DecisionId) -> Result<Option<Decision>, StoreError> {
        let decision = self
            .connection
            .query_row(
                "SELECT * FROM decisions WHERE id = ?1 AND choice <> ?2",
                (id.0, WITHDRAWN),
                read_decision,
            )
            .optional()?;
        Ok(decision)
    }

    /// The last decision about each thing, unless it was taken back, with the state
    /// of the last operation that carried it out, if any.
    pub fn latest_decisions(&self) -> Result<Vec<(Decision, Option<OperationState>)>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT *, (SELECT state FROM operations
                        WHERE operations.decision = decisions.id
                        ORDER BY operations.id DESC LIMIT 1) AS last_state
             FROM decisions
             WHERE id IN (SELECT max(id) FROM decisions GROUP BY volume, source)
               AND choice <> ?1
             ORDER BY id",
        )?;
        let decisions = query.query_map([WITHDRAWN], |row| {
            let state: Option<Named<OperationState>> = row.get("last_state")?;
            Ok((read_decision(row)?, state.map(|Named(state)| state)))
        })?;
        Ok(decisions.collect::<Result<_, _>>()?)
    }

    /// The decisions in force that have not been applied: the last one about each
    /// thing, oldest first. One that failed is still waiting.
    pub fn pending_decisions(&self) -> Result<Vec<Decision>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT * FROM decisions
             WHERE id IN (SELECT max(id) FROM decisions GROUP BY volume, source)
               AND choice <> ?1
               AND NOT EXISTS (
                   SELECT 1 FROM operations
                   WHERE operations.decision = decisions.id AND operations.state <> 'failed')
             ORDER BY id",
        )?;
        let decisions = query.query_map([WITHDRAWN], read_decision)?;
        Ok(decisions.collect::<Result<_, _>>()?)
    }
}

pub(crate) fn read_decision(row: &Row<'_>) -> rusqlite::Result<Decision> {
    let Named(kind): Named<ItemKind> = row.get("kind")?;
    let bytes = row.get::<_, i64>("bytes")?.cast_unsigned();
    let entry = EntryKind::from(kind);
    let destination: Option<StoredPath> = row.get("destination")?;
    let choice: String = row.get("choice")?;
    Ok(Decision {
        id: DecisionId(row.get("id")?),
        source: Location {
            volume: VolumeId(row.get("volume")?),
            path: row.get::<_, StoredPath>("source")?.0,
        },
        snapshot: Snapshot {
            kind,
            stamp: Stamp {
                kind: entry,
                bytes: if entry == EntryKind::File { bytes } else { 0 },
                modified: row.get::<_, Moment>("modified")?.0,
                created: row.get::<_, Moment>("created")?.0,
            },
            files: row.get::<_, i64>("files")?.cast_unsigned(),
            bytes,
        },
        choice: read_choice(Some(&choice), destination),
        decided_at: row.get::<_, Moment>("decided_at")?.0,
    })
}

/// The choice written in a row. `None` or an unknown word reads as keeping.
pub(crate) fn read_choice(choice: Option<&str>, destination: Option<StoredPath>) -> Choice {
    match (choice, destination) {
        (Some("move"), Some(StoredPath(to))) => Choice::Move { to },
        (Some("set_aside"), _) => Choice::SetAside,
        (Some("later"), _) => Choice::Later,
        _ => Choice::Keep,
    }
}
