//! Looks at a disk and tells what is there, without changing anything.
//!
//! Links are never followed, the content of cloud files is never read, and
//! protected folders are not entered.

#![cfg(windows)]

mod entry;
mod project;
mod scanner;

pub use entry::stamp;
pub use scanner::{ScanError, Scanner, canonical};
