//! Rules that must hold for any disk and any decisions.

use std::path::PathBuf;

use proptest::prelude::*;
use proptest::sample::{Index, select};
use swipesort_domain::{Choice, DecisionId, RelativePath};

use crate::lab::{Lab, contents};

/// Few names, so that they clash often.
fn name() -> impl Strategy<Value = &'static str> {
    select(vec!["a", "A", "b.txt", "B.txt", "c d", "ñ"])
}

fn path() -> impl Strategy<Value = PathBuf> {
    prop::collection::vec(name(), 1..4).prop_map(|names| names.into_iter().collect())
}

fn choice() -> impl Strategy<Value = Choice> {
    prop_oneof![
        3 => Just(Choice::SetAside),
        3 => path().prop_map(|path| Choice::Move { to: RelativePath::new(path).unwrap() }),
        1 => Just(Choice::Keep),
        1 => Just(Choice::Later),
    ]
}

/// A disk with those files, as far as they fit, and decisions about some entries.
fn lab(files: &[PathBuf], choices: &[(Index, Choice)]) -> (Lab, Vec<DecisionId>) {
    let lab = Lab::new();
    for (number, file) in files.iter().enumerate() {
        let path = lab.disk.path(file);
        let fits = path.ancestors().skip(1).all(|folder| !folder.is_file()) && !path.exists();
        if fits {
            lab.disk.file(file, number.to_string());
        }
    }
    let entries: Vec<_> = lab.disk.tree().into_keys().collect();
    let mut session = lab.session();
    let decisions = choices
        .iter()
        .map(|(index, choice)| session.decide(index.get(&entries), choice))
        .collect();
    (lab, decisions)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn applying_loses_nothing_and_undoing_leaves_no_trace(
        files in prop::collection::vec(path(), 1..12),
        choices in prop::collection::vec((any::<Index>(), choice()), 1..8),
    ) {
        let (lab, _) = lab(&files, &choices);
        let before = lab.disk.tree();
        let mut session = lab.session();
        let plan = session.plan();

        let report = session.engine().apply(&plan).unwrap();
        // Nobody else touches the disk, so what the plan accepts must be possible.
        prop_assert_eq!(report.failed, []);
        let after = lab.disk.tree();
        prop_assert_eq!(contents(&after), contents(&before));

        let report = session.engine().undo_batch(report.batch).unwrap();
        prop_assert_eq!(report.failed, []);
        prop_assert_eq!(lab.disk.tree(), before);
    }

    #[test]
    fn undoing_one_by_one_in_any_order_ends_the_same(
        files in prop::collection::vec(path(), 1..12),
        choices in prop::collection::vec((any::<Index>(), choice()), 1..8),
        order in Just((0..8usize).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let (lab, decisions) = lab(&files, &choices);
        let before = lab.disk.tree();
        let mut session = lab.session();
        let plan = session.plan();
        session.engine().apply(&plan).unwrap();

        // Something may have to wait for its folder, so one round may not be enough.
        for _ in 0..decisions.len() {
            for decision in order.iter().filter_map(|index| decisions.get(*index)) {
                session.engine().undo_decision(*decision).unwrap();
            }
        }
        prop_assert_eq!(lab.disk.tree(), before);
    }
}
