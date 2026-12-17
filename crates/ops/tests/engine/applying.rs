//! What carrying out a plan does to the disk.

use std::fs::{self, File};
use std::io;
use std::os::windows::fs::OpenOptionsExt;

use swipesort_domain::{BatchId, Blocked, Choice, OperationState, ZoneReason};
use swipesort_fixtures::add_difficult_cases;
use swipesort_ops::{MountedVolumes, REVIEW_FOLDER};

use crate::lab::{Lab, Moment, Watched, contents, count_calls, in_parallel, in_review, to};

#[test]
fn everything_ends_where_the_user_said() {
    let lab = Lab::with_a_full_batch();
    let before = lab.disk.tree();
    let report = lab.session().apply_all();

    assert_eq!(report.completed.len(), 6);
    for path in [
        "Documents/report.txt",
        "Kept/kept.txt",
        "Trips/Trip/b.jpg",
        "Work/2026/draft.txt",
        "Work/song.wav",
        &in_review("Old/Deep/last.txt"),
        &in_review("Old/notes.txt"),
        &in_review("a.jpg"),
        &in_review("a (2).jpg"),
    ] {
        assert!(lab.has(path), "{path}");
    }
    for path in ["Documents/Old", "Music/song.wav", "Pictures/a.jpg"] {
        assert!(!lab.has(path), "{path}");
    }
    assert_eq!(contents(&lab.disk.tree()), contents(&before));
    assert_eq!(lab.session().store.open_batches().unwrap(), []);
    assert_eq!(lab.session().plan().operations, []);
}

#[test]
fn the_inventory_says_where_each_thing_was() {
    let lab = Lab::with_a_full_batch();
    lab.session().apply_all();
    let text = fs::read_to_string(lab.disk.path(in_review("inventario.txt"))).unwrap();
    let root = lab.disk.root().to_string_lossy().into_owned();
    let root = root.trim_start_matches(r"\\?\");
    assert!(text.contains(&format!("Old\r\n    {root}\\Documents\\Old\r\n")));
    // What was moved is not in review.
    assert!(!text.contains("song.wav"), "{text}");
}

#[test]
fn difficult_names_are_set_aside_and_come_back() {
    let lab = Lab::new();
    let cases = add_difficult_cases(&lab.disk);
    let before = lab.disk.tree();
    let mut session = lab.session();
    for case in &cases {
        session.decide(case, &Choice::SetAside);
    }
    let report = session.apply_all();
    assert_eq!(report.completed.len(), cases.len());
    assert_eq!(fs::read_dir(lab.disk.root()).unwrap().count(), 1);

    let report = session.engine().undo_batch(report.batch).unwrap();
    assert_eq!(report.failed, []);
    assert_eq!(lab.disk.tree(), before);
}

#[test]
fn what_changes_after_the_plan_stays() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    lab.disk.file("b.txt", "x");
    let mut session = lab.session();
    session.decide("a.txt", &Choice::SetAside);
    session.decide("b.txt", &Choice::SetAside);
    let plan = session.plan();
    lab.disk.file("a.txt", "the user goes on writing");

    let report = session.engine().apply(&plan).unwrap();

    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.failed[0].1, Blocked::Changed);
    assert!(lab.has("a.txt"));
    // It is still pending, for the user to decide again.
    assert_eq!(session.store.pending_decisions().unwrap().len(), 1);
}

#[test]
fn a_folder_protected_after_the_plan_stays() {
    let lab = Lab::new();
    lab.disk.file("folder/a.txt", "x");
    let mut session = lab.session();
    session.decide("folder", &Choice::SetAside);
    let plan = session.plan();
    session.protect("folder");
    let report = session.engine().apply(&plan).unwrap();
    assert_eq!(
        report.failed[0].1,
        Blocked::Protected(ZoneReason::UserChoice)
    );
    // Not even an empty folder is left in review.
    assert!(!lab.has(REVIEW_FOLDER));
}

#[test]
fn an_open_file_stops_its_folder_and_nothing_else() {
    let lab = Lab::new();
    let open = lab.disk.file("busy/deep/open.txt", "x");
    lab.disk.file("free.txt", "x");
    let mut session = lab.session();
    session.decide("busy", &Choice::SetAside);
    session.decide("free.txt", &Choice::SetAside);
    let plan = session.plan();
    let _open = File::options().read(true).share_mode(0).open(open).unwrap();

    let report = session.engine().apply(&plan).unwrap();

    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.failed[0].1, Blocked::InUse);
    assert!(lab.has("busy/deep/open.txt"));
    assert!(lab.has_in_review("free.txt"));
}

#[test]
fn a_folder_stays_if_something_could_not_leave_it() {
    let lab = Lab::new();
    lab.disk.file("folder/wanted.txt", "x");
    let mut session = lab.session();
    session.decide("folder/wanted.txt", &to("wanted.txt"));
    session.decide("folder", &Choice::SetAside);
    let plan = session.plan();
    // Someone takes the place in the meantime.
    lab.disk.file("wanted.txt", "another");

    let report = session.engine().apply(&plan).unwrap();

    let reasons: Vec<_> = report.failed.iter().map(|(_, reason)| *reason).collect();
    assert_eq!(reasons, [Blocked::NameTaken, Blocked::ContainsBlocked]);
    assert!(lab.has("folder/wanted.txt"));
}

#[test]
fn without_a_review_folder_the_reason_is_the_real_one() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let mut session = lab.session();
    session.decide("a.txt", &Choice::SetAside);
    let plan = session.plan();
    lab.disk.file(REVIEW_FOLDER, "it is a file");

    let report = session.engine().apply(&plan).unwrap();
    assert_eq!(report.failed[0].1, Blocked::NameTaken);
    assert!(lab.has("a.txt"));
    // And the next plan already knows.
    assert_eq!(session.reason_for("a.txt"), Some(Blocked::NameTaken));
}

#[test]
fn a_disk_that_leaves_before_starting_changes_nothing() {
    let lab = Lab::with_a_full_batch();
    let before = lab.disk.tree();
    let mut session = lab.session();
    let plan = session.plan();
    session.volumes = MountedVolumes::default();
    let report = session.engine().apply(&plan).unwrap();
    assert_eq!(report.completed, []);
    assert_eq!(report.failed.len(), 6);
    assert_eq!(lab.disk.tree(), before);
}

/// A disk is unplugged right after the file changed place: the journal cannot
/// tell, so it waits until the disk is back.
#[test]
fn a_step_cut_by_unplugging_the_disk_is_checked_when_it_is_back() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "x");
    let mut session = lab.session();
    session.decide("a.txt", &to("b.txt"));
    let plan = session.plan();
    let is_moved = || lab.has("b.txt");
    let unplugged = Watched::new(|_, moment| {
        if moment == Moment::After && is_moved() {
            return Err(io::Error::from_raw_os_error(1167));
        }
        Ok(())
    });
    let report = session.engine_on(unplugged).apply(&plan).unwrap();
    assert_eq!(report.completed, []);
    assert_eq!(report.failed[0].1, Blocked::DiskMissing);

    session.volumes = MountedVolumes::default();
    let found = session.engine().recover().unwrap();
    assert_eq!((found[0].waiting, found[0].unreachable), (0, 1));

    let mut session = lab.session();
    let found = session.engine().recover().unwrap();
    assert_eq!((found[0].waiting, found[0].unreachable), (0, 0));
    assert_eq!(
        session.store.operations(BatchId(1)).unwrap()[0].state,
        OperationState::Verified
    );
    assert_eq!(session.store.open_batches().unwrap(), []);
}

/// Each call to the disk fails once, before and after doing its work. Nothing is
/// ever lost, and undoing leaves the disk as it was.
#[test]
fn a_failure_at_any_point_can_be_undone() {
    let calls = {
        let lab = Lab::with_a_full_batch();
        let mut session = lab.session();
        let plan = session.plan();
        count_calls(|watch| {
            session.engine_on(Watched::new(watch)).apply(&plan).unwrap();
        })
    };
    assert!(calls > 50, "{calls}");

    in_parallel(calls * 2, |number| {
        let (failing, moment) = (number / 2, [Moment::Before, Moment::After][number % 2]);
        let lab = Lab::with_a_full_batch();
        let before = lab.disk.tree();
        let mut session = lab.session();
        let plan = session.plan();
        let disk = Watched::new(|call, now| {
            if (call, now) == (failing, moment) {
                return Err(io::Error::from_raw_os_error(1));
            }
            Ok(())
        });
        let batch = session.engine_on(disk).apply(&plan).unwrap().batch;
        let context = format!("call {failing}, {moment:?}");
        assert_eq!(contents(&lab.disk.tree()), contents(&before), "{context}");

        let report = session.engine().undo_batch(batch).unwrap();
        assert_eq!(report.failed, [], "{context}");
        assert_eq!(lab.disk.tree(), before, "{context}");
        assert_eq!(session.store.open_batches().unwrap(), [], "{context}");
    });
}
