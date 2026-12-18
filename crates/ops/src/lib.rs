//! The only part of SwipeSort that changes the disk.
//!
//! A [`Planner`] turns decisions into a [`Plan`] by comparing them with the real
//! disk, without changing anything. An [`Engine`] carries the plan out: it writes
//! each step in the journal before taking it, checks the result afterwards, and
//! can undo it or pick it up after a power cut.
//!
//! Nothing here deletes anything that belongs to the user. [`Disk`] lists all the
//! changes that are possible.

#![cfg(windows)]

mod disk;
mod engine;
mod planner;
mod review;
mod trash;
mod volumes;

pub use disk::{Disk, WindowsDisk};
pub use engine::{Engine, Interrupted, Report};
pub use planner::{Plan, Planner, Rejection};
pub use review::{FOLDER_NAME as REVIEW_FOLDER, batch_label, with_review};
pub use swipesort_store::NewOperation;
pub use trash::{Emptied, Removal, ReviewBin, Trash, WindowsTrash};
pub use volumes::MountedVolumes;
