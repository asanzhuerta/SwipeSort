//! A session: the cards of a folder, dealt as the window needs them while the
//! folder is still being looked at (RF-15), and what the user decides about them.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use serde::{Deserialize, Serialize};
use swipesort_domain::{
    Choice, Decision, DecisionId, Item, ItemKind, OperationState, PathKey, Snapshot, Timestamp,
    VolumeId,
};
use swipesort_ops::MountedVolumes;
use swipesort_scan::Scanner;
use ts_rs::TS;

use crate::category::Category;
use crate::deck::{Card, cards_of};
use crate::filters::Filters;
use crate::view::{CardId, millis};

/// What the session is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Mode {
    /// Everything that has not been decided yet.
    #[default]
    Sort,
    /// Only what was kept or left for later, to change one's mind (RF-07).
    Revisit,
}

/// When the session is done (RF-13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Goal {
    /// Until the folder is done.
    #[default]
    None,
    /// For some minutes.
    Minutes {
        /// How many.
        minutes: u32,
    },
    /// For some cards.
    Cards {
        /// How many.
        cards: u32,
    },
    /// Until this much has gone to review.
    Space {
        /// How many bytes.
        #[ts(type = "number")]
        bytes: u64,
    },
}

/// What the user did in the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Counts {
    /// Cards that stay.
    pub kept: u32,
    /// Cards that go to review.
    pub out: u32,
    /// Cards that move.
    pub moved: u32,
    /// Cards for later.
    pub later: u32,
    /// What goes to review.
    #[ts(type = "number")]
    pub out_bytes: u64,
    /// What moves.
    #[ts(type = "number")]
    pub moved_bytes: u64,
}

impl Counts {
    /// Cards decided.
    pub const fn cards(&self) -> u32 {
        self.kept + self.out + self.moved + self.later
    }

    fn add(&mut self, choice: &Choice, bytes: u64, sign: i8) {
        let change = |count: &mut u32| {
            *count = if sign > 0 {
                *count + 1
            } else {
                count.saturating_sub(1)
            };
        };
        let change_bytes = |total: &mut u64| {
            *total = if sign > 0 {
                *total + bytes
            } else {
                total.saturating_sub(bytes)
            };
        };
        match choice {
            Choice::Keep => change(&mut self.kept),
            Choice::Later => change(&mut self.later),
            Choice::SetAside => {
                change(&mut self.out);
                change_bytes(&mut self.out_bytes);
            }
            Choice::Move { .. } => {
                change(&mut self.moved);
                change_bytes(&mut self.moved_bytes);
            }
        }
    }
}

/// The last decision about each thing, to know what not to show again.
#[derive(Debug, Default)]
pub(crate) struct Seen(HashMap<(VolumeId, PathKey), (Decision, Option<OperationState>)>);

impl Seen {
    pub(crate) fn new(latest: Vec<(Decision, Option<OperationState>)>) -> Self {
        Self(
            latest
                .into_iter()
                .map(|entry| ((entry.0.source.volume, entry.0.source.path.key()), entry))
                .collect(),
        )
    }

    /// Whether an entry belongs in a session of this kind, started at `since`.
    fn wanted(
        &self,
        volume: VolumeId,
        key: &PathKey,
        now: &Snapshot,
        mode: Mode,
        since: Timestamp,
    ) -> bool {
        let previous = self.0.get(&(volume, key.clone()));
        match (mode, previous) {
            (Mode::Sort, None) => true,
            (Mode::Sort, Some((decision, state))) => match decision.choice {
                // It comes back only if it changed.
                Choice::Keep => decision.snapshot != *now,
                Choice::Later => decision.decided_at < since,
                // Waiting in a batch, it does not come back. What is here now
                // after the batch is something new, or something put back.
                Choice::SetAside | Choice::Move { .. } => matches!(
                    state,
                    Some(
                        OperationState::Verified | OperationState::Undone | OperationState::Failed
                    )
                ),
            },
            (Mode::Revisit, Some((decision, _))) => {
                matches!(decision.choice, Choice::Keep | Choice::Later)
            }
            (Mode::Revisit, None) => false,
        }
    }
}

/// What the scanning thread finds, in this order.
enum Found {
    /// The names of the folders, so that archives know whether they were extracted.
    FolderNames(HashSet<String>),
    /// All the files, at once, so that the evident groups can be made.
    Files(Vec<Item>),
    /// One folder, with everything it holds counted.
    Folder(Item),
    /// Something that could not be read.
    Problem,
}

/// Called when something new has been found, so that the window can ask for it.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// One folder being gone through. The first is the folder of the session; the
/// others are folders the user entered.
struct Level {
    folder: PathBuf,
    /// The card that was entered, so that leaving can count it.
    pool: Vec<CardId>,
    found: Option<Receiver<Found>>,
    stop: Arc<AtomicBool>,
    folders: HashSet<String>,
    kinds: HashMap<Category, u32>,
    total: u32,
    done: u32,
    hidden: u32,
    unreadable: u32,
}

impl Level {
    fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            pool: Vec::new(),
            found: None,
            stop: Arc::new(AtomicBool::new(false)),
            folders: HashSet::new(),
            kinds: HashMap::new(),
            total: 0,
            done: 0,
            hidden: 0,
            unreadable: 0,
        }
    }
}

/// A decision of this session that has not been applied, so Z can take it back.
#[derive(Debug, Clone)]
pub(crate) struct Taken {
    pub(crate) card: CardId,
    pub(crate) decisions: Vec<(DecisionId, Choice)>,
}

/// How far the session is, for the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Progress {
    /// The name of the folder of the session.
    pub folder: String,
    /// The folders entered from it, in order.
    pub inside: Vec<String>,
    /// Cards of the folder of the session.
    pub cards: u32,
    /// Of those, the ones already done.
    pub done: u32,
    /// Cards still to come where the user is now, with the filters.
    pub left: u32,
    /// Entries that are not shown: protected, or decided before.
    pub hidden: u32,
    /// Entries that could not be read.
    pub unreadable: u32,
    /// Whether the folder is still being looked at.
    pub scanning: bool,
    /// What the user did.
    pub counts: Counts,
    /// When the session started.
    #[ts(type = "number")]
    pub started_at: i64,
    /// What the session is for.
    pub goal: Goal,
    /// Whether it has been reached.
    pub goal_reached: bool,
    /// The filters in use.
    pub filters: Filters,
    /// What kind of session it is.
    pub mode: Mode,
    /// Whether Z has something to take back.
    pub can_undo: bool,
}

/// The cards of a folder and what has been done with them.
pub(crate) struct Session {
    pub(crate) folder: PathBuf,
    pub(crate) started_at: Timestamp,
    pub(crate) mode: Mode,
    pub(crate) filters: Filters,
    pub(crate) goal: Goal,
    pub(crate) counts: Counts,
    seen: Seen,
    volumes: MountedVolumes,
    next_id: u32,
    levels: Vec<Level>,
    level_of: HashMap<CardId, usize>,
    cards: HashMap<CardId, Card>,
    dealt: Vec<CardId>,
    returned: Vec<CardId>,
    taken: Vec<Taken>,
    pictures: HashMap<CardId, Vec<PathBuf>>,
    notify: Notify,
    make_scanner: Arc<dyn Fn() -> Option<Scanner> + Send + Sync>,
}

/// What a new session needs.
pub(crate) struct Start {
    pub(crate) folder: PathBuf,
    pub(crate) started_at: Timestamp,
    pub(crate) mode: Mode,
    pub(crate) filters: Filters,
    pub(crate) goal: Goal,
    pub(crate) counts: Counts,
    pub(crate) seen: Seen,
    pub(crate) volumes: MountedVolumes,
    pub(crate) notify: Notify,
    pub(crate) make_scanner: Arc<dyn Fn() -> Option<Scanner> + Send + Sync>,
}

impl Session {
    pub(crate) fn start(start: Start) -> Self {
        let mut session = Self {
            folder: start.folder.clone(),
            started_at: start.started_at,
            mode: start.mode,
            filters: start.filters,
            goal: start.goal,
            counts: start.counts,
            seen: start.seen,
            volumes: start.volumes,
            next_id: 1,
            levels: Vec::new(),
            level_of: HashMap::new(),
            cards: HashMap::new(),
            dealt: Vec::new(),
            returned: Vec::new(),
            taken: Vec::new(),
            pictures: HashMap::new(),
            notify: start.notify,
            make_scanner: start.make_scanner,
        };
        session.open_level(start.folder);
        session
    }

    fn open_level(&mut self, folder: PathBuf) {
        let mut level = Level::new(folder.clone());
        if let Some(scanner) = (self.make_scanner)() {
            let (send, receive) = mpsc::channel();
            level.found = Some(receive);
            let stop = Arc::clone(&level.stop);
            let notify = Arc::clone(&self.notify);
            thread::Builder::new()
                .name("session-scan".to_owned())
                .spawn(move || look_through(&folder, &scanner, &send, &stop, &notify))
                .ok();
        }
        self.levels.push(level);
    }

    /// Takes in what the scanning threads have found since the last call.
    fn absorb(&mut self) {
        for depth in 0..self.levels.len() {
            while let Some(receiver) = &self.levels[depth].found {
                match receiver.try_recv() {
                    Ok(found) => self.take_in(depth, found),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.levels[depth].found = None;
                        break;
                    }
                }
            }
        }
    }

    fn take_in(&mut self, depth: usize, found: Found) {
        let items = match found {
            Found::FolderNames(names) => {
                self.levels[depth].folders = names;
                return;
            }
            Found::Problem => {
                self.levels[depth].unreadable += 1;
                return;
            }
            Found::Files(files) => files,
            Found::Folder(item) => vec![item],
        };
        self.add_items(depth, items);
    }

    fn add_items(&mut self, depth: usize, items: Vec<Item>) {
        let mut wanted = Vec::new();
        for item in items {
            if self.belongs(&item) {
                wanted.push(item);
            } else {
                self.levels[depth].hidden += 1;
            }
        }
        let level = &mut self.levels[depth];
        for item in &wanted {
            if item.kind == ItemKind::File {
                *level.kinds.entry(Category::of(&item.path)).or_default() += 1;
            }
        }
        let cards = cards_of(wanted, &level.folders, Timestamp::now(), &mut self.next_id);
        for card in cards {
            level.pool.push(card.id);
            level.total += 1;
            self.level_of.insert(card.id, depth);
            self.cards.insert(card.id, card);
        }
    }

    fn belongs(&self, item: &Item) -> bool {
        if is_protected_itself(item) {
            return false;
        }
        let Some(place) = self.volumes.locate(&item.path) else {
            return false;
        };
        self.seen.wanted(
            place.volume,
            &place.path.key(),
            &item.snapshot(),
            self.mode,
            self.started_at,
        )
    }

    /// Gives the window up to `count` more cards, the best first.
    pub(crate) fn deal(&mut self, count: usize) -> Vec<CardId> {
        self.absorb();
        let mut dealt = Vec::new();
        while dealt.len() < count {
            match self.returned.pop().or_else(|| self.best_of_level()) {
                // Noted at once: a folder whose cards are on the table is not finished.
                Some(id) => {
                    self.dealt.push(id);
                    dealt.push(id);
                }
                None if self.close_finished_level() => {}
                None => break,
            }
        }
        dealt
    }

    fn best_of_level(&mut self) -> Option<CardId> {
        let level = self.levels.last_mut()?;
        let cards = &self.cards;
        let filters = &self.filters;
        let (index, _) = level
            .pool
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                cards
                    .get(id)
                    .is_some_and(|card| filters.allows(card.main()))
            })
            .min_by(|(_, one), (_, other)| cards[one].order(&cards[other]))?;
        Some(level.pool.swap_remove(index))
    }

    /// Leaves a folder that was entered once nothing is left in it.
    fn close_finished_level(&mut self) -> bool {
        let depth = self.levels.len() - 1;
        let level = &self.levels[depth];
        let busy = level.found.is_some()
            || self
                .dealt
                .iter()
                .any(|id| self.level_of.get(id) == Some(&depth));
        if depth == 0 || busy {
            return false;
        }
        self.levels.pop();
        true
    }

    /// The card, if the window has it.
    pub(crate) fn dealt_card(&self, id: CardId) -> Option<&Card> {
        self.dealt
            .contains(&id)
            .then(|| self.cards.get(&id))
            .flatten()
    }

    /// The pictures that the window can ask for, by number.
    pub(crate) fn picture(&self, id: CardId, number: usize) -> Option<&Path> {
        let card = self.dealt_card(id)?;
        if card.group.is_some() {
            return card.items.get(number).map(|item| item.path.as_path());
        }
        self.pictures.get(&id)?.get(number).map(PathBuf::as_path)
    }

    pub(crate) fn keep_pictures(&mut self, id: CardId, pictures: Vec<PathBuf>) {
        self.pictures.insert(id, pictures);
    }

    /// Notes what was decided about a card that the window had.
    pub(crate) fn settle(&mut self, id: CardId, decisions: Vec<(DecisionId, Choice)>) {
        self.dealt.retain(|dealt| *dealt != id);
        let Some(card) = self.cards.get(&id) else {
            return;
        };
        if let Some((_, choice)) = decisions.first() {
            self.counts.add(choice, card.bytes(), 1);
        }
        if let Some(level) = self
            .level_of
            .get(&id)
            .and_then(|depth| self.levels.get_mut(*depth))
        {
            level.done += 1;
        }
        self.taken.push(Taken {
            card: id,
            decisions,
        });
    }

    /// Takes back the last decision that has not been applied. The card comes
    /// back first.
    pub(crate) fn take_back(&mut self) -> Option<Taken> {
        let taken = self.taken.pop()?;
        if let Some(card) = self.cards.get(&taken.card)
            && let Some((_, choice)) = taken.decisions.first()
        {
            self.counts.add(choice, card.bytes(), -1);
        }
        let depth = self.level_of.get(&taken.card).copied();
        if let Some(level) = depth.and_then(|depth| self.levels.get_mut(depth)) {
            level.done = level.done.saturating_sub(1);
        }
        self.dealt.retain(|dealt| *dealt != taken.card);
        self.returned.push(taken.card);
        Some(taken)
    }

    /// After a batch is applied, its decisions can only be undone from the history.
    pub(crate) fn forget_taken(&mut self) {
        self.taken.clear();
    }

    /// The cards the window holds go back, so that it can ask again: after
    /// entering or leaving a folder, or changing the filters.
    pub(crate) fn take_back_dealt(&mut self) {
        for id in std::mem::take(&mut self.dealt) {
            if let Some(level) = self
                .level_of
                .get(&id)
                .and_then(|depth| self.levels.get_mut(*depth))
            {
                level.pool.push(id);
            }
        }
    }

    /// Goes into a folder, a project or a group, card by card (RF-17).
    pub(crate) fn enter(&mut self, id: CardId) -> bool {
        let Some(card) = self.dealt_card(id).cloned() else {
            return false;
        };
        self.dealt.retain(|dealt| *dealt != id);
        if let Some(level) = self
            .level_of
            .get(&id)
            .and_then(|depth| self.levels.get_mut(*depth))
        {
            level.done += 1;
        }
        self.take_back_dealt();
        if card.group.is_some() {
            let folder = card
                .main()
                .path
                .parent()
                .map(Path::to_owned)
                .unwrap_or_default();
            let mut level = Level::new(folder);
            level.folders = HashSet::new();
            self.levels.push(level);
            let depth = self.levels.len() - 1;
            // The pictures of the group, one by one. They are not grouped again.
            for item in card.items {
                let card = Card {
                    id: CardId(self.next_id),
                    easy: false,
                    items: vec![item],
                    group: None,
                };
                self.next_id += 1;
                let level = &mut self.levels[depth];
                level.pool.push(card.id);
                level.total += 1;
                self.level_of.insert(card.id, depth);
                self.cards.insert(card.id, card);
            }
        } else {
            self.open_level(card.main().path.clone());
        }
        true
    }

    /// Goes back to the folder above, leaving the rest of this one undecided.
    pub(crate) fn leave(&mut self) -> bool {
        if self.levels.len() < 2 {
            return false;
        }
        self.take_back_dealt();
        if let Some(level) = self.levels.pop() {
            level.stop.store(true, AtomicOrdering::Relaxed);
        }
        true
    }

    pub(crate) fn set_filters(&mut self, filters: Filters) {
        self.take_back_dealt();
        self.filters = filters;
    }

    /// How far the session is.
    pub(crate) fn progress(&mut self, now: Timestamp) -> Progress {
        self.absorb();
        let root = &self.levels[0];
        let here = self.levels.last().unwrap_or(root);
        let allowed = |id: &CardId| {
            self.cards
                .get(id)
                .is_some_and(|card| self.filters.allows(card.main()))
        };
        let left = here.pool.iter().filter(|id| allowed(id)).count()
            + self.dealt.len()
            + self.returned.len();
        let name_of = |path: &Path| {
            path.file_name().map_or_else(
                || crate::view::shown(path),
                |name| name.to_string_lossy().into_owned(),
            )
        };
        Progress {
            folder: name_of(&self.folder),
            inside: self.levels[1..]
                .iter()
                .map(|level| name_of(&level.folder))
                .collect(),
            cards: root.total,
            done: root.done,
            left: u32::try_from(left).unwrap_or(u32::MAX),
            hidden: root.hidden,
            unreadable: self.levels.iter().map(|level| level.unreadable).sum(),
            scanning: self.levels.iter().any(|level| level.found.is_some()),
            counts: self.counts,
            started_at: millis(self.started_at),
            goal: self.goal,
            goal_reached: self.goal_reached(now),
            filters: self.filters.clone(),
            mode: self.mode,
            can_undo: !self.taken.is_empty(),
        }
    }

    fn goal_reached(&self, now: Timestamp) -> bool {
        match self.goal {
            Goal::None => false,
            Goal::Minutes { minutes } => {
                let elapsed = (now.as_micros() - self.started_at.as_micros()) / 60_000_000;
                elapsed >= i64::from(minutes)
            }
            Goal::Cards { cards } => self.counts.cards() >= cards,
            Goal::Space { bytes } => self.counts.out_bytes >= bytes,
        }
    }

    /// Where the entries of the level of a card are, to explain the card.
    pub(crate) fn surroundings_of(
        &self,
        id: CardId,
    ) -> (&HashSet<String>, &HashMap<Category, u32>) {
        let level = self
            .level_of
            .get(&id)
            .and_then(|depth| self.levels.get(*depth))
            .unwrap_or(&self.levels[0]);
        (&level.folders, &level.kinds)
    }

    /// The folder of the session, where locations are told from.
    pub(crate) fn root(&self) -> &Path {
        &self.folder
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for level in &self.levels {
            level.stop.store(true, AtomicOrdering::Relaxed);
        }
    }
}

/// An entry that is itself protected, as opposed to one that holds something
/// protected: the scanner gives it no files and no folders of its own.
fn is_protected_itself(item: &Item) -> bool {
    item.contents.protected.is_some() && item.contents.files == 0 && item.contents.folders == 0
}

/// Looks at the entries of a folder: the names of the folders first, then the
/// files, which are quick, and then each folder with all it holds.
fn look_through(
    folder: &Path,
    scanner: &Scanner,
    send: &Sender<Found>,
    stop: &AtomicBool,
    notify: &Notify,
) {
    let Ok(entries) = fs::read_dir(folder) else {
        let _ = send.send(Found::Problem);
        notify();
        return;
    };
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    for entry in entries {
        let Ok(entry) = entry else {
            let _ = send.send(Found::Problem);
            continue;
        };
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.push(entry.path());
        } else {
            files.push(entry.path());
        }
    }
    let names = folders
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_lowercase())
        .collect();
    if send.send(Found::FolderNames(names)).is_err() {
        return;
    }
    let mut items = Vec::with_capacity(files.len());
    for path in files {
        if stop.load(AtomicOrdering::Relaxed) {
            return;
        }
        match scanner.inspect(&path) {
            Ok(item) => items.push(item),
            Err(_) => {
                let _ = send.send(Found::Problem);
            }
        }
    }
    if send.send(Found::Files(items)).is_err() {
        return;
    }
    notify();
    for path in folders {
        if stop.load(AtomicOrdering::Relaxed) {
            return;
        }
        let found = scanner.inspect(&path).map_or(Found::Problem, Found::Folder);
        if send.send(found).is_err() {
            return;
        }
        notify();
    }
}

/// Lets a test wait until the scanning threads are done.
#[cfg(test)]
pub(crate) fn wait_until_scanned(session: &mut Session) {
    for _ in 0..500 {
        session.absorb();
        if session.levels.iter().all(|level| level.found.is_none()) {
            return;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use swipesort_domain::{Location, ProtectedZones, RelativePath};
    use swipesort_fixtures::Sandbox;

    use super::*;
    use crate::test_items::file;

    const DISK: VolumeId = VolumeId(7);

    fn session_in(disk: &Sandbox, goal: Goal) -> Session {
        let root = disk.root().to_owned();
        let mut session = Session::start(Start {
            folder: root.clone(),
            started_at: Timestamp::now(),
            mode: Mode::Sort,
            filters: Filters::everything(),
            goal,
            counts: Counts::default(),
            seen: Seen::default(),
            volumes: MountedVolumes::new([(DISK, root)]),
            notify: Arc::new(|| {}),
            make_scanner: Arc::new(|| Scanner::new(ProtectedZones::default()).ok()),
        });
        wait_until_scanned(&mut session);
        session
    }

    fn names(session: &Session, ids: &[CardId]) -> Vec<String> {
        let mut names: Vec<String> = ids
            .iter()
            .map(|id| session.dealt_card(*id).unwrap().name())
            .collect();
        names.sort();
        names
    }

    fn id_of(session: &Session, ids: &[CardId], name: &str) -> CardId {
        *ids.iter()
            .find(|id| session.dealt_card(**id).unwrap().name() == name)
            .unwrap()
    }

    #[test]
    fn every_entry_of_the_folder_becomes_a_card() {
        let disk = Sandbox::new();
        disk.file("a.txt", "a");
        disk.file("b.bin", "bbbb");
        disk.file("sub/x.txt", "x");
        let mut session = disk_session(&disk);
        let dealt = session.deal(10);
        assert_eq!(names(&session, &dealt), ["a.txt", "b.bin", "sub"]);
        let progress = session.progress(Timestamp::now());
        assert_eq!((progress.cards, progress.left, progress.done), (3, 3, 0));
        assert!(!progress.scanning);
    }

    fn disk_session(disk: &Sandbox) -> Session {
        session_in(disk, Goal::None)
    }

    #[test]
    fn a_decision_taken_back_brings_its_card_first() {
        let disk = Sandbox::new();
        disk.file("a.txt", "a");
        disk.file("b.txt", "b");
        let mut session = disk_session(&disk);
        let first = session.deal(1)[0];
        session.settle(first, vec![(DecisionId(1), Choice::Keep)]);
        let progress = session.progress(Timestamp::now());
        assert_eq!((progress.counts.kept, progress.done), (1, 1));
        assert!(progress.can_undo);

        let taken = session.take_back().unwrap();
        assert_eq!(taken.card, first);
        assert_eq!(session.progress(Timestamp::now()).counts, Counts::default());
        assert_eq!(session.deal(1), [first]);
    }

    #[test]
    fn the_goal_is_reached_when_enough_is_decided() {
        let disk = Sandbox::new();
        disk.file("a.txt", "a");
        disk.file("b.txt", "b");
        disk.file("c.txt", "c");
        let mut session = session_in(&disk, Goal::Cards { cards: 2 });
        for id in session.deal(2) {
            assert!(!session.progress(Timestamp::now()).goal_reached);
            session.settle(id, vec![(DecisionId(1), Choice::Later)]);
        }
        assert!(session.progress(Timestamp::now()).goal_reached);
    }

    #[test]
    fn entering_a_folder_deals_what_it_holds_until_it_is_done() {
        let disk = Sandbox::new();
        disk.file("a.txt", "a");
        disk.file("sub/x.txt", "x");
        disk.file("sub/y.txt", "y");
        let mut session = disk_session(&disk);
        let dealt = session.deal(10);
        assert!(session.enter(id_of(&session, &dealt, "sub")));
        wait_until_scanned(&mut session);

        let inside = session.deal(10);
        assert_eq!(names(&session, &inside), ["x.txt", "y.txt"]);
        assert_eq!(session.progress(Timestamp::now()).inside, ["sub"]);
        for id in inside {
            session.settle(id, vec![(DecisionId(1), Choice::Keep)]);
        }
        // Nothing is left inside, so the deck goes back up by itself.
        let back = session.deal(10);
        assert_eq!(names(&session, &back), ["a.txt"]);
        assert_eq!(
            session.progress(Timestamp::now()).inside,
            Vec::<String>::new()
        );
    }

    #[test]
    fn leaving_a_folder_returns_to_the_cards_above() {
        let disk = Sandbox::new();
        disk.file("a.txt", "a");
        disk.file("sub/x.txt", "x");
        let mut session = disk_session(&disk);
        let dealt = session.deal(10);
        assert!(session.enter(id_of(&session, &dealt, "sub")));
        wait_until_scanned(&mut session);
        session.deal(10);

        assert!(session.leave());
        assert!(!session.leave());
        let back = session.deal(10);
        assert_eq!(names(&session, &back), ["a.txt"]);
    }

    #[test]
    fn filters_hide_cards_without_losing_them() {
        let disk = Sandbox::new();
        disk.file("a.jpg", "a");
        disk.file("b.txt", "b");
        let mut session = disk_session(&disk);
        session.set_filters(Filters {
            categories: vec![Category::Image],
            ..Filters::default()
        });
        let pictures = session.deal(10);
        assert_eq!(names(&session, &pictures), ["a.jpg"]);
        assert_eq!(session.progress(Timestamp::now()).left, 1);

        session.set_filters(Filters::everything());
        let all = session.deal(10);
        assert_eq!(names(&session, &all), ["a.jpg", "b.txt"]);
    }

    fn decided(choice: Choice, at: Timestamp, snapshot: Snapshot) -> Decision {
        Decision {
            id: DecisionId(1),
            source: Location {
                volume: DISK,
                path: RelativePath::new("a.txt").unwrap(),
            },
            snapshot,
            choice,
            decided_at: at,
        }
    }

    #[test]
    fn what_was_decided_comes_back_only_when_it_should() {
        let since = Timestamp::from_micros(5_000_000);
        let (before, after) = (Timestamp::from_micros(1), Timestamp::from_micros(9_000_000));
        let now = file("a.txt", 10, 1000).snapshot();
        let changed = file("a.txt", 20, 2000).snapshot();
        let key = RelativePath::new("a.txt").unwrap().key();
        let wanted = |decision: Decision, state: Option<OperationState>, mode: Mode| {
            Seen::new(vec![(decision, state)]).wanted(DISK, &key, &now, mode, since)
        };
        let sort = Mode::Sort;

        assert!(Seen::default().wanted(DISK, &key, &now, sort, since));
        assert!(!wanted(decided(Choice::Keep, before, now), None, sort));
        assert!(wanted(decided(Choice::Keep, before, changed), None, sort));
        assert!(wanted(decided(Choice::Later, before, now), None, sort));
        assert!(!wanted(decided(Choice::Later, after, now), None, sort));
        let out = || decided(Choice::SetAside, before, now);
        assert!(!wanted(out(), None, sort), "waiting in a batch");
        assert!(!wanted(out(), Some(OperationState::Planned), sort));
        assert!(
            wanted(out(), Some(OperationState::Undone), sort),
            "put back"
        );
        assert!(wanted(out(), Some(OperationState::Failed), sort));

        let revisit = Mode::Revisit;
        assert!(!Seen::default().wanted(DISK, &key, &now, revisit, since));
        assert!(wanted(decided(Choice::Keep, before, now), None, revisit));
        assert!(wanted(decided(Choice::Later, after, now), None, revisit));
        assert!(!wanted(out(), Some(OperationState::Verified), revisit));
    }
}
