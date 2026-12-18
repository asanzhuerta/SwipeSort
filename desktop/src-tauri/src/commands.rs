//! What the page can ask for. Each command only passes the request on to the
//! app; the dialogs of Windows and the Explorer are opened from here, so the
//! page never handles a path that it could change.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri hands the commands their arguments by value"
)]

use std::path::PathBuf;

use swipesort_app::settings::Settings;
use swipesort_app::{
    AppError, ApplyOutcome, BatchSummary, CardId, CardView, Counts, DestinationView, EmptyOutcome,
    Filters, FolderSummary, HistoryRow, Place, ReviewView, Revision, SessionRequest, State,
    UndoOutcome, Undone, Verdict, Welcome, summarize_folder,
};
use tauri::ipc::Response;
use tauri::{AppHandle, State as Managed};
use tauri_plugin_dialog::DialogExt;

use crate::shared::{Answer, Shared, outside};

/// The start screen.
#[tauri::command(async)]
pub(crate) fn welcome(shared: Managed<'_, Shared>) -> Answer<Welcome> {
    shared.with(swipesort_app::App::welcome)
}

/// Adds a folder chosen in the dialog of Windows to the places. `None` if the
/// user closed the dialog.
#[tauri::command(async)]
pub(crate) fn add_folder(
    window: AppHandle,
    shared: Managed<'_, Shared>,
    title: String,
) -> Answer<Option<Place>> {
    let Some(folder) = choose_folder(&window, &title)? else {
        return Ok(None);
    };
    shared.with(|app| app.add_place(&folder)).map(Some)
}

/// A folder for the settings, chosen in the dialog of Windows.
#[tauri::command(async)]
pub(crate) fn pick_folder(window: AppHandle, title: String) -> Answer<Option<String>> {
    Ok(choose_folder(&window, &title)?.map(|folder| folder.display().to_string()))
}

fn choose_folder(window: &AppHandle, title: &str) -> Answer<Option<PathBuf>> {
    window
        .dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()
        .map(|folder| folder.into_path().map_err(outside))
        .transpose()
}

#[tauri::command(async)]
pub(crate) fn start_session(shared: Managed<'_, Shared>, request: SessionRequest) -> Answer<State> {
    shared.with(|app| app.start(request))
}

#[tauri::command(async)]
pub(crate) fn resume_session(shared: Managed<'_, Shared>) -> Answer<State> {
    shared.with(swipesort_app::App::resume)
}

/// Ends the session and says what was done in it.
#[tauri::command(async)]
pub(crate) fn end_session(shared: Managed<'_, Shared>) -> Answer<Option<Counts>> {
    shared.with(swipesort_app::App::end)
}

#[tauri::command(async)]
pub(crate) fn session_state(shared: Managed<'_, Shared>) -> Answer<State> {
    shared.with(swipesort_app::App::state)
}

#[tauri::command(async)]
pub(crate) fn deal(shared: Managed<'_, Shared>, count: u32) -> Answer<Vec<CardView>> {
    shared.with(|app| app.deal(count))
}

#[tauri::command(async)]
pub(crate) fn decide(shared: Managed<'_, Shared>, card: CardId, verdict: Verdict) -> Answer<State> {
    shared.with(|app| app.decide(card, &verdict))
}

#[tauri::command(async)]
pub(crate) fn undo(shared: Managed<'_, Shared>) -> Answer<Undone> {
    shared.with(swipesort_app::App::undo)
}

#[tauri::command(async)]
pub(crate) fn enter(shared: Managed<'_, Shared>, card: CardId) -> Answer<State> {
    shared.with(|app| app.enter(card))
}

#[tauri::command(async)]
pub(crate) fn leave(shared: Managed<'_, Shared>) -> Answer<State> {
    shared.with(swipesort_app::App::leave)
}

#[tauri::command(async)]
pub(crate) fn set_filters(shared: Managed<'_, Shared>, filters: Filters) -> Answer<State> {
    shared.with(|app| app.set_filters(filters))
}

/// The page lets go of its cards, to ask for them again.
#[tauri::command(async)]
pub(crate) fn reshuffle(shared: Managed<'_, Shared>) -> Answer<()> {
    shared.with(swipesort_app::App::reshuffle)
}

/// What a folder holds. It is looked through without holding the app, so the
/// deck goes on meanwhile.
#[tauri::command(async)]
pub(crate) fn folder_summary(shared: Managed<'_, Shared>, card: CardId) -> Answer<FolderSummary> {
    let (folder, zones) = shared.with(|app| app.folder_of(card))?;
    let (summary, pictures) = summarize_folder(&folder, &zones);
    shared.with(|app| {
        app.keep_pictures(card, pictures);
        Ok(summary)
    })
}

#[tauri::command(async)]
pub(crate) fn card_text(shared: Managed<'_, Shared>, card: CardId) -> Answer<Option<String>> {
    shared.with(|app| app.text_of(card))
}

/// The bytes of a PDF, for pdf.js. They go through the IPC, not the protocol,
/// so that no other origin has to be allowed.
#[tauri::command(async)]
pub(crate) fn card_pdf(shared: Managed<'_, Shared>, card: CardId) -> Answer<Response> {
    let path = shared.with(|app| app.file_of(card, None))?;
    let piece = swipesort_app::read_piece(&path, None)
        .map_err(|error| crate::shared::failure(&AppError::Io(error)))?
        .ok_or_else(|| outside("the file is too big to be shown"))?;
    Ok(Response::new(piece.bytes))
}

/// Opens the file of a card with its usual program, if that runs nothing.
#[tauri::command(async)]
pub(crate) fn open_card(shared: Managed<'_, Shared>, card: CardId) -> Answer<()> {
    let path = shared.with(|app| app.openable(card))?;
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(outside)
}

/// Shows the card in the Explorer, selected.
#[tauri::command(async)]
pub(crate) fn show_card(shared: Managed<'_, Shared>, card: CardId) -> Answer<()> {
    let path = shared.with(|app| app.file_of(card, None))?;
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(outside)
}

#[tauri::command(async)]
pub(crate) fn destinations(
    shared: Managed<'_, Shared>,
    words: String,
) -> Answer<Vec<DestinationView>> {
    shared.with(|app| app.destinations(&words))
}

#[tauri::command(async)]
pub(crate) fn batch_summary(shared: Managed<'_, Shared>) -> Answer<BatchSummary> {
    shared.with(swipesort_app::App::summary)
}

#[tauri::command(async)]
pub(crate) fn revise(
    shared: Managed<'_, Shared>,
    decision: i64,
    revision: Revision,
) -> Answer<BatchSummary> {
    shared.with(|app| app.revise(decision, revision))
}

#[tauri::command(async)]
pub(crate) fn apply_batch(shared: Managed<'_, Shared>) -> Answer<ApplyOutcome> {
    shared.with(swipesort_app::App::apply)
}

/// Saves the list of what could not be done where the user chooses. `false`
/// if the user closed the dialog.
#[tauri::command(async)]
pub(crate) fn save_failed_list(
    window: AppHandle,
    shared: Managed<'_, Shared>,
    spanish: bool,
    title: String,
) -> Answer<bool> {
    let text = shared.with(|app| Ok(app.failed_report(spanish)))?;
    let name = if spanish {
        "no-se-pudieron-mover.txt"
    } else {
        "could-not-be-moved.txt"
    };
    save_as(&window, &title, name, "txt", &text)
}

#[tauri::command(async)]
pub(crate) fn review(shared: Managed<'_, Shared>) -> Answer<ReviewView> {
    shared.with(|app| app.review())
}

/// Sends what the user chose from review to the Recycle Bin. `forGood` is the
/// second yes, for what the Recycle Bin cannot take.
#[tauri::command(async)]
pub(crate) fn empty_review(
    shared: Managed<'_, Shared>,
    items: Vec<i64>,
    for_good: bool,
) -> Answer<EmptyOutcome> {
    shared.with(|app| app.empty_review(&items, for_good))
}

#[tauri::command(async)]
pub(crate) fn history(shared: Managed<'_, Shared>, limit: u32) -> Answer<Vec<HistoryRow>> {
    shared.with(|app| app.history(limit))
}

#[tauri::command(async)]
pub(crate) fn undo_decision(shared: Managed<'_, Shared>, decision: i64) -> Answer<UndoOutcome> {
    shared.with(|app| app.undo_decision(decision))
}

#[tauri::command(async)]
pub(crate) fn undo_batch(shared: Managed<'_, Shared>, batch: i64) -> Answer<UndoOutcome> {
    shared.with(|app| app.undo_batch(batch))
}

#[tauri::command(async)]
pub(crate) fn finish_batch(shared: Managed<'_, Shared>, batch: i64) -> Answer<UndoOutcome> {
    shared.with(|app| app.finish_batch(batch))
}

/// Saves the whole history as CSV where the user chooses (RF-113).
#[tauri::command(async)]
pub(crate) fn export_history(
    window: AppHandle,
    shared: Managed<'_, Shared>,
    spanish: bool,
    title: String,
) -> Answer<bool> {
    let text = shared.with(|app| app.history_csv(spanish))?;
    let name = if spanish {
        "historial-swipesort.csv"
    } else {
        "swipesort-history.csv"
    };
    save_as(&window, &title, name, "csv", &text)
}

#[tauri::command(async)]
pub(crate) fn save_settings(
    shared: Managed<'_, Shared>,
    settings: Settings,
    spanish: bool,
) -> Answer<()> {
    shared.with(|app| app.save_settings(settings, spanish))
}

fn save_as(
    window: &AppHandle,
    title: &str,
    name: &str,
    extension: &str,
    text: &str,
) -> Answer<bool> {
    let chosen = window
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(name)
        .add_filter(extension.to_uppercase(), &[extension])
        .blocking_save_file();
    let Some(chosen) = chosen else {
        return Ok(false);
    };
    let path = chosen.into_path().map_err(outside)?;
    #[allow(
        clippy::disallowed_methods,
        reason = "the user chose this file in the dialog of Windows"
    )]
    std::fs::write(path, text).map_err(outside)?;
    Ok(true)
}
