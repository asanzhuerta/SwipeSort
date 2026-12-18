//! The SwipeSort window. It opens the app, passes on the requests of the page
//! and serves it the files of the cards; everything else is `swipesort-app`.

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod files;
mod shared;
mod signal;

use swipesort_app::{App, Failure};
use tauri::Manager;

use crate::shared::Shared;

fn main() {
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol(files::SCHEME, files::serve)
        .setup(|app| {
            let notify = signal::throttled(app.handle().clone());
            // If the data cannot be opened, the page says why on its first request.
            let opened =
                App::open(&App::data_folder(), notify).map_err(|error| Failure::from(&error));
            app.manage(Shared::new(opened));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::welcome,
            commands::add_folder,
            commands::pick_folder,
            commands::start_session,
            commands::resume_session,
            commands::end_session,
            commands::session_state,
            commands::deal,
            commands::decide,
            commands::undo,
            commands::enter,
            commands::leave,
            commands::set_filters,
            commands::reshuffle,
            commands::folder_summary,
            commands::card_text,
            commands::card_pdf,
            commands::open_card,
            commands::show_card,
            commands::destinations,
            commands::batch_summary,
            commands::revise,
            commands::apply_batch,
            commands::save_failed_list,
            commands::review,
            commands::empty_review,
            commands::history,
            commands::undo_decision,
            commands::undo_batch,
            commands::finish_batch,
            commands::export_history,
            commands::save_settings,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = built {
        eprintln!("SwipeSort could not start: {error}");
        std::process::exit(1);
    }
}
