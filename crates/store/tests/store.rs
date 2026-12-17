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
    assert_eq!(store.pending_decisions().unwrap(), []);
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
fn the_latest_decisions_say_how_they_ended() {
    let (_folder, mut store) = new_store();
    let file = snapshot(ItemKind::File);
    let withdrawn = store
        .record_decision(&place("withdrawn"), &file, &Choice::Keep, at(1))
        .unwrap();
    store.withdraw_decision(withdrawn, at(2)).unwrap();
    store
        .record_decision(&place("waiting"), &file, &Choice::Later, at(1))
        .unwrap();
    let applied = store
        .record_decision(&place("applied"), &file, &Choice::SetAside, at(1))
        .unwrap();
    let operation = NewOperation {
        decision: Some(applied),
        ..relocation("applied", "elsewhere")
    };
    let batch = store.create_batch("b", &[operation], at(1)).unwrap();
    let operation = store.operations(batch).unwrap()[0].id;
    complete(&mut store, operation);

    let latest = store.latest_decisions().unwrap();

    let found: Vec<_> = latest
        .iter()
        .map(|(decision, state)| (decision.source.clone(), *state))
        .collect();
    assert_eq!(
        found,
        [
            (place("waiting"), None),
            (place("applied"), Some(OperationState::Verified)),
        ]
    );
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
    assert_eq!(store.open_batches().unwrap(), []);

    let undo = NewOperation {
        undoes: Some(original),
        ..relocation("b", "a")
    };
    let undo = store.extend_batch(batch, &[undo], at(4)).unwrap()[0].id;
    assert_eq!(store.open_batches().unwrap().len(), 1);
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

/// Decides to set aside `name` and carries it out to the review folder.
fn set_aside(store: &mut Store, name: &str, when: i64) -> swipesort_domain::OperationId {
    let decision = store
        .record_decision(
            &place(name),
            &snapshot(ItemKind::Folder),
            &Choice::SetAside,
            at(when),
        )
        .unwrap();
    let operation = NewOperation {
        decision: Some(decision),
        ..relocation(name, &format!("SwipeSort-Revisión\\lote\\{name}"))
    };
    let batch = store
        .create_batch(&format!("lote {name}"), &[operation], at(when))
        .unwrap();
    let operation = store.operations(batch).unwrap()[0].id;
    complete(store, operation);
    operation
}

#[test]
fn what_leaves_review_is_counted_as_freed() {
    let (_folder, mut store) = new_store();
    let first = set_aside(&mut store, "one", 1);
    set_aside(&mut store, "two", 2);

    let before: Vec<_> = store.in_review().unwrap();
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].operation.id, first);
    assert_eq!(
        (before[0].kind, before[0].bytes, before[0].files),
        (ItemKind::Folder, 9, 3)
    );
    assert_eq!(before[0].batch_label, "lote one");
    assert_eq!(store.freed_bytes().unwrap(), 0);

    store.record_trashed(first, false, at(9)).unwrap();

    let after = store.in_review().unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].batch_label, "lote two");
    assert_eq!(store.freed_bytes().unwrap(), 9);
    assert!(store.record_trashed(first, true, at(10)).is_err());
}

#[test]
fn the_oldest_thing_in_review_is_known() {
    let (_folder, mut store) = new_store();
    assert_eq!(store.oldest_in_review().unwrap(), None);
    let first = set_aside(&mut store, "one", 1);
    set_aside(&mut store, "two", 5);
    assert_eq!(store.oldest_in_review().unwrap(), Some(at(2)));
    store.record_trashed(first, false, at(9)).unwrap();
    assert_eq!(store.oldest_in_review().unwrap(), Some(at(2)));
}

#[test]
fn the_history_tells_how_each_decision_ended() {
    let (_folder, mut store) = new_store();
    let file = snapshot(ItemKind::File);
    let kept = store
        .record_decision(&place("kept"), &file, &Choice::Keep, at(1))
        .unwrap();
    let moved = Choice::Move {
        to: path("somewhere\\kept"),
    };
    let changed = store
        .record_decision(&place("kept"), &file, &moved, at(2))
        .unwrap();
    store.withdraw_decision(changed, at(3)).unwrap();
    let trashed = set_aside(&mut store, "gone", 4);
    store.record_trashed(trashed, true, at(9)).unwrap();

    let history = store.history(None).unwrap();

    let summary: Vec<_> = history
        .iter()
        .map(|entry| {
            (
                entry.decision.choice.clone(),
                entry.withdraws,
                entry.state,
                entry.trashed,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                Choice::SetAside,
                false,
                Some(OperationState::Verified),
                true
            ),
            (moved.clone(), true, None, false),
            (moved, false, None, false),
            (Choice::Keep, false, None, false),
        ]
    );
    assert_eq!(history[3].decision.id, kept);
    assert_eq!(store.history(Some(1)).unwrap().len(), 1);
}
