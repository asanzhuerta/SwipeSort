use std::io;
use std::path::PathBuf;

use swipesort_domain::{BatchId, OperationId, OperationState};
use thiserror::Error;

/// Why something could not be stored or read.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The data folder could not be created.
    #[error("cannot create the data folder \"{}\": {source}", .folder.display())]
    CreateFolder {
        /// The folder.
        folder: PathBuf,
        /// The reason Windows gives.
        source: io::Error,
    },
    /// The data folder cannot be used, usually because it is read-only.
    #[error("cannot use the data folder \"{}\": {source}", .folder.display())]
    Open {
        /// The folder.
        folder: PathBuf,
        /// The reason `SQLite` gives.
        source: rusqlite::Error,
    },
    /// The database comes from a newer SwipeSort. Using it could damage it.
    #[error("the database has version {found} and this SwipeSort only knows up to {known}")]
    TooNew {
        /// Version of the database.
        found: usize,
        /// Last version this program knows.
        known: usize,
    },
    /// `SQLite` failed.
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    /// The journal does not have that operation.
    #[error("there is no operation {}", .0.0)]
    UnknownOperation(OperationId),
    /// The journal does not have that batch.
    #[error("there is no batch {}", .0.0)]
    UnknownBatch(BatchId),
    /// The journal does not allow that step.
    #[error("operation {} cannot go from {} to {}", .id.0, .from.as_str(), .to.as_str())]
    Transition {
        /// The operation.
        id: OperationId,
        /// Its state.
        from: OperationState,
        /// The state it was asked to take.
        to: OperationState,
    },
}
