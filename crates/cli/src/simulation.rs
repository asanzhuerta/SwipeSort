use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use swipesort_domain::{
    Blocked, Choice, Decision, DecisionId, Item, ProtectedZones, RelativePath, Timestamp,
};
use swipesort_ops::{MountedVolumes, Plan, Planner, REVIEW_FOLDER, batch_label};

use crate::text;

/// What SwipeSort sees in a folder, and what would happen if everything in it
/// were set aside.
#[derive(Debug)]
pub(crate) struct Simulation {
    pub(crate) folder: PathBuf,
    pub(crate) at: Timestamp,
    /// The entries of the folder, the biggest first.
    pub(crate) items: Vec<Item>,
    /// Why each entry that could not be set aside stays, in the order of `items`.
    pub(crate) staying: Vec<(PathBuf, Blocked)>,
    /// How many steps the journal would have.
    pub(crate) steps: usize,
    /// Folders that would have to be created.
    pub(crate) new_folders: usize,
    /// Where it would go, if anything goes.
    pub(crate) review_folder: Option<PathBuf>,
}

impl Simulation {
    /// Looks at `folder` and plans to set aside each of its entries. It only
    /// reads: the plan is not saved anywhere and nothing carries it out.
    pub(crate) fn run(
        folder: &Path,
        zones: ProtectedZones,
        volumes: &MountedVolumes,
    ) -> Result<Self, String> {
        let at = Timestamp::now();
        let planner = Planner::new(zones, volumes).map_err(|error| text::scan_error(&error))?;
        let mut items = planner
            .scanner()
            .scan(folder)
            .map_err(|error| text::scan_error(&error))?;
        items.sort_by(|one, other| {
            let size = |item: &Item| item.contents.bytes;
            size(other)
                .cmp(&size(one))
                .then_with(|| one.path.cmp(&other.path))
        });

        let mut staying = BTreeMap::new();
        let mut decisions = Vec::new();
        for (number, item) in items.iter().enumerate() {
            let id = DecisionId(i64::try_from(number).unwrap_or(i64::MAX));
            match volumes.locate(&item.path) {
                Some(source) => decisions.push(Decision {
                    id,
                    source,
                    snapshot: item.snapshot(),
                    choice: Choice::SetAside,
                    decided_at: at,
                }),
                None => {
                    staying.insert(id, Blocked::DiskMissing);
                }
            }
        }
        let label = batch_label(at);
        let plan = planner.plan(&decisions, &label);
        for rejection in &plan.rejected {
            staying.insert(rejection.decision, rejection.reason);
        }

        Ok(Self {
            folder: folder.to_owned(),
            at,
            staying: staying
                .into_iter()
                .filter_map(|(id, reason)| {
                    let item = items.get(usize::try_from(id.0).ok()?)?;
                    Some((item.path.clone(), reason))
                })
                .collect(),
            steps: plan.operations.len(),
            new_folders: count_new_folders(&plan),
            review_folder: review_folder(&plan, volumes, &label),
            items,
        })
    }

    /// The entries that would be set aside.
    pub(crate) fn leaving(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|item| !self.staying.iter().any(|(path, _)| *path == item.path))
    }
}

fn count_new_folders(plan: &Plan) -> usize {
    let is_new_folder = |step: &&swipesort_ops::NewOperation| {
        matches!(step.action, swipesort_domain::Action::CreateFolder { .. })
    };
    plan.operations.iter().filter(is_new_folder).count()
}

fn review_folder(plan: &Plan, volumes: &MountedVolumes, label: &str) -> Option<PathBuf> {
    let step = plan.operations.first()?;
    let root = volumes.root_of(step.volume)?;
    let folder = RelativePath::new(REVIEW_FOLDER).ok()?.join(label).ok()?;
    Some(folder.under(root))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use swipesort_domain::{ItemKind, ProjectKind, Reach, VolumeId, Zone, ZoneReason};
    use swipesort_fixtures::Sandbox;

    use super::*;

    fn simulate(disk: &Sandbox, zones: ProtectedZones) -> Simulation {
        let volumes = MountedVolumes::new([(VolumeId(1), disk.root().to_owned())]);
        Simulation::run(disk.root(), zones, &volumes).unwrap()
    }

    #[test]
    fn it_tells_what_there_is_and_changes_nothing() {
        let disk = Sandbox::new();
        disk.file("big.bin", vec![0; 3000]);
        disk.file("song/song.rpp", "x");
        disk.file("song/take.wav", vec![0; 1000]);
        disk.file("small.txt", "x");
        let before = disk.tree();

        let simulation = simulate(&disk, ProtectedZones::default());

        assert_eq!(disk.tree(), before);
        let kinds: Vec<_> = simulation.items.iter().map(|item| item.kind).collect();
        let expected = [
            ItemKind::File,
            ItemKind::Project(ProjectKind::Reaper),
            ItemKind::File,
        ];
        assert_eq!(kinds, expected);
        assert_eq!(simulation.staying, []);
        assert_eq!(simulation.leaving().count(), 3);
        // The review folder and the one of the batch, and then one step each.
        assert_eq!((simulation.steps, simulation.new_folders), (5, 2));
        let review = simulation.review_folder.unwrap();
        assert!(review.starts_with(disk.path(REVIEW_FOLDER)));
    }

    #[test]
    fn it_tells_why_something_would_stay() {
        let disk = Sandbox::new();
        disk.file("mine/a.txt", "x");
        disk.file("free.txt", "x");
        let mut zones = ProtectedZones::default();
        zones.protect(Zone::new(
            &disk.path("mine"),
            Reach::Everything,
            ZoneReason::UserChoice,
        ));

        let simulation = simulate(&disk, zones);

        let reason = Blocked::Protected(ZoneReason::UserChoice);
        assert_eq!(simulation.staying, [(disk.path("mine"), reason)]);
        assert_eq!(simulation.leaving().count(), 1);
    }

    #[test]
    fn what_is_already_in_review_is_left_alone() {
        let disk = Sandbox::new();
        disk.file(format!("{REVIEW_FOLDER}/old/a.txt"), "x");
        let simulation = simulate(&disk, ProtectedZones::default());
        let reason = Blocked::Protected(ZoneReason::Review);
        assert_eq!(simulation.staying, [(disk.path(REVIEW_FOLDER), reason)]);
        assert_eq!(simulation.steps, 0);
        assert_eq!(simulation.review_folder, None);
    }
}
