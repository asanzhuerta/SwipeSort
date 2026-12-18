use std::io;

use serde::Serialize;
use swipesort_scan::ScanError;
use swipesort_store::StoreError;
use thiserror::Error;
use ts_rs::TS;

use crate::settings::Warning;
use crate::view::{Lock, ZoneName};

/// Why a request of the window could not be done.
#[derive(Debug, Error)]
pub enum AppError {
    /// The database failed.
    #[error("the database failed: {0}")]
    Store(#[from] StoreError),
    /// A folder could not be looked at.
    #[error("{0}")]
    Scan(#[from] ScanError),
    /// A file could not be read or written.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// There is no session.
    #[error("there is no session")]
    NoSession,
    /// The card is not one the window has.
    #[error("that card is not on the table")]
    UnknownCard,
    /// The place is not one of the list.
    #[error("that place is not on the list")]
    UnknownPlace,
    /// The folder cannot be sorted.
    #[error("that folder is protected")]
    Protected(ZoneName),
    /// The destination is not a folder of the destinations.
    #[error("that destination is not valid")]
    InvalidDestination,
    /// The action needs the user to confirm it first.
    #[error("it has to be confirmed")]
    NeedsConfirmation,
    /// The action is not available for that card.
    #[error("it cannot be done with that card")]
    Locked(Lock),
    /// A setting is not valid.
    #[error("the setting {} is not valid", .0.key)]
    Setting(Warning),
    /// Nothing waits in the batch.
    #[error("the batch is empty")]
    EmptyBatch,
    /// The name written is not one Windows accepts, or the card has no single name.
    #[error("that name is not valid")]
    InvalidName,
    /// Something already has that name there.
    #[error("that name is taken")]
    NameTaken,
    /// The name written is the one it has, perhaps with other capitals.
    #[error("that is its own name")]
    SameName,
}

/// The error as the window receives it: a code it explains in the user's
/// language, and the details for the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Failure {
    /// `store`, `scan`, `io`, `noSession`, `unknownCard`, `unknownPlace`,
    /// `protected`, `invalidDestination`, `needsConfirmation`, `locked`,
    /// `setting`, `emptyBatch`, `invalidName`, `nameTaken` or `sameName`.
    pub code: String,
    /// What happened, in English, for whoever reads the log.
    pub detail: String,
    /// The lock, when the code is `locked`.
    pub lock: Option<Lock>,
    /// The zone, when the code is `protected`.
    pub zone: Option<ZoneName>,
    /// The setting, when the code is `setting`.
    pub setting: Option<String>,
}

impl From<&AppError> for Failure {
    fn from(error: &AppError) -> Self {
        let code = match error {
            AppError::Store(_) => "store",
            AppError::Scan(_) => "scan",
            AppError::Io(_) => "io",
            AppError::NoSession => "noSession",
            AppError::UnknownCard => "unknownCard",
            AppError::UnknownPlace => "unknownPlace",
            AppError::Protected(_) => "protected",
            AppError::InvalidDestination => "invalidDestination",
            AppError::NeedsConfirmation => "needsConfirmation",
            AppError::Locked(_) => "locked",
            AppError::Setting(_) => "setting",
            AppError::EmptyBatch => "emptyBatch",
            AppError::InvalidName => "invalidName",
            AppError::NameTaken => "nameTaken",
            AppError::SameName => "sameName",
        };
        Self {
            code: code.to_owned(),
            detail: error.to_string(),
            lock: match error {
                AppError::Locked(lock) => Some(lock.clone()),
                _ => None,
            },
            zone: match error {
                AppError::Protected(zone) => Some(*zone),
                _ => None,
            },
            setting: match error {
                AppError::Setting(warning) => Some(warning.key.clone()),
                _ => None,
            },
        }
    }
}
