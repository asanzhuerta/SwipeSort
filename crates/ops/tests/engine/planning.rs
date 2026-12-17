//! What the plan refuses to do, and why.

use std::fs;

use swipesort_domain::{Action, Blocked, Choice, ZoneReason};
use swipesort_fixtures::deny_reading;
use swipesort_ops::{MountedVolumes, REVIEW_FOLDER};

use crate::lab::{BATCH, Lab, in_review, relative, to};

/// Prepares a disk with files, decides, and returns why each path is refused.
fn reasons<const N: usize>(files: &[&str], decisions: [(&str, Choice); N]) -> [Option<Blocked>; N] {
    let lab = Lab::new();
    for file in files {
        lab.disk.file(file, "x");
    }
    let mut session = lab.session();
    for (path, choice) in &decisions {
        session.decide(path, choice);
    }
    decisions.map(|(path, _)| session.reason_for(path))
}

#[test]
fn planning_changes_nothing() {
    let lab = Lab::with_a_full_batch();
    let before = lab.disk.tree();
    let plan = lab.session().plan();
    assert_eq!(plan.rejected, []);
    assert_eq!(lab.disk.tree(), before);
}

#[test]
fn what_is_inside_leaves_before_its_folder() {
    let lab = Lab::with_a_full_batch();
    let plan = lab.session().plan();
    let position = |path: &str| {
        let path = relative(path);
        let mut steps = plan.operations.iter();
        steps
            .position(|step| matches!(&step.action, Action::Relocate { from, .. } if *from == path))
            .unwrap()
    };
    assert!(position("Documents/Old/draft.txt") < position("Documents/Old"));
    assert!(position("Pictures/Trip/a.jpg") < position("Pictures/Trip"));
}

#[test]
fn protected_folders_are_not_touched() {
    let lab = Lab::new();
    for path in ["Safe/a.txt", "Outer/Safe/a.txt", "b.txt", "c.txt"] {
        lab.disk.file(path, "x");
    }
    let mut session = lab.session();
    session.decide("Safe/a.txt", &Choice::SetAside);
    session.decide("Outer", &Choice::SetAside);
    session.decide("b.txt", &to("Safe/b.txt"));
    session.protect("Safe");
    session.protect("Outer/Safe");

    let inside = Some(Blocked::Protected(ZoneReason::UserChoice));
    assert_eq!(session.reason_for("Safe/a.txt"), inside);
    assert_eq!(session.reason_for("b.txt"), inside);
    let contains = Some(Blocked::ContainsProtected(ZoneReason::UserChoice));
    assert_eq!(session.reason_for("Outer"), contains);
}

#[test]
fn the_review_folder_is_not_something_to_sort() {
    let lab = Lab::new();
    let waiting = format!("{REVIEW_FOLDER}/old/a.txt");
    lab.disk.file(&waiting, "x");
    lab.disk.file("b.txt", "x");
    let mut session = lab.session();
    session.decide(&waiting, &Choice::SetAside);
    session.decide("b.txt", &to(&format!("{REVIEW_FOLDER}/b.txt")));

    let reason = Some(Blocked::Protected(ZoneReason::Review));
    assert_eq!(session.reason_for(&waiting), reason);
    assert_eq!(session.reason_for("b.txt"), reason);
}

#[test]
fn what_has_changed_since_the_decision_is_asked_again() {
    let lab = Lab::new();
    for path in ["edited.txt", "gone.txt", "grown/a.txt", "deep/in/a.txt"] {
        lab.disk.file(path, "x");
    }
    let mut session = lab.session();
    for path in ["edited.txt", "gone.txt", "grown", "deep"] {
        session.decide(path, &Choice::SetAside);
    }
    lab.disk.file("edited.txt", "longer");
    lab.disk.file("grown/b.txt", "x");
    lab.disk.file("deep/in/a.txt", "longer");
    fs::remove_file(lab.disk.path("gone.txt")).unwrap();

    assert_eq!(session.reason_for("edited.txt"), Some(Blocked::Changed));
    assert_eq!(session.reason_for("grown"), Some(Blocked::Changed));
    assert_eq!(session.reason_for("deep"), Some(Blocked::Changed));
    assert_eq!(session.reason_for("gone.txt"), Some(Blocked::Missing));
}

#[test]
fn nothing_is_taken_through_a_link() {
    let lab = Lab::new();
    lab.disk.file("real/a.txt", "x");
    lab.disk.file("b.txt", "x");
    lab.disk.junction("link", "real");
    let mut session = lab.session();
    session.decide("link/a.txt", &Choice::SetAside);
    session.decide("b.txt", &to("link/b.txt"));
    let reason = Some(Blocked::ThroughLink);
    assert_eq!(session.reason_for("link/a.txt"), reason);
    assert_eq!(session.reason_for("b.txt"), reason);
}

#[test]
fn nothing_is_replaced() {
    let found = reasons(
        &["a.txt", "b.txt", "c.txt", "d.txt", "there/A.TXT"],
        [
            ("a.txt", to("there/a.txt")),
            // These two want the same place.
            ("b.txt", to("new/same.txt")),
            ("c.txt", to("new/SAME.txt")),
            // There is a file where a folder should be.
            ("d.txt", to("there/a.txt/d.txt")),
        ],
    );
    let taken = Some(Blocked::NameTaken);
    assert_eq!(found, [taken, None, taken, taken]);
}

#[test]
fn impossible_destinations_are_refused() {
    let found = reasons(
        &["a/1.txt", "b.txt", "c.txt", "leaving/1.txt"],
        [
            ("a", to("a/inside")),
            ("b.txt", to("b.txt")),
            ("c.txt", to("leaving/c.txt")),
            ("leaving", Choice::SetAside),
        ],
    );
    assert_eq!(
        found,
        [
            Some(Blocked::IntoItself),
            Some(Blocked::AlreadyThere),
            Some(Blocked::DestinationLeaving),
            None,
        ]
    );
}

#[test]
fn discarding_a_folder_does_not_take_away_what_is_kept_inside() {
    for choice in [Choice::Keep, Choice::Later] {
        let found = reasons(
            &["folder/deep/wanted.txt", "folder/rest.txt"],
            [
                ("folder", Choice::SetAside),
                ("folder/deep/wanted.txt", choice),
            ],
        );
        assert_eq!(found, [Some(Blocked::ContainsKept), None]);
    }
}

#[test]
fn what_was_kept_and_no_longer_exists_does_not_count() {
    let lab = Lab::new();
    lab.disk.file("folder/rest.txt", "x");
    let gone = lab.disk.file("folder/gone.txt", "x");
    let mut session = lab.session();
    session.decide("folder/gone.txt", &Choice::Keep);
    fs::remove_file(gone).unwrap();
    session.decide("folder", &Choice::SetAside);
    assert_eq!(session.reason_for("folder"), None);
}

#[test]
fn a_folder_waits_for_what_could_not_leave_it() {
    let found = reasons(
        &["folder/a.txt", "taken.txt"],
        [
            ("folder/a.txt", to("taken.txt")),
            ("folder", Choice::SetAside),
        ],
    );
    let expected = [Some(Blocked::NameTaken), Some(Blocked::ContainsBlocked)];
    assert_eq!(found, expected);
}

#[test]
fn projects_and_links_are_not_moved_yet_but_they_can_be_set_aside() {
    let lab = Lab::new();
    lab.disk.file("song/song.rpp", "x");
    lab.disk.file("album/song/song.rpp", "x");
    lab.disk.junction("link", "song");
    let mut session = lab.session();
    for path in ["song", "album", "link"] {
        session.decide(path, &to(&format!("new/{path}")));
        assert_eq!(session.reason_for(path), Some(Blocked::RiskNotChecked));
        session.decide(path, &Choice::SetAside);
        assert_eq!(session.reason_for(path), None);
    }
}

#[test]
fn what_cannot_be_read_stays_where_it_is() {
    let lab = Lab::new();
    lab.disk.file("folder/secret/a.txt", "x");
    let _denied = deny_reading(&lab.disk.path("folder/secret"));
    let mut session = lab.session();
    session.decide("folder", &Choice::SetAside);
    assert_eq!(session.reason_for("folder"), Some(Blocked::Unreadable));
}

#[test]
fn a_disk_that_is_not_connected_is_a_reason() {
    let lab = Lab::with_a_full_batch();
    let mut session = lab.session();
    session.volumes = MountedVolumes::default();
    let plan = session.plan();
    assert_eq!(plan.operations, []);
    // What is kept is not a refusal: there was nothing to do with it.
    assert_eq!(plan.rejected.len(), 6);
    let mut reasons = plan.rejected.iter().map(|rejection| rejection.reason);
    assert!(reasons.all(|reason| reason == Blocked::DiskMissing));
}

#[test]
fn repeated_names_do_not_clash_in_review() {
    let lab = Lab::new();
    for path in ["1/a.txt", "2/A.txt", "3/inventario.txt"] {
        lab.disk.file(path, "x");
    }
    let mut session = lab.session();
    for path in ["1/a.txt", "2/A.txt", "3/inventario.txt"] {
        session.decide(path, &Choice::SetAside);
    }
    let mut places: Vec<_> = session
        .plan()
        .operations
        .into_iter()
        .filter_map(|step| match step.action {
            Action::Relocate { to, .. } => Some(to),
            Action::CreateFolder { .. } | Action::RemoveFolder { .. } => None,
        })
        .collect();
    places.sort();
    let expected = ["A (2).txt", "a.txt", "inventario (2).txt"];
    assert_eq!(places, expected.map(|name| relative(&in_review(name))));
}

#[test]
fn two_batches_of_the_same_second_have_different_folders() {
    let lab = Lab::with_a_full_batch();
    lab.disk.folder(in_review(""));
    assert_eq!(lab.session().plan().label, format!("{BATCH} (2)"));
}
