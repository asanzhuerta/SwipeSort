//! Keeps decisions and the journal in `SQLite`.
//!
//! It stores and reads back; the rules are in `swipesort-domain`. Every change is
//! on the disk before the call returns, because the journal only protects from a
//! power cut if it is written before the files are touched.

mod decisions;
mod error;
mod journal;
mod review;
mod sql;

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

pub use error::StoreError;
pub use journal::{Batch, NewOperation};
pub use review::{Entry, InReview};

/// Name of the database inside the data folder.
const FILE_NAME: &str = "swipesort.db";

/// Each one takes the database from the version of its position to the next.
/// Once published, a migration never changes.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/001_decisions_and_journal.sql"),
    include_str!("migrations/002_trash_and_history.sql"),
];

/// The database of decisions and operations.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database of `folder`, and creates both if they do not exist.
    ///
    /// If the folder cannot be written to, it is an error: SwipeSort never picks
    /// another place behind the user's back (RF-111).
    pub fn open(folder: &Path) -> Result<Self, StoreError> {
        create_data_folder(folder)?;
        let connection =
            Connection::open(folder.join(FILE_NAME)).map_err(|source| StoreError::Open {
                folder: folder.to_owned(),
                source,
            })?;
        Self::prepare(connection).map_err(|error| match error {
            StoreError::Database(source) => StoreError::Open {
                folder: folder.to_owned(),
                source,
            },
            other => other,
        })
    }

    fn prepare(mut connection: Connection) -> Result<Self, StoreError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // With WAL, only this level guarantees that what is confirmed survives a
        // power cut.
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "it is the folder of SwipeSort, not of the user"
)]
fn create_data_folder(folder: &Path) -> Result<(), StoreError> {
    std::fs::create_dir_all(folder).map_err(|source| StoreError::CreateFolder {
        folder: folder.to_owned(),
        source,
    })
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: usize = transaction
        .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        .map(|version| usize::try_from(version).unwrap_or(usize::MAX))?;
    if found > MIGRATIONS.len() {
        return Err(StoreError::TooNew {
            found,
            known: MIGRATIONS.len(),
        });
    }
    for migration in &MIGRATIONS[found..] {
        transaction.execute_batch(migration)?;
    }
    transaction.execute_batch(&format!("PRAGMA user_version = {}", MIGRATIONS.len()))?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_confirmed_survives_a_power_cut() {
        const FULL: i64 = 2;
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let ask = |name| {
            store
                .connection
                .pragma_query_value(None, name, |row| row.get(0))
        };
        assert_eq!(ask("synchronous"), Ok(FULL));
        assert_eq!(ask("foreign_keys"), Ok(1));
        let mode: String = store
            .connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
}
