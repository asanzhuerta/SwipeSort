//! What the user can do with SwipeSort, without the window: choose a folder,
//! go through its cards, gather decisions in batches, apply and undo them, and
//! look after the review folder. The desktop app only translates its calls.
#![cfg(windows)]

mod app;
mod cards;
mod category;
mod deck;
mod destinations;
mod error;
mod filters;
mod folder;
mod hints;
mod learning;
mod naming;
mod places;
mod preview;
mod records;
mod session;
pub mod settings;
mod view;
mod words;

#[cfg(test)]
mod test_items;

pub use app::{
    App, BatchState, DestinationView, InterruptedBatch, Resume, SessionRequest, State, Undone,
    Verdict, Welcome,
};
pub use category::Category;
pub use destinations::{Confidence, Reason, YearSource};
pub use error::{AppError, Failure};
pub use filters::Filters;
pub use folder::FolderSummary;
pub use hints::{Caution, Hint};
pub use places::{Place, PlaceKind};
pub use preview::{Piece, PreviewKind};
pub use records::{
    ApplyOutcome, BatchRow, BatchSummary, ChoiceName, EmptyOutcome, FailedRow, HistoryRow,
    ReviewItem, ReviewTotals, ReviewView, Revision, Status, ThingKind, UndoOutcome,
};
pub use session::{Counts, Goal, Mode, Notify, Progress};
pub use view::{
    CardId, CardKind, CardView, GroupReason, GroupView, Lock, Problem, SuggestionView, ZoneName,
};

/// Looks through a folder for its card, outside the lock of the app.
pub fn summarize_folder(
    folder: &std::path::Path,
    zones: &swipesort_domain::ProtectedZones,
) -> (FolderSummary, Vec<std::path::PathBuf>) {
    folder::summarize(folder, zones)
}

/// Reads what the window asks for of a file: a part if it sends `Range`.
pub fn read_piece(path: &std::path::Path, range: Option<&str>) -> std::io::Result<Option<Piece>> {
    preview::read_piece(path, range)
}

/// The type the window needs to draw a file.
pub fn mime_type(path: &std::path::Path) -> &'static str {
    preview::mime_type(path)
}
