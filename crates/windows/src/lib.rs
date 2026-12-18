//! Small safe wrappers over the Windows calls SwipeSort needs.
//!
//! This is the only crate with `unsafe` code. Each wrapper does one thing,
//! returns an [`std::io::Error`] when Windows refuses, and decides nothing.

#![cfg(windows)]

mod entry;
mod folders;
mod text;
mod trash;
mod volumes;
mod zones;

pub use entry::{check_relocatable, is_in_cloud, relocate};
pub use folders::UserFolder;
pub use trash::{Removal, delete_for_good, recycle};
pub use volumes::{Volume, volumes};
pub use zones::system_zones;
