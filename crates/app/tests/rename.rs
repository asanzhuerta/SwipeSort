//! A new name, from the decision to the disk and back, in an invented folder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::disallowed_methods,
    reason = "a test that builds its own folder"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use swipesort_app::{App, AppError, CardView, Filters, Goal, Mode, SessionRequest, Verdict};

/// A folder of its own, outside the folders that SwipeSort protects.
fn lab(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(folder.join("Descargas")).unwrap();
    folder
}

/// A session in `folder`, with its cards once the scan has found them.
fn session(app: &mut App, folder: &Path, cards: usize) -> Vec<CardView> {
    let place = app.add_place(folder).unwrap();
    app.start(SessionRequest {
        place: place.id,
        filters: Filters {
            categories: Vec::new(),
            extensions: Vec::new(),
            folders: true,
            min_bytes: None,
            max_bytes: None,
            changed_after: None,
            changed_before: None,
        },
        goal: Goal::None,
        mode: Mode::Sort,
    })
    .unwrap();
    let start = Instant::now();
    let mut dealt = Vec::new();
    while dealt.len() < cards && start.elapsed() < Duration::from_secs(20) {
        dealt.extend(app.deal(10).unwrap());
        sleep(Duration::from_millis(50));
    }
    assert_eq!(dealt.len(), cards, "the scan did not find every card");
    dealt
}

#[test]
fn a_file_gets_a_new_name_and_gets_its_own_back() {
    let lab = lab("rename");
    let downloads = lab.join("Descargas");
    std::fs::write(downloads.join("a.pdf"), "a").unwrap();
    std::fs::write(downloads.join("b.pdf"), "b").unwrap();
    let mut app = App::open(&lab.join("datos"), Arc::new(|| {})).unwrap();
    let cards = session(&mut app, &downloads, 2);
    let a = cards.iter().find(|card| card.name == "a.pdf").unwrap();
    let rename = |name: &str| Verdict::Rename {
        name: name.to_owned(),
    };

    // A name that is taken, its own name or one Windows refuses are not decisions.
    assert!(matches!(
        app.decide(a.id, &rename("b.pdf")),
        Err(AppError::NameTaken)
    ));
    assert!(matches!(
        app.decide(a.id, &rename("A.PDF")),
        Err(AppError::SameName)
    ));
    assert!(matches!(
        app.decide(a.id, &rename("luz?.pdf")),
        Err(AppError::InvalidName)
    ));

    app.decide(a.id, &rename(" factura luz.pdf ")).unwrap();

    // Moved and renamed at once, into the folder of destinations of the test.
    let destinations = lab.join("destinos");
    std::fs::create_dir_all(&destinations).unwrap();
    let mut settings = app.settings().clone();
    settings.destination_root = Some(destinations.clone());
    app.save_settings(settings, true).unwrap();
    let b = cards.iter().find(|card| card.name == "b.pdf").unwrap();
    let to_bills = Verdict::Move {
        folder: Some("Facturas".to_owned()),
        name: Some("agua.pdf".to_owned()),
        confirmed: false,
    };
    app.decide(b.id, &to_bills).unwrap();

    let applied = app.apply().unwrap();
    assert!(applied.failed.is_empty(), "{:?}", applied.failed);
    assert_eq!(applied.moved, 2);
    assert!(downloads.join("factura luz.pdf").is_file());
    assert!(destinations.join(r"Facturas\agua.pdf").is_file());
    assert!(!downloads.join("a.pdf").exists());
    assert!(!downloads.join("b.pdf").exists());

    app.undo_batch(applied.batch.unwrap()).unwrap();
    assert!(downloads.join("a.pdf").is_file());
    assert!(downloads.join("b.pdf").is_file());
    assert!(!downloads.join("factura luz.pdf").exists());
    assert!(!destinations.join("Facturas").exists());
    // The database is closed before its folder goes.
    drop(app);
    std::fs::remove_dir_all(&lab).unwrap();
}
