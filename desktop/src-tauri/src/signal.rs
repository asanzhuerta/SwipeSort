//! Tells the page that the deck has news, without flooding it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use swipesort_app::Notify;
use tauri::{AppHandle, Emitter};

/// The event the page listens to.
const DECK_NEWS: &str = "deck-news";

/// News closer together than this go out as one.
const PAUSE: Duration = Duration::from_millis(150);

/// At most one event every `PAUSE`, and always one after the last news.
pub(crate) fn throttled(app: AppHandle) -> Notify {
    let waiting = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        if waiting.swap(true, Ordering::AcqRel) {
            return;
        }
        let waiting = Arc::clone(&waiting);
        let app = app.clone();
        thread::spawn(move || {
            thread::sleep(PAUSE);
            // Cleared before telling, so news that come meanwhile send another.
            waiting.store(false, Ordering::Release);
            // If the page is closing there is no one to tell.
            let _ = app.emit(DECK_NEWS, ());
        });
    })
}
