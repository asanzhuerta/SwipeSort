//! The app, shared by the commands and the file protocol.

use std::error::Error;
use std::io;
use std::sync::{Mutex, PoisonError};

use swipesort_app::{App, AppError, Failure};

/// The app, or why it could not be opened.
pub(crate) struct Shared(Mutex<Result<App, Failure>>);

/// What a command answers.
pub(crate) type Answer<T> = Result<T, Failure>;

impl Shared {
    pub(crate) const fn new(opened: Result<App, Failure>) -> Self {
        Self(Mutex::new(opened))
    }

    /// Runs `act` on the app, one request at a time.
    pub(crate) fn with<T>(&self, act: impl FnOnce(&mut App) -> Result<T, AppError>) -> Answer<T> {
        // A request that panicked leaves the app as it was: the database
        // keeps every decision, so the next requests can go on.
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let app = guard.as_mut().map_err(|failure| failure.clone())?;
        act(app).map_err(|error| failure(&error))
    }
}

/// The error as the page receives it.
pub(crate) fn failure(error: &AppError) -> Failure {
    Failure::from(error)
}

/// An error of Windows or of a plugin, as the page receives it.
pub(crate) fn outside(error: impl Into<Box<dyn Error + Send + Sync>>) -> Failure {
    failure(&AppError::Io(io::Error::other(error)))
}
