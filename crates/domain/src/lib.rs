//! What SwipeSort knows and decides, without touching a disk.
//!
//! This crate has no input or output and knows nothing about Windows beyond the
//! way it compares paths, so every rule here is tested in milliseconds and will
//! be shared with the Android version.

mod text_enum;

mod blocked;
mod decision;
mod item;
mod location;
mod operation;
mod path_key;
mod stamp;
mod zones;

pub use blocked::Blocked;
pub use decision::{Choice, Decision, DecisionId};
pub use item::{Contents, Item, ItemKind, ProjectKind, Snapshot};
pub use location::{Location, NotRelative, RelativePath, VolumeId};
pub use operation::{Action, BatchId, Operation, OperationId, OperationState, Purpose};
pub use path_key::{PathKey, display_path};
pub use stamp::{EntryKind, Stamp, Timestamp};
pub use text_enum::UnknownName;
pub use zones::{Conflict, ProtectedZones, Reach, Zone, ZoneReason};
