use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;

use swipesort_domain::{
    Action, Blocked, Choice, Decision, DecisionId, EntryKind, Item, ItemKind, Location,
    NotRelative, PathKey, ProtectedZones, Purpose, RelativePath, Stamp, VolumeId,
};
use swipesort_scan::{ScanError, Scanner};
use swipesort_store::NewOperation;

use crate::disk::{Disk, WindowsDisk, blocked_by};
use crate::review;
use crate::volumes::MountedVolumes;

/// What would happen to the disk, for the user to accept or correct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Name of the batch and of its folder in review.
    pub label: String,
    /// The steps, in order.
    pub operations: Vec<NewOperation>,
    /// What will not be done, and why.
    pub rejected: Vec<Rejection>,
}

/// A decision that cannot be carried out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    /// The decision.
    pub decision: DecisionId,
    /// What it was about.
    pub source: Location,
    /// Why not.
    pub reason: Blocked,
}

/// Compares decisions with the real disk. It only reads.
#[derive(Debug)]
pub struct Planner<'a> {
    scanner: Scanner,
    volumes: &'a MountedVolumes,
}

impl<'a> Planner<'a> {
    /// A planner that respects those zones. What is already in review is also left
    /// alone: it is not something to sort.
    pub fn new(mut zones: ProtectedZones, volumes: &'a MountedVolumes) -> Result<Self, ScanError> {
        for zone in review::zones(volumes) {
            zones.protect(zone);
        }
        let scanner = Scanner::new(zones)?;
        Ok(Self { scanner, volumes })
    }

    /// The scanner whose items the decisions are about.
    pub fn scanner(&self) -> &Scanner {
        &self.scanner
    }

    /// Prepares the steps that carry out `decisions`. It needs all the decisions
    /// in force, also what is kept, so that discarding a folder does not take away
    /// something the user wanted to keep.
    pub fn plan(&self, decisions: &[Decision], label: &str) -> Plan {
        let mut by_volume: BTreeMap<VolumeId, Vec<&Decision>> = BTreeMap::new();
        for decision in decisions {
            let volume = decision.source.volume;
            by_volume.entry(volume).or_default().push(decision);
        }

        let volumes: Vec<_> = by_volume.keys().copied().collect();
        let label = self.free_label(&volumes, label);
        let mut operations = Vec::new();
        let mut rejected = Vec::new();
        for (volume, decisions) in by_volume {
            let outcome = self.volumes.root_of(volume).map(|root| {
                let draft = VolumeDraft::new(self, volume, root, &label, &decisions);
                draft.map(VolumeDraft::complete)
            });
            match outcome {
                Some(Ok((steps, refusals))) => {
                    operations.extend(steps);
                    rejected.extend(refusals);
                }
                Some(Err(_)) => rejected.extend(reject_all(&decisions, Blocked::Unclear)),
                None => rejected.extend(reject_all(&decisions, Blocked::DiskMissing)),
            }
        }
        Plan {
            label,
            operations,
            rejected,
        }
    }

    /// A label whose review folder does not exist yet in any of those disks.
    fn free_label(&self, volumes: &[VolumeId], label: &str) -> String {
        let is_free = |label: &String| {
            let Ok(folder) = review::batch_folder(label) else {
                return false;
            };
            volumes
                .iter()
                .filter_map(|volume| self.volumes.root_of(*volume))
                .all(|root| matches!(WindowsDisk.stamp(&folder.under(root)), Ok(None)))
        };
        std::iter::once(label.to_owned())
            .chain((2..100).map(|number| format!("{label} ({number})")))
            .find(is_free)
            .unwrap_or_else(|| label.to_owned())
    }
}

fn reject_all(decisions: &[&Decision], reason: Blocked) -> Vec<Rejection> {
    decisions
        .iter()
        .filter(|decision| is_departure(decision))
        .map(|decision| Rejection {
            decision: decision.id,
            source: decision.source.clone(),
            reason,
        })
        .collect()
}

fn is_departure(decision: &Decision) -> bool {
    matches!(decision.choice, Choice::SetAside | Choice::Move { .. })
}

/// The plan of one disk while it is being prepared.
struct VolumeDraft<'p> {
    planner: &'p Planner<'p>,
    volume: VolumeId,
    root: &'p Path,
    batch_folder: RelativePath,
    /// What leaves, the deepest first: a file leaves its folder before the folder.
    departures: Vec<(&'p Decision, PathKey)>,
    /// What the user keeps, or has left for later.
    staying: Vec<(&'p RelativePath, PathKey)>,
    /// What should leave and cannot.
    stuck: Vec<PathKey>,
    /// Places that something in this plan will take.
    taken: BTreeSet<PathKey>,
    /// Folders that this plan will create.
    created: BTreeSet<PathKey>,
    operations: Vec<NewOperation>,
    rejected: Vec<Rejection>,
}

impl<'p> VolumeDraft<'p> {
    fn new(
        planner: &'p Planner<'p>,
        volume: VolumeId,
        root: &'p Path,
        label: &str,
        decisions: &[&'p Decision],
    ) -> Result<Self, NotRelative> {
        let batch_folder = review::batch_folder(label)?;
        let (departures, staying): (Vec<&Decision>, Vec<&Decision>) = decisions
            .iter()
            .copied()
            .partition(|decision| is_departure(decision));
        let mut departures: Vec<_> = departures
            .into_iter()
            .map(|decision| (decision, decision.source.path.key()))
            .collect();
        departures.sort_by_key(|(_, key)| std::cmp::Reverse(key.depth()));

        Ok(Self {
            planner,
            volume,
            root,
            taken: [review::INVENTORY_NAME, review::INVENTORY_DRAFT]
                .into_iter()
                .map(|name| batch_folder.join(name).map(|path| path.key()))
                .collect::<Result<_, _>>()?,
            batch_folder,
            departures,
            staying: staying
                .into_iter()
                .map(|decision| (&decision.source.path, decision.source.path.key()))
                .collect(),
            stuck: Vec::new(),
            created: BTreeSet::new(),
            operations: Vec::new(),
            rejected: Vec::new(),
        })
    }

    fn complete(mut self) -> (Vec<NewOperation>, Vec<Rejection>) {
        for (decision, source) in self.departures.clone() {
            match self.prepare(decision, &source) {
                Ok((to, purpose, stamp)) => self.add(decision, to, purpose, stamp),
                Err(reason) => {
                    self.stuck.push(source);
                    self.rejected.push(Rejection {
                        decision: decision.id,
                        source: decision.source.clone(),
                        reason,
                    });
                }
            }
        }
        (self.operations, self.rejected)
    }

    fn prepare(
        &self,
        decision: &Decision,
        source: &PathKey,
    ) -> Result<(RelativePath, Purpose, Stamp), Blocked> {
        if self.stuck.iter().any(|stuck| stuck.is_strictly_in(source)) {
            return Err(Blocked::ContainsBlocked);
        }
        let item = self.check_source(decision)?;
        match &decision.choice {
            Choice::Move { to } => {
                check_move_is_harmless(&item)?;
                self.check_destination(source, to)?;
                Ok((to.clone(), Purpose::Move, item.stamp))
            }
            Choice::SetAside | Choice::Keep | Choice::Later => {
                self.check_nothing_kept_inside(source)?;
                let to = self.place_in_review(&decision.source.path)?;
                self.check_folder_can_hold(&to)?;
                Ok((to, Purpose::SetAside, item.stamp))
            }
        }
    }

    /// What is on the disk now, if it is still what the user decided about and
    /// Windows lets it go.
    fn check_source(&self, decision: &Decision) -> Result<Item, Blocked> {
        let path = decision.source.path.under(self.root);
        if let Some(conflict) = self.planner.scanner.zones().conflict(&path) {
            return Err(conflict.into());
        }
        check_direct(&path)?;
        let item = self
            .planner
            .scanner
            .inspect(&path)
            .map_err(|error| match error {
                ScanError::Read { source, .. } => blocked_by(&source),
                ScanError::Protected { reason, .. } => Blocked::Protected(reason),
                ScanError::Start(_) => Blocked::Unclear,
            })?;
        if let Some(reason) = item.contents.protected {
            return Err(match item.stamp.kind {
                EntryKind::Folder => Blocked::ContainsProtected(reason),
                EntryKind::File | EntryKind::Link => Blocked::Protected(reason),
            });
        }
        if item.contents.unreadable > 0 {
            return Err(Blocked::Unreadable);
        }
        if item.snapshot() != decision.snapshot {
            return Err(Blocked::Changed);
        }
        swipesort_windows::check_relocatable(&path).map_err(|error| blocked_by(&error))?;
        Ok(item)
    }

    fn check_destination(&self, source: &PathKey, to: &RelativePath) -> Result<(), Blocked> {
        let target = to.key();
        if target == *source {
            return Err(Blocked::AlreadyThere);
        }
        if target.is_in(source) {
            return Err(Blocked::IntoItself);
        }
        let mut leaving = self.departures.iter().map(|(_, leaving)| leaving);
        if leaving.any(|leaving| target.is_strictly_in(leaving)) {
            return Err(Blocked::DestinationLeaving);
        }
        let path = to.under(self.root);
        if let Some(reason) = self.planner.scanner.zones().guarding(&path) {
            return Err(Blocked::Protected(reason));
        }
        check_direct(&path)?;
        self.check_folder_can_hold(to)?;
        if self.is_taken(&target, &path)? {
            return Err(Blocked::NameTaken);
        }
        Ok(())
    }

    /// Discarding a folder must not take away what the user keeps inside it. What
    /// was kept once and no longer exists does not count.
    fn check_nothing_kept_inside(&self, source: &PathKey) -> Result<(), Blocked> {
        let still_inside = self
            .staying
            .iter()
            .filter(|(_, kept)| kept.is_strictly_in(source))
            .any(|(path, _)| !matches!(WindowsDisk.stamp(&path.under(self.root)), Ok(None)));
        if still_inside {
            return Err(Blocked::ContainsKept);
        }
        Ok(())
    }

    /// The closest folder that exists on the way must be a folder, not a file.
    fn check_folder_can_hold(&self, to: &RelativePath) -> Result<(), Blocked> {
        for folder in to.ancestors() {
            match WindowsDisk.stamp(&folder.under(self.root)) {
                Ok(None) => {}
                Ok(Some(stamp)) if stamp.kind == EntryKind::Folder => return Ok(()),
                Ok(Some(_)) => return Err(Blocked::NameTaken),
                Err(error) => return Err(blocked_by(&error)),
            }
        }
        Ok(())
    }

    /// A place in the folder of this batch, with another name if it is repeated.
    fn place_in_review(&self, source: &RelativePath) -> Result<RelativePath, Blocked> {
        let name: OsString = source.as_path().file_name().unwrap_or_default().to_owned();
        for name in review::names_for(&name) {
            let place = self.batch_folder.join(name).map_err(|_| Blocked::Unclear)?;
            if !self.taken.contains(&place.key()) {
                return Ok(place);
            }
        }
        Err(Blocked::NameTaken)
    }

    /// Whether there is something at `target`, or will be when this plan is done.
    fn is_taken(&self, target: &PathKey, path: &Path) -> Result<bool, Blocked> {
        let clashes = |other: &PathKey| target.is_in(other) || other.is_in(target);
        if self.created.contains(target) || self.taken.iter().any(clashes) {
            return Ok(true);
        }
        WindowsDisk
            .stamp(path)
            .map(|stamp| stamp.is_some())
            .map_err(|error| blocked_by(&error))
    }

    fn add(&mut self, decision: &Decision, to: RelativePath, purpose: Purpose, stamp: Stamp) {
        for folder in missing_folders(&WindowsDisk, &to, self.root) {
            if self.created.insert(folder.key()) {
                self.operations.push(NewOperation {
                    volume: self.volume,
                    action: Action::CreateFolder { folder },
                    decision: None,
                    undoes: None,
                });
            }
        }
        self.taken.insert(to.key());
        self.operations.push(NewOperation {
            volume: self.volume,
            action: Action::Relocate {
                from: decision.source.path.clone(),
                to,
                purpose,
                stamp,
            },
            decision: Some(decision.id),
            undoes: None,
        });
    }
}

fn check_direct(path: &Path) -> Result<(), Blocked> {
    match WindowsDisk.goes_through_link(path) {
        Ok(false) => Ok(()),
        Ok(true) => Err(Blocked::ThroughLink),
        Err(error) => Err(blocked_by(&error)),
    }
}

/// Until SwipeSort can look for who depends on something, it does not move what
/// usually breaks: projects, folders that hold them, and links (RN-04). Setting
/// them aside is allowed, because it is what the user asked for.
fn check_move_is_harmless(item: &Item) -> Result<(), Blocked> {
    let is_fragile = matches!(item.kind, ItemKind::Project(_) | ItemKind::Link);
    if is_fragile || item.contents.projects > 0 {
        return Err(Blocked::RiskNotChecked);
    }
    Ok(())
}

/// The folders that have to be created for `path` to have where to go, from the
/// outermost to the innermost.
pub(crate) fn missing_folders(
    disk: &impl Disk,
    path: &RelativePath,
    root: &Path,
) -> Vec<RelativePath> {
    let mut missing: Vec<_> = path
        .ancestors()
        .take_while(|folder| matches!(disk.stamp(&folder.under(root)), Ok(None)))
        .collect();
    missing.reverse();
    missing
}
