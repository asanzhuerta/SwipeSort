//! The program dies at every possible point, and the disk always recovers.
//!
//! Each test starts itself again as another process, which dies without warning
//! when it is told to. Nothing in memory survives, as in a power cut: only the
//! journal and the disk.

use std::env;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio, exit};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use swipesort_domain::{BatchId, Choice};

use crate::lab::{Lab, Moment, Session, Shape, Watched, count_calls, in_parallel};

const BATCH: BatchId = BatchId(1);
/// How the process ends when it is cut, to tell it from a failure.
const CUT: i32 = 86;

const ROOT: &str = "SWIPESORT_TEST_ROOT";
const DATA: &str = "SWIPESORT_TEST_DATA";
const TASK: &str = "SWIPESORT_TEST_TASK";
const POINT: &str = "SWIPESORT_TEST_POINT";

/// What the process is doing when it dies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Task {
    Apply,
    Undo,
    /// What the program does when it starts after a cut, and the user goes on.
    Resume,
    /// The same, but the user goes back.
    GoBack,
}

impl Task {
    const ALL: [Self; 4] = [Self::Apply, Self::Undo, Self::Resume, Self::GoBack];

    fn run<F>(self, session: &mut Session, watch: F)
    where
        F: Fn(usize, Moment) -> std::io::Result<()>,
    {
        let plan = (self == Self::Apply).then(|| session.plan());
        let mut engine = session.engine_on(Watched::new(watch));
        match (self, plan) {
            (Self::Apply, Some(plan)) => {
                engine.apply(&plan).unwrap();
            }
            (Self::Undo, _) => {
                engine.undo_batch(BATCH).unwrap();
            }
            (Self::Resume, _) => {
                for cut in engine.recover().unwrap() {
                    engine.resume(cut.batch).unwrap();
                }
            }
            (Self::GoBack | Self::Apply, _) => {
                for cut in engine.recover().unwrap() {
                    engine.undo_batch(cut.batch).unwrap();
                }
            }
        }
    }
}

/// The process that dies. It does nothing when it runs with the other tests.
#[test]
#[ignore = "the other tests start it"]
fn the_process_that_dies() {
    let Ok(root) = env::var(ROOT) else { return };
    let data = env::var(DATA).unwrap();
    let task = env::var(TASK).unwrap();
    let task = Task::ALL[task.parse::<usize>().unwrap()];
    let point: Option<usize> = env::var(POINT).ok().map(|point| point.parse().unwrap());
    let mut session = Session::open(&PathBuf::from(root), &PathBuf::from(data));
    task.run(&mut session, |call, moment| {
        if Some(point_of(call, moment)) == point {
            exit(CUT);
        }
        Ok(())
    });
}

/// Each call to the disk has two points to be cut at: before and after.
fn point_of(call: usize, moment: Moment) -> usize {
    call * 2 + usize::from(moment == Moment::After)
}

fn start(lab: &Lab, task: Task, point: Option<usize>) -> Child {
    let position = Task::ALL.iter().position(|other| *other == task).unwrap();
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["cuts::the_process_that_dies", "--exact", "--ignored"])
        .env(ROOT, lab.disk.root())
        .env(DATA, lab.data())
        .env(TASK, position.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(point) = point {
        command.env(POINT, point.to_string());
    }
    command.spawn().unwrap()
}

/// Runs a task in another process that dies at `point`.
fn cut(lab: &Lab, task: Task, point: usize) {
    let output = start(lab, task, Some(point)).wait_with_output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(CUT),
        "{task:?} {point}: {errors}"
    );
}

/// How many points a task has to be cut at.
fn points(lab: &Lab, task: Task) -> usize {
    2 * count_calls(|watch| task.run(&mut lab.session(), watch))
}

/// How the disk of the full batch is when nothing goes wrong.
fn expected() -> Shape {
    let lab = Lab::with_a_full_batch();
    lab.session().apply_all();
    lab.shape()
}

fn finish(lab: &Lab, task: Task) {
    let mut session = lab.session();
    task.run(&mut session, |_, _| Ok(()));
    assert_eq!(session.store.open_batches().unwrap(), []);
}

#[test]
fn applying_can_be_cut_at_any_point_and_go_on() {
    let expected = expected();
    let points = points(&Lab::with_a_full_batch(), Task::Apply);
    assert!(points > 100, "{points}");
    in_parallel(points, |point| {
        let lab = Lab::with_a_full_batch();
        cut(&lab, Task::Apply, point);
        finish(&lab, Task::Resume);
        assert_eq!(lab.shape(), expected, "cut at {point}");
    });
}

#[test]
fn applying_can_be_cut_at_any_point_and_go_back() {
    let points = points(&Lab::with_a_full_batch(), Task::Apply);
    in_parallel(points, |point| {
        let lab = Lab::with_a_full_batch();
        let before = lab.disk.tree();
        cut(&lab, Task::Apply, point);
        finish(&lab, Task::GoBack);
        assert_eq!(lab.disk.tree(), before, "cut at {point}");
    });
}

#[test]
fn undoing_can_be_cut_at_any_point() {
    let applied = || {
        let lab = Lab::with_a_full_batch();
        let before = lab.disk.tree();
        lab.session().apply_all();
        (lab, before)
    };
    let points = points(&applied().0, Task::Undo);
    in_parallel(points, |point| {
        // Both ways of ending, taking turns from one call to the next.
        let ending = [Task::Resume, Task::GoBack][point / 2 % 2];
        let (lab, before) = applied();
        cut(&lab, Task::Undo, point);
        finish(&lab, ending);
        // Going on finishes the step it was at. The rest needs to be asked again.
        lab.session().engine().undo_batch(BATCH).unwrap();
        assert_eq!(lab.disk.tree(), before, "cut at {point}, then {ending:?}");
    });
}

/// The light goes off, comes back, and goes off again while recovering.
#[test]
fn recovering_can_be_cut_too() {
    let expected = expected();
    let first_points = points(&Lab::with_a_full_batch(), Task::Apply);
    // Not all the pairs: one first cut out of nine, and from each a few second ones.
    in_parallel(first_points / 9, |number| {
        let first = number * 9 + number % 9;
        for ending in [Task::Resume, Task::GoBack] {
            let cut_once = || {
                let lab = Lab::with_a_full_batch();
                let before = lab.disk.tree();
                cut(&lab, Task::Apply, first);
                (lab, before)
            };
            let second_points = points(&cut_once().0, ending);
            for second in (number % 17..second_points).step_by(17) {
                let (lab, before) = cut_once();
                cut(&lab, ending, second);
                finish(&lab, ending);
                let context = format!("cut at {first} and at {second}, {ending:?}");
                if ending == Task::Resume {
                    assert_eq!(lab.shape(), expected, "{context}");
                } else {
                    lab.session().engine().undo_batch(BATCH).unwrap();
                    assert_eq!(lab.disk.tree(), before, "{context}");
                }
            }
        }
    });
}

/// Windows kills the process from outside at moments nobody has chosen, also in
/// the middle of writing to the database.
#[test]
fn being_killed_at_any_time_is_not_a_problem_either() {
    const FILES: usize = 40;
    const KILLS: u32 = 60;
    let prepared = || {
        let lab = Lab::new();
        let mut session = lab.session();
        for number in 0..FILES {
            let path = format!("folder {}/{number}.txt", number % 5);
            lab.disk.file(&path, &path);
            session.decide(path, &Choice::SetAside);
        }
        lab
    };
    let whole = {
        let lab = prepared();
        let started = Instant::now();
        assert!(start(&lab, Task::Apply, None).wait().unwrap().success());
        started.elapsed()
    };

    let cut_short = AtomicUsize::new(0);
    in_parallel(usize::try_from(KILLS).unwrap(), |number| {
        let lab = prepared();
        let before = lab.disk.tree();
        let mut child = start(&lab, Task::Apply, None);
        let wait = whole * u32::try_from(number).unwrap() / KILLS;
        thread::sleep(wait.max(Duration::from_millis(1)));
        child.kill().unwrap();
        child.wait().unwrap();

        let mut session = lab.session();
        let interrupted = session.engine().recover().unwrap();
        cut_short.fetch_add(interrupted.len(), Ordering::Relaxed);
        if session.store.batch(BATCH).is_ok() {
            session.engine().undo_batch(BATCH).unwrap();
        }
        assert_eq!(session.store.open_batches().unwrap(), []);
        assert_eq!(lab.disk.tree(), before, "killed after {wait:?}");
    });
    // Otherwise this test would not be testing anything.
    assert!(cut_short.into_inner() > 0);
}
