//! The engine on invented disks: what it refuses, what it does, and what is left
//! when it is cut halfway.

#![cfg(windows)]
#![allow(
    clippy::disallowed_methods,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "these are tests, on disks that they create themselves"
)]

mod applying;
mod cuts;
mod emptying;
mod lab;
mod planning;
mod properties;
mod undoing;
