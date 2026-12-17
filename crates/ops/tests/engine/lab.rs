//! An invented disk with its database, and a disk that fails when it is told to.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use swipesort_domain::{
    Blocked, Choice, DecisionId, Location, ProtectedZones, Reach, RelativePath, Stamp, Timestamp,
    VolumeId, Zone, ZoneReason,
};
use swipesort_fixtures::{Node, Sandbox, Tree};
use swipesort_ops::{
    Disk, Engine, MountedVolumes, Plan, Planner, REVIEW_FOLDER, Report, WindowsDisk,
};
use swipesort_store::Store;
use tempfile::TempDir;

pub(crate) const DISK: VolumeId = VolumeId(7);
pub(crate) const BATCH: &str = "2026-01-02 03.04.05";

/// An invented disk and the folder of its database.
pub(crate) struct Lab {
    pub(crate) disk: Sandbox,
    data: TempDir,
}

impl Lab {
    pub(crate) fn new() -> Self {
        Self {
            disk: Sandbox::new(),
            data: TempDir::with_prefix("swipesort-data-").unwrap(),
        }
    }

    /// A disk with a bit of everything, and decisions that need every kind of step.
    pub(crate) fn with_a_full_batch() -> Self {
        let lab = Self::new();
        for path in [
            "Documents/Old/Deep/last.txt",
            "Documents/Old/draft.txt",
            "Documents/Old/notes.txt",
            "Documents/report.txt",
            "Kept/kept.txt",
            "Music/song.wav",
            "Pictures/Trip/a.jpg",
            "Pictures/Trip/b.jpg",
            "Pictures/a.jpg",
        ] {
            lab.disk.file(path, path);
        }
        let mut session = lab.session();
        for (path, choice) in [
            ("Documents/Old", Choice::SetAside),
            ("Documents/Old/draft.txt", to("Work/2026/draft.txt")),
            ("Kept", Choice::Keep),
            ("Music/song.wav", to("Work/song.wav")),
            ("Pictures/Trip", to("Trips/Trip")),
            ("Pictures/Trip/a.jpg", Choice::SetAside),
            ("Pictures/a.jpg", Choice::SetAside),
        ] {
            session.decide(path, &choice);
        }
        lab
    }

    /// A program working on this disk. Several can follow one another.
    pub(crate) fn session(&self) -> Session {
        Session::open(self.disk.root(), self.data())
    }

    pub(crate) fn data(&self) -> &Path {
        self.data.path()
    }

    /// What there is and where, without the dates and the text of the inventory,
    /// which are different in each disk.
    pub(crate) fn shape(&self) -> Shape {
        let content = |(path, node): (PathBuf, Node)| {
            let content = match node {
                Node::File { .. } if path.ends_with("inventario.txt") => Some(Vec::new()),
                Node::File { content, .. } => Some(content),
                Node::Folder | Node::Link { .. } => None,
            };
            (path, content)
        };
        self.disk.tree().into_iter().map(content).collect()
    }

    pub(crate) fn has(&self, path: &str) -> bool {
        self.disk.path(path).symlink_metadata().is_ok()
    }

    /// Whether the entry is in the review folder of the batch of the tests.
    pub(crate) fn has_in_review(&self, name: &str) -> bool {
        self.has(&in_review(name))
    }
}

pub(crate) type Shape = BTreeMap<PathBuf, Option<Vec<u8>>>;

pub(crate) struct Session {
    pub(crate) store: Store,
    pub(crate) zones: ProtectedZones,
    pub(crate) volumes: MountedVolumes,
    root: PathBuf,
}

impl Session {
    pub(crate) fn open(root: &Path, data: &Path) -> Self {
        Self {
            store: Store::open(data).unwrap(),
            zones: ProtectedZones::default(),
            volumes: MountedVolumes::new([(DISK, root.to_owned())]),
            root: root.to_owned(),
        }
    }

    pub(crate) fn protect(&mut self, folder: &str) {
        let folder = relative(folder).under(&self.root);
        self.zones.protect(Zone::new(
            &folder,
            Reach::Everything,
            ZoneReason::UserChoice,
        ));
    }

    /// Decides about something as it is now.
    pub(crate) fn decide(&mut self, path: impl AsRef<Path>, choice: &Choice) -> DecisionId {
        let path = RelativePath::new(path.as_ref()).unwrap();
        let item = self
            .planner()
            .scanner()
            .inspect(&path.under(&self.root))
            .unwrap();
        let source = Location { volume: DISK, path };
        self.store
            .record_decision(&source, &item.snapshot(), choice, Timestamp::now())
            .unwrap()
    }

    pub(crate) fn planner(&self) -> Planner<'_> {
        Planner::new(self.zones.clone(), &self.volumes).unwrap()
    }

    pub(crate) fn plan(&self) -> Plan {
        let decisions = self.store.pending_decisions().unwrap();
        self.planner().plan(&decisions, BATCH)
    }

    /// Why the plan leaves something out.
    pub(crate) fn reason_for(&self, path: &str) -> Option<Blocked> {
        let path = relative(path);
        let plan = self.plan();
        let mut rejected = plan.rejected.iter();
        rejected
            .find(|rejection| rejection.source.path == path)
            .map(|rejection| rejection.reason)
    }

    pub(crate) fn engine(&mut self) -> Engine<'_, WindowsDisk> {
        self.engine_on(WindowsDisk)
    }

    pub(crate) fn engine_on<D: Disk>(&mut self, disk: D) -> Engine<'_, D> {
        Engine::new(disk, &mut self.store, &self.zones, &self.volumes)
    }

    /// Carries out everything that is pending, and expects no objections.
    pub(crate) fn apply_all(&mut self) -> Report {
        let plan = self.plan();
        assert_eq!(plan.rejected, []);
        let report = self.engine().apply(&plan).unwrap();
        assert_eq!(report.failed, []);
        assert_eq!(report.inventory, None);
        report
    }
}

pub(crate) fn relative(path: &str) -> RelativePath {
    RelativePath::new(path).unwrap()
}

pub(crate) fn to(path: &str) -> Choice {
    Choice::Move { to: relative(path) }
}

pub(crate) fn in_review(name: &str) -> String {
    format!("{REVIEW_FOLDER}/{BATCH}/{name}")
}

/// Every file of a disk by its content, wherever it is.
pub(crate) fn contents(tree: &Tree) -> Vec<&[u8]> {
    let mut contents: Vec<_> = tree
        .iter()
        .filter(|(path, _)| !path.ends_with("inventario.txt"))
        .filter_map(|(_, node)| match node {
            Node::File { content, .. } => Some(content.as_slice()),
            Node::Folder | Node::Link { .. } => None,
        })
        .collect();
    contents.sort_unstable();
    contents
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    Before,
    After,
}

/// The real disk, with something that happens right before and after each call.
pub(crate) struct Watched<F> {
    calls: Cell<usize>,
    watch: F,
}

impl<F: Fn(usize, Moment) -> io::Result<()>> Watched<F> {
    pub(crate) fn new(watch: F) -> Self {
        Self {
            calls: Cell::new(0),
            watch,
        }
    }

    fn call<T>(&self, action: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let number = self.calls.replace(self.calls.get() + 1);
        (self.watch)(number, Moment::Before)?;
        let result = action()?;
        (self.watch)(number, Moment::After)?;
        Ok(result)
    }
}

impl<F: Fn(usize, Moment) -> io::Result<()>> Disk for Watched<F> {
    fn stamp(&self, path: &Path) -> io::Result<Option<Stamp>> {
        self.call(|| WindowsDisk.stamp(path))
    }

    fn goes_through_link(&self, path: &Path) -> io::Result<bool> {
        self.call(|| WindowsDisk.goes_through_link(path))
    }

    fn is_empty_folder(&self, folder: &Path) -> io::Result<bool> {
        self.call(|| WindowsDisk.is_empty_folder(folder))
    }

    fn create_folder(&self, folder: &Path) -> io::Result<()> {
        self.call(|| WindowsDisk.create_folder(folder))
    }

    fn remove_empty_folder(&self, folder: &Path) -> io::Result<()> {
        self.call(|| WindowsDisk.remove_empty_folder(folder))
    }

    fn relocate(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.call(|| WindowsDisk.relocate(from, to))
    }

    fn write_inventory(&self, folder: &Path, text: &str) -> io::Result<()> {
        self.call(|| WindowsDisk.write_inventory(folder, text))
    }

    fn remove_inventory(&self, folder: &Path) -> io::Result<()> {
        self.call(|| WindowsDisk.remove_inventory(folder))
    }
}

/// How many times a task calls the disk.
pub(crate) fn count_calls(task: impl FnOnce(&dyn Fn(usize, Moment) -> io::Result<()>)) -> usize {
    let calls = Cell::new(0);
    task(&|number, _| {
        calls.set(number + 1);
        Ok(())
    });
    calls.get()
}

/// Runs the checks with all the processors, because there are hundreds of them.
pub(crate) fn in_parallel(count: usize, check: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let workers = thread::available_parallelism().map_or(4, usize::from);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= count {
                        break;
                    }
                    check(number);
                }
            });
        }
    });
}
