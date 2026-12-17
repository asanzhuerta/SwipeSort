//! Putting things back.

use std::fs;

use swipesort_domain::{BatchId, Blocked, Choice};
use swipesort_ops::{REVIEW_FOLDER, Report};

use crate::lab::{Lab, Session, Watched, to};

fn undo(session: &mut Session, decision: swipesort_domain::DecisionId) -> Report {
    let report = session.engine().undo_decision(decision).unwrap();
    report.expect("the decision is in force")
}

fn reason(report: &Report) -> Blocked {
    assert_eq!(report.completed, []);
    report.failed[0].1
}

#[test]
fn a_whole_batch_comes_back() {
    let lab = Lab::with_a_full_batch();
    let before = lab.disk.tree();
    let mut session = lab.session();
    let batch = session.apply_all().batch;
    let report = session.engine().undo_batch(batch).unwrap();
    assert_eq!(report.completed.len(), 6);
    assert_eq!(report.failed, []);
    assert_eq!(lab.disk.tree(), before);

    // Undoing twice does nothing.
    let report = session.engine().undo_batch(batch).unwrap();
    assert_eq!((report.completed, report.failed), (vec![], vec![]));
    assert_eq!(lab.disk.tree(), before);
}

#[test]
fn a_single_decision_comes_back_and_the_rest_stays() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    lab.disk.file("b.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &Choice::SetAside);
    session.decide("b.txt", &Choice::SetAside);
    session.apply_all();

    let report = undo(&mut session, decision);
    assert_eq!(report.completed.len(), 1);
    assert!(lab.has("a.txt"));
    assert!(lab.has_in_review("b.txt"));
    let inventory = lab.disk.path(crate::lab::in_review("inventario.txt"));
    let inventory = fs::read_to_string(inventory).unwrap();
    assert!(!inventory.contains("a.txt") && inventory.contains("b.txt"));
    // It is not in force any more.
    assert_eq!(session.engine().undo_decision(decision).unwrap(), None);
}

/// The user undoes one thing from a batch that was cut. The rest of the batch
/// must keep waiting for them to decide.
#[test]
fn undoing_one_thing_does_not_resume_a_cut_batch() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    lab.disk.file("b.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &to("new/a.txt"));
    session.decide("b.txt", &to("new/b.txt"));
    let plan = session.plan();
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let disk = Watched::new(|_, _| {
            assert!(!lab.has("new/a.txt"), "the cut of this test");
            Ok(())
        });
        session.engine_on(disk).apply(&plan)
    }));
    assert!(cut.is_err());

    let mut session = lab.session();
    assert_eq!(session.engine().recover().unwrap()[0].waiting, 1);
    undo(&mut session, decision);
    assert!(lab.has("a.txt"));
    assert!(lab.has("b.txt"));
    assert_eq!(session.engine().recover().unwrap()[0].waiting, 1);

    session.engine().resume(BatchId(1)).unwrap();
    assert!(lab.has("new/b.txt"));
}

#[test]
fn undoing_never_replaces_what_is_there_now() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "old");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &Choice::SetAside);
    session.apply_all();
    let new = lab.disk.file("a.txt", "new");

    assert_eq!(reason(&undo(&mut session, decision)), Blocked::NameTaken);
    assert_eq!(fs::read(&new).unwrap(), b"new");
    assert!(lab.has_in_review("a.txt"));

    // Once there is room, it can be tried again.
    fs::remove_file(new).unwrap();
    assert_eq!(undo(&mut session, decision).completed.len(), 1);
    assert!(lab.has("a.txt"));
    assert!(!lab.has(REVIEW_FOLDER));
}

#[test]
fn a_folder_the_user_removed_is_created_again() {
    let lab = Lab::new();
    lab.disk.file("gone/deep/a.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("gone/deep/a.txt", &Choice::SetAside);
    session.apply_all();
    fs::remove_dir_all(lab.disk.path("gone")).unwrap();
    undo(&mut session, decision);
    assert!(lab.has("gone/deep/a.txt"));
}

#[test]
fn what_was_inside_waits_for_its_folder_to_come_back() {
    let lab = Lab::new();
    lab.disk.file("folder/a.txt", "x");
    lab.disk.file("folder/b.txt", "x");
    let mut session = lab.session();
    let inside = session.decide("folder/a.txt", &Choice::SetAside);
    let folder = session.decide("folder", &Choice::SetAside);
    session.apply_all();

    assert_eq!(reason(&undo(&mut session, inside)), Blocked::OriginMoved);
    undo(&mut session, folder);
    undo(&mut session, inside);
    assert!(lab.has("folder/a.txt") && lab.has("folder/b.txt"));
    assert!(!lab.has(REVIEW_FOLDER));
}

#[test]
fn what_was_edited_after_moving_it_comes_back_as_it_is() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &to("b.txt"));
    session.apply_all();
    lab.disk.file("b.txt", "edited");
    undo(&mut session, decision);
    assert_eq!(fs::read(lab.disk.path("a.txt")).unwrap(), b"edited");
}

#[test]
fn it_finds_what_has_moved_again_since() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let before = lab.disk.tree();
    let mut session = lab.session();
    let first = session.decide("a.txt", &to("box/a.txt"));
    session.apply_all();
    // Windows does not mind the case, and neither does the engine.
    let second = session.decide("BOX", &to("shelf/box"));
    session.apply_all();

    undo(&mut session, first);
    assert!(lab.has("a.txt"));
    undo(&mut session, second);
    // The box was only there because SwipeSort created it.
    assert!(!lab.has("shelf"));
    assert!(lab.has("BOX"));
    assert!(before.keys().all(|path| lab.has(path.to_str().unwrap())));
}

#[test]
fn something_else_in_its_place_is_not_taken_for_it() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &to("b.txt"));
    session.apply_all();
    fs::remove_file(lab.disk.path("b.txt")).unwrap();
    assert_eq!(reason(&undo(&mut session, decision)), Blocked::Missing);
    lab.disk.folder("b.txt");
    assert_eq!(reason(&undo(&mut session, decision)), Blocked::Changed);
}

#[test]
fn only_the_folders_that_swipesort_created_are_removed() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    lab.disk.file("b.txt", "x");
    lab.disk.folder("mine");
    let mut session = lab.session();
    session.decide("a.txt", &to("mine/new/a.txt"));
    // The same folder, written in another way.
    session.decide("b.txt", &to("MINE/NEW/b.txt"));
    let batch = session.apply_all().batch;
    session.engine().undo_batch(batch).unwrap();
    assert!(lab.has("mine"));
    assert!(!lab.has("mine/new"));
}

#[test]
fn a_folder_with_something_new_inside_is_not_removed() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let mut session = lab.session();
    session.decide("a.txt", &to("new/a.txt"));
    let batch = session.apply_all().batch;
    lab.disk.file("new/from the user.txt", "x");
    session.engine().undo_batch(batch).unwrap();
    assert!(lab.has("a.txt") && lab.has("new/from the user.txt"));
}

#[test]
fn protected_folders_are_respected_when_undoing_too() {
    let lab = Lab::new();
    lab.disk.file("folder/a.txt", "x");
    let mut session = lab.session();
    let decision = session.decide("folder/a.txt", &Choice::SetAside);
    session.apply_all();
    session.protect("folder");
    let report = undo(&mut session, decision);
    assert!(matches!(reason(&report), Blocked::Protected(_)));
    assert!(lab.has_in_review("a.txt"));
}
