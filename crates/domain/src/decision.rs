use crate::item::Snapshot;
use crate::location::{Location, RelativePath};
use crate::stamp::Timestamp;

/// Identifies a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DecisionId(pub i64);

/// What the user wants to do with a card (RF-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// It stays where it is and does not come back unless it changes.
    Keep,
    /// It goes to the review folder. Nothing is deleted.
    SetAside,
    /// It goes to another place of the same disk.
    Move {
        /// Where it will be, name included.
        to: RelativePath,
    },
    /// It comes back in the next session.
    Later,
}

/// A choice about something in particular, at a moment in particular.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// Its number in the history.
    pub id: DecisionId,
    /// What it is about.
    pub source: Location,
    /// How it was when the user decided.
    pub snapshot: Snapshot,
    /// What the user wants.
    pub choice: Choice,
    /// When.
    pub decided_at: Timestamp,
}
