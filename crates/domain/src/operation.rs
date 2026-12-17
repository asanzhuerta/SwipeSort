use crate::blocked::Blocked;
use crate::decision::DecisionId;
use crate::location::{RelativePath, VolumeId};
use crate::stamp::Stamp;
use crate::text_enum::text_enum;

/// Identifies a batch of operations applied together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchId(pub i64);

/// Identifies an entry of the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId(pub i64);

text_enum! {
    /// How far an operation has gone. `Started` is on the disk before the first
    /// change, so after a power cut there is always something to check.
    pub enum OperationState {
        /// Accepted by the user. The disk is intact.
        Planned => "planned",
        /// About to happen, or cut halfway.
        Started => "started",
        /// The disk has changed. The result has not been checked.
        Done => "done",
        /// The disk has changed and the result is the expected one.
        Verified => "verified",
        /// It did not happen. There is a reason.
        Failed => "failed",
        /// It was cancelled before starting, or a later operation reversed it.
        Undone => "undone",
    }
}

impl OperationState {
    /// Whether the journal may go from this state to `next`.
    pub const fn can_become(self, next: Self) -> bool {
        use OperationState::{Done, Failed, Planned, Started, Undone, Verified};
        matches!(
            (self, next),
            (Planned, Started | Failed | Undone)
                | (Started, Done | Failed | Planned)
                | (Done, Verified | Failed)
                | (Verified, Undone)
        )
    }
}

text_enum! {
    /// Why something changes place.
    pub enum Purpose {
        /// To where the user said.
        Move => "move",
        /// To the review folder.
        SetAside => "set_aside",
        /// Back to where it was.
        Restore => "restore",
    }
}

/// One change to the disk. These are all the changes SwipeSort can make: none
/// of them deletes anything that belongs to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Create a folder that was missing.
    CreateFolder {
        /// The folder.
        folder: RelativePath,
    },
    /// Remove a folder that SwipeSort created, only if it is empty.
    RemoveFolder {
        /// The folder.
        folder: RelativePath,
    },
    /// Change the place of an entry within its disk.
    Relocate {
        /// Where it is.
        from: RelativePath,
        /// Where it will be.
        to: RelativePath,
        /// Why.
        purpose: Purpose,
        /// How it was when the batch was prepared.
        stamp: Stamp,
    },
}

/// An entry of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// Its number in the journal.
    pub id: OperationId,
    /// The batch it belongs to.
    pub batch: BatchId,
    /// The disk it changes.
    pub volume: VolumeId,
    /// What it does.
    pub action: Action,
    /// How far it has gone.
    pub state: OperationState,
    /// Why it failed, if it did.
    pub failure: Option<Blocked>,
    /// The decision it carries out, if it comes from one.
    pub decision: Option<DecisionId>,
    /// The operation it reverses, if it is an undo.
    pub undoes: Option<OperationId>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use OperationState::{Done, Failed, Planned, Started, Undone, Verified};

    #[test]
    fn nothing_changes_without_having_started() {
        assert!(!Planned.can_become(Done));
        assert!(!Planned.can_become(Verified));
    }

    #[test]
    fn only_what_is_checked_can_be_undone() {
        assert!(Verified.can_become(Undone));
        assert!(!Done.can_become(Undone));
        assert!(!Failed.can_become(Undone));
    }

    #[test]
    fn what_ended_does_not_start_again() {
        for end in [Failed, Undone] {
            for next in OperationState::ALL {
                assert!(!end.can_become(*next), "{end:?} -> {next:?}");
            }
        }
        assert!(!Verified.can_become(Started));
    }
}
