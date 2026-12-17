//! Taking things out of the review folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use swipesort_domain::{Blocked, Choice, OperationId};
use swipesort_ops::{Emptied, Removal, ReviewBin, Trash, WindowsDisk};
use tempfile::TempDir;

use crate::lab::{Lab, Session, in_review, to};

/// A Recycle Bin in a folder of its own, which refuses some names as the real
/// one refuses what does not fit.
struct FakeBin {
    folder: TempDir,
    too_big: Vec<&'static str>,
}

impl FakeBin {
    fn new(too_big: &[&'static str]) -> Self {
        Self {
            folder: TempDir::with_prefix("swipesort-bin-").unwrap(),
            too_big: too_big.to_vec(),
        }
    }

    fn holds(&self, name: &str) -> bool {
        self.folder.path().join(name).exists()
    }
}

impl Trash for &FakeBin {
    fn recycle(&self, path: &Path) -> io::Result<Removal> {
        let name = path.file_name().unwrap();
        if self.too_big.iter().any(|big| name == *big) {
            return Ok(Removal::WouldBeDeleted);
        }
        fs::rename(path, self.folder.path().join(name))?;
        Ok(Removal::Recycled)
    }

    fn delete_for_good(&self, path: &Path) -> io::Result<Removal> {
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
        Ok(Removal::Deleted)
    }
}

fn lab_with_review(names: &[&str]) -> (Lab, Session) {
    let lab = Lab::new();
    let mut session = lab.session();
    for name in names {
        lab.disk.file(name, name);
        session.decide(name, &Choice::SetAside);
    }
    session.apply_all();
    (lab, session)
}

fn id_of(session: &Session, name: &str) -> OperationId {
    let wanted = PathBuf::from(in_review(name));
    session
        .store
        .in_review()
        .unwrap()
        .into_iter()
        .find(|entry| match &entry.operation.action {
            swipesort_domain::Action::Relocate { to, .. } => to.as_path() == wanted,
            _ => false,
        })
        .unwrap()
        .operation
        .id
}

fn take_out(session: &mut Session, bin: &FakeBin, ids: &[OperationId], for_good: bool) -> Emptied {
    let Session { store, volumes, .. } = session;
    ReviewBin::new(WindowsDisk, bin, store, volumes)
        .take_out(ids, for_good)
        .unwrap()
}

#[test]
fn what_is_recycled_leaves_review_and_counts_as_freed() {
    let (lab, mut session) = lab_with_review(&["a.txt", "b.txt"]);
    let bin = FakeBin::new(&[]);
    let a = id_of(&session, "a.txt");

    let emptied = take_out(&mut session, &bin, &[a], false);

    assert_eq!(emptied.recycled, [a]);
    assert!(bin.holds("a.txt") && !lab.has_in_review("a.txt"));
    assert!(lab.has_in_review("b.txt") && lab.has_in_review("inventario.txt"));
    assert_eq!(session.store.freed_bytes().unwrap(), 5);
    assert_eq!(session.store.in_review().unwrap().len(), 1);
}

#[test]
fn the_last_thing_out_takes_its_folders_with_it() {
    let (lab, mut session) = lab_with_review(&["a.txt", "b.txt"]);
    let bin = FakeBin::new(&[]);
    let ids = [id_of(&session, "a.txt"), id_of(&session, "b.txt")];

    let emptied = take_out(&mut session, &bin, &ids, false);

    assert_eq!(emptied.recycled.len(), 2);
    assert!(!lab.has(swipesort_ops::REVIEW_FOLDER));
    assert_eq!(session.store.in_review().unwrap(), []);
}

#[test]
fn what_would_be_deleted_for_good_waits_for_a_second_yes() {
    let (lab, mut session) = lab_with_review(&["big.txt"]);
    let bin = FakeBin::new(&["big.txt"]);
    let big = id_of(&session, "big.txt");

    let emptied = take_out(&mut session, &bin, &[big], false);
    assert_eq!(emptied.would_be_deleted, [big]);
    assert!(lab.has_in_review("big.txt"));
    assert_eq!(session.store.freed_bytes().unwrap(), 0);

    let emptied = take_out(&mut session, &bin, &[big], true);
    assert_eq!(emptied.deleted, [big]);
    assert!(!lab.has_in_review("big.txt") && !bin.holds("big.txt"));
    assert_eq!(session.store.freed_bytes().unwrap(), 7);
}

#[test]
fn what_changed_in_review_is_not_touched() {
    let (lab, mut session) = lab_with_review(&["a.txt"]);
    let bin = FakeBin::new(&[]);
    let a = id_of(&session, "a.txt");
    fs::write(lab.disk.path(in_review("a.txt")), "something else").unwrap();

    let emptied = take_out(&mut session, &bin, &[a], true);

    assert_eq!(emptied.failed, [(a, Blocked::Changed)]);
    assert!(lab.has_in_review("a.txt") && !bin.holds("a.txt"));
}

#[test]
fn only_what_is_in_review_can_leave() {
    let lab = Lab::new();
    lab.disk.file("moved.txt", "x");
    let mut session = lab.session();
    session.decide("moved.txt", &to("Sorted/moved.txt"));
    let report = session.apply_all();
    let bin = FakeBin::new(&[]);

    let move_step = *report.completed.last().unwrap();
    let emptied = take_out(&mut session, &bin, &[move_step], true);

    assert_eq!(emptied.failed, [(move_step, Blocked::Missing)]);
    assert!(lab.has("Sorted/moved.txt"));
}

#[test]
fn what_left_review_cannot_be_undone() {
    let lab = Lab::new();
    lab.disk.file("a.txt", "a.txt");
    let mut session = lab.session();
    let decision = session.decide("a.txt", &Choice::SetAside);
    session.apply_all();
    let bin = FakeBin::new(&[]);
    let a = id_of(&session, "a.txt");
    take_out(&mut session, &bin, &[a], false);

    let report = session.engine().undo_decision(decision).unwrap().unwrap();

    assert_eq!(report.failed[0].1, Blocked::Missing);
    assert!(!lab.has("a.txt"));
}
