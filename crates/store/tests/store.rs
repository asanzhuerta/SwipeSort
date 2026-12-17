//! The database, opened and closed as the program does.

#![allow(clippy::unwrap_used, reason = "these are tests")]

use std::path::Path;

use swipesort_domain::{
    Action, Blocked, Choice, EntryKind, ItemKind, Location, OperationState, ProjectKind, Purpose,
    RelativePath, Snapshot, Stamp, Timestamp, VolumeId, ZoneReason,
};
use swipesort_store::{NewOperation, Store, StoreError};
use tempfile::TempDir;

const DISK: VolumeId = VolumeId(0xF00D_CAFE);

fn at(micros: i64) -> Timestamp {
    Timestamp::from_micros(micros)
}

fn path(text: impl AsRef<Path>) -> RelativePath {
    RelativePath::new(text.as_ref()).unwrap()
}

fn place(text: impl AsRef<Path>) -> Location {
    Location {
        volume: DISK,
        path: path(text),
    }
}

fn snapshot(kind: ItemKind) -> Snapshot {
    let entry = EntryKind::from(kind);
    Snapshot {
        kind,
        stamp: Stamp {
            kind: entry,
            bytes: if entry == EntryKind::File { 9 } else { 0 },
            modified: at(-5),
            created: at(6),
        },
        files: 3,
        bytes: 9,
    }
}

fn relocation(from: &str, to: &str) -> NewOperation {
    NewOperation {
        volume: DISK,
        action: Action::Relocate {
            from: path(from),
            to: path(to),
            purpose: Purpose::SetAside,
            stamp: snapshot(ItemKind::File).stamp,
        },
        decision: None,
        undoes: None,
    }
}

fn new_store() -> (TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(&folder.path().join("data")).unwrap();
    (folder, store)
}

fn complete(store: &mut Store, operation: swipesort_domain::OperationId) {
    for state in [OperationState::Started, OperationState::Done] {
        store.advance(operation, state, at(2)).unwrap();
    }
    let operation = store.operation(operation).unwrap();
    store.verify(&operation, at(2)).unwrap();
}

#[test]
fn decisions_are_still_there_the_next_day() {
    let folder = tempfile::tempdir().unwrap();
    let kinds = [
        (ItemKind::File, Choice::Keep),
        (ItemKind::Folder, Choice::SetAside),
        (ItemKind::Link, Choice::Later),
        (
            ItemKind::Project(ProjectKind::Reaper),
            Choice::Move {
                to: path("Music/Song"),
            },
        ),
    ];
    let mut store = Store::open(folder.path()).unwrap();
    for (number, (kind, choice)) in kinds.iter().enumerate() {
        store
            .record_decision(&place(number.to_string()), &snapshot(*kind), choice, at(1))
            .unwrap();
    }
    drop(store);

    let decisions = Store::open(folder.path())
        .unwrap()
        .pending_decisions()
        .unwrap();

    let found: Vec<_> = decisions
        .iter()
        .map(|decision| (decision.snapshot, decision.choice.clone()))
        .collect();
    let expected: Vec<_> = kinds
        .into_iter()
        .map(|(kind, choice)| (snapshot(kind), choice))
        .collect();
    assert_eq!(found, expected);
    assert_eq!(decisions[0].source, place("0"));
    assert_eq!(decisions[0].decided_at, at(1));
}

#[test]
fn only_the_last_decision_about_something_counts() {
    let (_folder, mut store) = new_store();
    let file = snapshot(ItemKind::File);
    let mut decide = |choice| {
        store
            .record_decision(&place("a"), &file, &choice, at(1))
            .unwrap()
    };
    let first = decide(Choice::SetAside);
    let last = decide(Choice::Keep);

    let pending = store.pending_decisions().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, last);
    // The first one is still in the history.
    assert!(store.decision(first).unwrap().is_some());

    store.withdraw_decision(last, at(2)).unwrap();
    assert!(store.pending_decisions().unwrap().is_empty());
}

#[test]
fn an_applied_decision_is_not_pending_and_a_failed_one_is() {
    let (_folder, mut store) = new_store();
    let file = snapshot(ItemKind::File);
    for name in ["applied", "failed"] {
        store
            .record_decision(&place(name), &file, &Choice::SetAside, at(1))
            .unwrap();
    }
    let operations: Vec<_> = store
        .pending_decisions()
        .unwrap()
        .iter()
        .map(|decision| NewOperation {
            decision: Some(decision.id),
            ..relocation("a", "b")
        })
        .collect();
    let batch = store.create_batch("b", &operations, at(1)).unwrap();
    let journal = store.operations(batch).unwrap();
    complete(&mut store, journal[0].id);
    store.fail(journal[1].id, Blocked::InUse, at(2)).unwrap();

    let pending = store.pending_decisions().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].source, place("failed"));
}

#[test]
fn the_history_cannot_be_rewritten() {
    let (folder, mut store) = new_store();
    store
        .record_decision(&place("a"), &snapshot(ItemKind::File), &Choice::Keep, at(1))
        .unwrap();
    drop(store);
    let raw = rusqlite::Connection::open(folder.path().join("data/swipesort.db")).unwrap();
    assert!(raw.execute("UPDATE decisions SET volume = 0", []).is_err());
    assert!(raw.execute("DELETE FROM decisions", []).is_err());
}

#[test]
fn the_journal_remembers_every_detail() {
    let (_folder, mut store) = new_store();
    let operations = [
        NewOperation {
            volume: DISK,
            action: Action::CreateFolder {
                folder: path("new"),
            },
            decision: None,
            undoes: None,
        },
        relocation("a", "new/a"),
    ];
    let batch = store.create_batch("today", &operations, at(1)).unwrap();

    let journal = store.operations(batch).unwrap();
    for (stored, sent) in journal.iter().zip(&operations) {
        assert_eq!(stored.action, sent.action);
        assert_eq!(stored.volume, DISK);
        assert_eq!(stored.state, OperationState::Planned);
    }
    let reason = Blocked::Protected(ZoneReason::Cloud);
    store.fail(journal[1].id, reason, at(2)).unwrap();
    assert_eq!(
        store.operation(journal[1].id).unwrap().failure,
        Some(reason)
    );
}

#[test]
fn the_journal_does_not_skip_steps() {
    let (_folder, mut store) = new_store();
    let batch = store
        .create_batch("b", &[relocation("a", "b")], at(1))
        .unwrap();
    let id = store.operations(batch).unwrap()[0].id;

    let error = store.advance(id, OperationState::Done, at(2)).unwrap_err();

    assert!(matches!(error, StoreError::Transition { .. }), "{error}");
    assert_eq!(store.operation(id).unwrap().state, OperationState::Planned);
}

#[test]
fn undoing_marks_both_operations_at_once() {
    let (_folder, mut store) = new_store();
    let batch = store
        .create_batch("b", &[relocation("a", "b")], at(1))
        .unwrap();
    let original = store.operations(batch).unwrap()[0].id;
    complete(&mut store, original);
    store.close_batch(batch, at(3)).unwrap();
    assert!(store.open_batches().unwrap().is_empty());

    let undo = NewOperation {
        undoes: Some(original),
        ..relocation("b", "a")
    };
    store.extend_batch(batch, &[undo], at(4)).unwrap();
    assert_eq!(store.open_batches().unwrap().len(), 1);
    let undo = store.operations(batch).unwrap()[1].id;
    complete(&mut store, undo);

    assert_eq!(
        store.operation(undo).unwrap().state,
        OperationState::Verified
    );
    assert_eq!(
        store.operation(original).unwrap().state,
        OperationState::Undone
    );
}

#[test]
fn a_database_from_the_future_is_left_alone() {
    let (folder, store) = new_store();
    drop(store);
    let data = folder.path().join("data");
    let raw = rusqlite::Connection::open(data.join("swipesort.db")).unwrap();
    raw.execute_batch("PRAGMA user_version = 99").unwrap();
    drop(raw);

    let error = Store::open(&data).unwrap_err();
    assert!(
        matches!(error, StoreError::TooNew { found: 99, .. }),
        "{error}"
    );
}

#[test]
fn a_folder_that_cannot_be_used_is_an_error_with_its_path() {
    let (folder, store) = new_store();
    drop(store);
    // There is already a file where the folder should be.
    let error = Store::open(&folder.path().join("data/swipesort.db")).unwrap_err();
    assert!(error.to_string().contains("swipesort.db"), "{error}");
}

#[cfg(windows)]
#[test]
fn names_that_are_not_unicode_survive() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let (_folder, mut store) = new_store();
    let source = place(OsString::from_wide(&[0x61, 0xD83C, 0x62]));
    store
        .record_decision(&source, &snapshot(ItemKind::File), &Choice::Keep, at(1))
        .unwrap();
    assert_eq!(store.pending_decisions().unwrap()[0].source, source);
}
