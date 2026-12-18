//! Everything the window can ask for. The window holds one `App` and calls it
//! from one request at a time.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use swipesort_domain::{
    Choice, Decision, DecisionId, Item, ItemKind, Location, ProtectedZones, RelativePath, Timestamp,
};
use swipesort_ops::{Engine, Interrupted, WindowsDisk, with_review};
use swipesort_scan::{Scanner, canonical};
use swipesort_store::Store;
use ts_rs::TS;

use crate::cards::{
    Lens, Placement, describe, fits, locks, place_in, places, search_folders, suggestion_for,
};
use crate::deck::Card;
use crate::error::AppError;
use crate::filters::Filters;
use crate::learning::Learning;
use crate::naming::named_in;
use crate::places::{Disks, Place, PlaceKind, is_disk_root, place, places_of};
use crate::preview::{PreviewKind, kind_of_file, runs_something, text_excerpt};
use crate::records::FailedRow;
use crate::session::{Counts, Goal, Mode, Notify, Progress, Seen, Session, Start};
use crate::settings::{self, Settings, Warning};
use crate::view::{CardId, CardView, Lock, ZoneName, millis, shown};

/// Name of the file where a session waits to be resumed (RF-14).
const SESSION_FILE: &str = "sesion.json";

/// The start of a session, as the window asks for it.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionRequest {
    /// One of the places of the start screen.
    pub place: u32,
    /// What to show.
    pub filters: Filters,
    /// When it is done.
    pub goal: Goal,
    /// What it is for.
    pub mode: Mode,
}

/// What the user decided about a card.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Verdict {
    /// It stays.
    Keep,
    /// To review. A project asks twice, so the window says it asked.
    Out {
        /// The user confirmed it.
        confirmed: bool,
    },
    /// To the proposed folder, or to one of the folders of destinations.
    Move {
        /// A folder from the folder of destinations; `None` for the proposal.
        folder: Option<String>,
        /// The name the user wrote for it there; `None` keeps its own.
        name: Option<String>,
        /// The user accepted another name, if its own was taken.
        confirmed: bool,
    },
    /// It stays in its folder, with the name the user wrote.
    Rename {
        /// The new name.
        name: String,
    },
    /// Next session.
    Later,
}

/// Where the session is and how the batch is going: the answer to most requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct State {
    /// The session, if there is one.
    pub progress: Option<Progress>,
    /// The batch.
    pub batch: BatchState,
}

/// How full the batch is (RF-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BatchState {
    /// Decisions waiting to be applied.
    pub decided: u32,
    /// How many make a batch.
    pub size: u32,
}

/// What Z took back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Undone {
    /// The card that comes back, to show it first.
    pub card: Option<CardView>,
    /// Where the session is now.
    pub state: State,
}

/// What the start screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Welcome {
    /// Folders and disks.
    pub places: Vec<Place>,
    /// A session that was left halfway.
    pub resume: Option<Resume>,
    /// Batches that a cut left halfway.
    pub interrupted: Vec<InterruptedBatch>,
    /// What the review folders hold.
    pub review: crate::records::ReviewTotals,
    /// Settings that were not valid and were replaced.
    pub warnings: Vec<Warning>,
    /// The settings in use.
    pub settings: Settings,
    /// The batch.
    pub batch: BatchState,
}

/// A session that can be resumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Resume {
    /// Its folder.
    pub folder: String,
    /// What was done.
    pub counts: Counts,
    /// When it started.
    #[ts(type = "number")]
    pub started_at: i64,
}

/// A batch that was cut by a power cut or a crash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InterruptedBatch {
    /// Its number.
    #[ts(type = "number")]
    pub batch: i64,
    /// Steps not taken yet.
    pub waiting: u32,
    /// Steps on a disk that is not connected.
    pub unreachable: u32,
}

/// A folder of the destinations, for the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DestinationView {
    /// The folder from the folder of destinations; send it back to move there.
    pub folder: String,
    /// The whole path.
    pub full: String,
    /// Its key in the picker, 1 to 9.
    pub key: Option<u8>,
    /// Whether it exists already. If not, it will be created.
    pub exists: bool,
}

/// A session saved to be resumed.
#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    folder: PathBuf,
    started_at: i64,
    mode: Mode,
    filters: Filters,
    goal: Goal,
    counts: Counts,
}

/// SwipeSort without its window.
pub struct App {
    pub(crate) data: PathBuf,
    pub(crate) store: Store,
    pub(crate) settings: Settings,
    pub(crate) warnings: Vec<Warning>,
    pub(crate) disks: Disks,
    pub(crate) places: Vec<(Place, PathBuf)>,
    pub(crate) session: Option<Session>,
    pub(crate) learning: Learning,
    pub(crate) interrupted: Vec<Interrupted>,
    /// What stays or waits, decided since the last batch: it needs no step,
    /// but the summary lists it so that it can be corrected.
    pub(crate) unapplied: Vec<DecisionId>,
    /// What could not be done in the last batch, for its screen and its export.
    pub(crate) last_failed: Vec<FailedRow>,
    notify: Notify,
}

impl App {
    /// The folder of the data: next to the program, or `SWIPESORT_DATA`.
    pub fn data_folder() -> PathBuf {
        if let Some(folder) = std::env::var_os("SWIPESORT_DATA") {
            return PathBuf::from(folder);
        }
        std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(|folder| folder.join("datos")))
            .unwrap_or_else(|| PathBuf::from("datos"))
    }

    /// Opens the data and finishes what a cut left halfway. Nothing is moved:
    /// the journal is compared with the disk.
    pub fn open(data: &Path, notify: Notify) -> Result<Self, AppError> {
        let store = Store::open(data)?;
        let data = canonical(data)?;
        let (settings, warnings) = Settings::load(&data);
        let disks = Disks::connected(&settings, &own_folders(&data))?;
        let mut app = Self {
            data,
            store,
            settings,
            warnings,
            disks,
            places: Vec::new(),
            session: None,
            learning: Learning::default(),
            interrupted: Vec::new(),
            unapplied: Vec::new(),
            last_failed: Vec::new(),
            notify,
        };
        app.interrupted = app.engine().recover()?;
        app.relearn()?;
        app.list_places();
        Ok(app)
    }

    pub(crate) fn engine(&mut self) -> Engine<'_, WindowsDisk> {
        Engine::new(
            WindowsDisk,
            &mut self.store,
            &self.disks.zones,
            &self.disks.mounted,
        )
    }

    fn relearn(&mut self) -> Result<(), AppError> {
        let mut learning = Learning::default();
        for (decision, _) in self.store.latest_decisions()? {
            learning.note(&decision.source, decision.snapshot.kind, &decision.choice);
        }
        self.learning = learning;
        Ok(())
    }

    fn list_places(&mut self) {
        let chosen: Vec<_> = self
            .places
            .iter()
            .filter(|(place, _)| place.kind == PlaceKind::Folder)
            .cloned()
            .collect();
        let mut places = Vec::new();
        for (kind, name, path) in places_of(&self.disks) {
            let id = u32::try_from(places.len()).unwrap_or(u32::MAX);
            places.push((place(id, kind, name, &path, &self.disks), path));
        }
        for (mut chosen, path) in chosen {
            chosen.id = u32::try_from(places.len()).unwrap_or(u32::MAX);
            places.push((chosen, path));
        }
        self.places = places;
    }

    /// What the start screen shows. The disks are looked at again.
    pub fn welcome(&mut self) -> Result<Welcome, AppError> {
        self.disks = Disks::connected(&self.settings, &own_folders(&self.data))?;
        self.list_places();
        let resume = self.saved().map(|saved| Resume {
            folder: shown(&saved.folder),
            counts: saved.counts,
            started_at: saved.started_at / 1000,
        });
        Ok(Welcome {
            places: self.places.iter().map(|(place, _)| place.clone()).collect(),
            resume,
            interrupted: self
                .interrupted
                .iter()
                .filter(|cut| cut.waiting > 0 || cut.unreachable > 0)
                .map(|cut| InterruptedBatch {
                    batch: cut.batch.0,
                    waiting: u32::try_from(cut.waiting).unwrap_or(u32::MAX),
                    unreachable: u32::try_from(cut.unreachable).unwrap_or(u32::MAX),
                })
                .collect(),
            review: self.review_totals()?,
            warnings: self.warnings.clone(),
            settings: self.settings.clone(),
            batch: self.batch_state()?,
        })
    }

    /// Adds a folder the user chose in the dialog of Windows.
    pub fn add_place(&mut self, folder: &Path) -> Result<Place, AppError> {
        let path = canonical(folder)?;
        if let Some((place, _)) = self.places.iter().find(|(_, known)| *known == path) {
            return Ok(place.clone());
        }
        let name = path
            .file_name()
            .map_or_else(|| shown(&path), |name| name.to_string_lossy().into_owned());
        let id = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        let kind = if is_disk_root(&path, &self.disks) {
            PlaceKind::Disk
        } else {
            PlaceKind::Folder
        };
        let new = place(id, kind, name, &path, &self.disks);
        self.places.push((new.clone(), path));
        Ok(new)
    }

    /// Starts a session in one of the places.
    pub fn start(&mut self, request: SessionRequest) -> Result<State, AppError> {
        let folder = self
            .places
            .iter()
            .find(|(place, _)| place.id == request.place)
            .map(|(_, path)| path.clone())
            .ok_or(AppError::UnknownPlace)?;
        self.begin(Saved {
            folder,
            started_at: Timestamp::now().as_micros(),
            mode: request.mode,
            filters: request.filters,
            goal: request.goal,
            counts: Counts::default(),
        })
    }

    /// Goes back to the session that was left halfway.
    pub fn resume(&mut self) -> Result<State, AppError> {
        let saved = self.saved().ok_or(AppError::NoSession)?;
        self.begin(saved)
    }

    fn begin(&mut self, saved: Saved) -> Result<State, AppError> {
        let folder = canonical(&saved.folder)?;
        let zones = with_review(self.disks.zones.clone(), &self.disks.mounted);
        if let Some(reason) = zones.guarding_content(&folder) {
            return Err(AppError::Protected(ZoneName::from(reason)));
        }
        let make_scanner = Arc::new(move || Scanner::new(zones.clone()).ok());
        self.session = Some(Session::start(Start {
            folder,
            started_at: Timestamp::from_micros(saved.started_at),
            mode: saved.mode,
            filters: saved.filters,
            goal: saved.goal,
            counts: saved.counts,
            seen: Seen::new(self.store.latest_decisions()?),
            volumes: self.disks.mounted.clone(),
            notify: Arc::clone(&self.notify),
            make_scanner,
        }));
        self.save_session();
        self.state()
    }

    /// Ends the session, and tells what was done in it (RF-91).
    pub fn end(&mut self) -> Result<Option<Counts>, AppError> {
        let counts = self.session.take().map(|session| session.counts);
        let file = self.data.join(SESSION_FILE);
        #[allow(
            clippy::disallowed_methods,
            reason = "it is a file of SwipeSort, in its data folder"
        )]
        match fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        Ok(counts)
    }

    fn saved(&self) -> Option<Saved> {
        let text = fs::read_to_string(self.data.join(SESSION_FILE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Notes the session so that it can be resumed. If it cannot be written,
    /// the session goes on: only resuming it would be lost.
    fn save_session(&self) {
        let Some(session) = &self.session else {
            return;
        };
        let saved = Saved {
            folder: session.folder.clone(),
            started_at: session.started_at.as_micros(),
            mode: session.mode,
            filters: session.filters.clone(),
            goal: session.goal,
            counts: session.counts,
        };
        if let Ok(text) = serde_json::to_string_pretty(&saved) {
            #[allow(
                clippy::disallowed_methods,
                reason = "it is a file of SwipeSort, in its data folder"
            )]
            let _ = fs::write(self.data.join(SESSION_FILE), text);
        }
    }

    fn session(&mut self) -> Result<&mut Session, AppError> {
        self.session.as_mut().ok_or(AppError::NoSession)
    }

    /// Where the session is, and how the batch is going.
    pub fn state(&mut self) -> Result<State, AppError> {
        let batch = self.batch_state()?;
        let progress = self
            .session
            .as_mut()
            .map(|session| session.progress(Timestamp::now()));
        Ok(State { progress, batch })
    }

    /// The next cards, ready to be drawn.
    pub fn deal(&mut self, count: u32) -> Result<Vec<CardView>, AppError> {
        let count = usize::try_from(count).unwrap_or(1).min(10);
        let ids = self.session()?.deal(count);
        ids.into_iter().map(|id| self.view(id)).collect()
    }

    fn view(&self, id: CardId) -> Result<CardView, AppError> {
        self.with_lens(|session, lens| {
            let card = session.dealt_card(id).ok_or(AppError::UnknownCard)?;
            let (folders, kinds) = session.surroundings_of(id);
            Ok(describe(card, folders, kinds, lens))
        })?
    }

    /// Runs `look` with what is needed to describe the cards of the session.
    fn with_lens<R>(&self, look: impl FnOnce(&Session, &Lens<'_>) -> R) -> Result<R, AppError> {
        let session = self.session.as_ref().ok_or(AppError::NoSession)?;
        let root = self.destination_root();
        let located = root
            .as_ref()
            .and_then(|root| self.disks.mounted.locate(root));
        let lens = Lens {
            root: session.root(),
            volumes: &self.disks.mounted,
            places: places(located.as_ref(), &self.settings.themes, &self.learning),
            destinations: root.as_deref(),
            now: Timestamp::now(),
        };
        Ok(look(session, &lens))
    }

    /// The folder where the themes are: the one in the settings, or Documents.
    pub(crate) fn destination_root(&self) -> Option<PathBuf> {
        let root = self
            .settings
            .destination_root
            .clone()
            .or_else(|| swipesort_windows::UserFolder::Documents.path())?;
        canonical(&root).ok()
    }

    /// Notes the decision about a card. Nothing changes on the disk until the
    /// batch is applied.
    pub fn decide(&mut self, id: CardId, verdict: &Verdict) -> Result<State, AppError> {
        let card = self
            .session
            .as_ref()
            .and_then(|session| session.dealt_card(id))
            .cloned()
            .ok_or(AppError::UnknownCard)?;
        let choices = self.choices_for(&card, verdict)?;
        let now = Timestamp::now();
        let mut decisions = Vec::new();
        for (item, choice) in choices {
            let source = self
                .disks
                .mounted
                .locate(&item.path)
                .ok_or(AppError::UnknownCard)?;
            let decision = self
                .store
                .record_decision(&source, &item.snapshot(), &choice, now)?;
            self.learning.note(&source, item.kind, &choice);
            if matches!(choice, Choice::Keep | Choice::Later) {
                self.unapplied.push(decision);
            }
            decisions.push((decision, choice));
        }
        self.session()?.settle(id, decisions);
        self.save_session();
        self.state()
    }

    /// What each entry of the card gets, once the verdict is checked.
    fn choices_for(&self, card: &Card, verdict: &Verdict) -> Result<Vec<(Item, Choice)>, AppError> {
        let each = |choice: Choice| {
            Ok(card
                .items
                .iter()
                .map(|item| (item.clone(), choice.clone()))
                .collect())
        };
        match verdict {
            Verdict::Keep => each(Choice::Keep),
            Verdict::Later => each(Choice::Later),
            Verdict::Out { confirmed } => {
                let (_, out_lock) = locks(card, None, None, &self.disks.mounted);
                if let Some(lock) = out_lock {
                    return Err(AppError::Locked(lock));
                }
                if matches!(card.main().kind, ItemKind::Project(_)) && !confirmed {
                    return Err(AppError::NeedsConfirmation);
                }
                each(Choice::SetAside)
            }
            Verdict::Move {
                folder,
                name: Some(name),
                ..
            } => self.named_move(card, folder.as_deref(), name),
            Verdict::Move {
                folder,
                name: None,
                confirmed,
            } => self.moves_for(card, folder.as_deref(), *confirmed),
            Verdict::Rename { name } => self.named_move_to(card, None, name),
        }
    }

    /// One entry, to a folder with the name the user wrote.
    fn named_move(
        &self,
        card: &Card,
        folder: Option<&str>,
        name: &str,
    ) -> Result<Vec<(Item, Choice)>, AppError> {
        let target = folder.map_or_else(
            || self.proposed_folder(card),
            |folder| self.destination_folder(folder),
        )?;
        self.named_move_to(card, Some(&target), name)
    }

    /// One entry with the name the user wrote, in `folder` or, without one, in
    /// its own folder. A group has no single name, so it cannot get one.
    fn named_move_to(
        &self,
        card: &Card,
        folder: Option<&Location>,
        name: &str,
    ) -> Result<Vec<(Item, Choice)>, AppError> {
        let [item] = card.items.as_slice() else {
            return Err(AppError::InvalidName);
        };
        let (move_lock, _) = locks(card, None, None, &self.disks.mounted);
        if let Some(lock) = move_lock {
            return Err(AppError::Locked(lock));
        }
        let here = self
            .disks
            .mounted
            .locate(&item.path)
            .ok_or(AppError::UnknownCard)?;
        if folder.is_some_and(|folder| folder.volume != here.volume) {
            return Err(AppError::Locked(Lock::OtherDisk));
        }
        let root = self
            .disks
            .mounted
            .root_of(here.volume)
            .ok_or(AppError::UnknownCard)?;
        let to = named_in(folder, &here, name, root)?;
        Ok(vec![(item.clone(), Choice::Move { to })])
    }

    fn moves_for(
        &self,
        card: &Card,
        folder: Option<&str>,
        confirmed: bool,
    ) -> Result<Vec<(Item, Choice)>, AppError> {
        let target = folder.map_or_else(
            || self.proposed_folder(card),
            |folder| self.destination_folder(folder),
        )?;
        let (move_lock, _) = locks(card, None, None, &self.disks.mounted);
        if let Some(lock) = move_lock {
            return Err(AppError::Locked(lock));
        }
        let mut choices = Vec::new();
        for item in &card.items {
            let here = self
                .disks
                .mounted
                .locate(&item.path)
                .ok_or(AppError::UnknownCard)?;
            if here.volume != target.volume {
                return Err(AppError::Locked(Lock::OtherDisk));
            }
            let to = match place_in(item, &target, &self.disks.mounted) {
                Some(Placement::Free(to)) => to,
                Some(Placement::Renamed(to)) if confirmed => to,
                Some(Placement::Renamed(_)) => return Err(AppError::NeedsConfirmation),
                Some(Placement::Identical) => return Err(AppError::Locked(Lock::AlreadyThere)),
                None => return Err(AppError::InvalidDestination),
            };
            choices.push((item.clone(), Choice::Move { to }));
        }
        Ok(choices)
    }

    /// The folder SwipeSort proposed for the card.
    fn proposed_folder(&self, card: &Card) -> Result<Location, AppError> {
        let found = self
            .with_lens(|_, lens| suggestion_for(card, lens))?
            .ok_or(AppError::InvalidDestination)?;
        Ok(Location {
            volume: found.volume,
            path: found.folder,
        })
    }

    /// A folder written from the folder of destinations, checked so that it
    /// cannot go anywhere else.
    fn destination_folder(&self, folder: &str) -> Result<Location, AppError> {
        let root = self
            .destination_root()
            .ok_or(AppError::InvalidDestination)?;
        let root = self
            .disks
            .mounted
            .locate(&root)
            .ok_or(AppError::InvalidDestination)?;
        let inside = RelativePath::new(folder.trim().trim_matches(['\\', '/']))
            .map_err(|_| AppError::InvalidDestination)?;
        let path = root
            .path
            .join(inside.as_path())
            .map_err(|_| AppError::InvalidDestination)?;
        Ok(Location {
            volume: root.volume,
            path,
        })
    }

    /// Takes back the last decision of the session that has not been applied.
    /// The card comes back so that the window can show it first.
    pub fn undo(&mut self) -> Result<Undone, AppError> {
        let Some(taken) = self.session()?.take_back() else {
            return Ok(Undone {
                card: None,
                state: self.state()?,
            });
        };
        let now = Timestamp::now();
        for (decision, choice) in &taken.decisions {
            if let Some(found) = self.store.decision(*decision)? {
                self.store.withdraw_decision(*decision, now)?;
                self.learning
                    .forget(&found.source, found.snapshot.kind, choice);
            }
            self.unapplied.retain(|kept| kept != decision);
        }
        let session = self.session()?;
        let card = session.deal(1).first().copied();
        let card = card.map(|id| self.view(id)).transpose()?;
        self.save_session();
        Ok(Undone {
            card,
            state: self.state()?,
        })
    }

    /// Goes into a folder, a project or a group of the table (RF-17).
    pub fn enter(&mut self, id: CardId) -> Result<State, AppError> {
        if !self.session()?.enter(id) {
            return Err(AppError::UnknownCard);
        }
        self.state()
    }

    /// Goes back up to the folder above.
    pub fn leave(&mut self) -> Result<State, AppError> {
        self.session()?.leave();
        self.state()
    }

    /// Changes what the deck shows, halfway through (RF-12).
    pub fn set_filters(&mut self, filters: Filters) -> Result<State, AppError> {
        self.session()?.set_filters(filters);
        self.save_session();
        self.state()
    }

    /// The window lets go of its cards, to ask for them again.
    pub fn reshuffle(&mut self) -> Result<(), AppError> {
        self.session()?.take_back_dealt();
        Ok(())
    }

    /// The folder of a card and what to avoid in it, to look through it
    /// without holding the app.
    pub fn folder_of(&self, id: CardId) -> Result<(PathBuf, ProtectedZones), AppError> {
        let session = self.session.as_ref().ok_or(AppError::NoSession)?;
        let card = session.dealt_card(id).ok_or(AppError::UnknownCard)?;
        let zones = with_review(self.disks.zones.clone(), &self.disks.mounted);
        Ok((card.main().path.clone(), zones))
    }

    /// Keeps the pictures of a folder card, so that the window can ask for them.
    pub fn keep_pictures(&mut self, id: CardId, pictures: Vec<PathBuf>) {
        if let Some(session) = &mut self.session {
            session.keep_pictures(id, pictures);
        }
    }

    /// The beginning of a text card.
    pub fn text_of(&self, id: CardId) -> Result<Option<String>, AppError> {
        let path = self.file_of(id, None)?;
        if kind_of_file(&path) != PreviewKind::Text {
            return Ok(None);
        }
        Ok(text_excerpt(&path)?)
    }

    /// The file of a card that the window has, or one of its pictures. The
    /// window never asks for a path: only for cards on the table.
    pub fn file_of(&self, id: CardId, picture: Option<usize>) -> Result<PathBuf, AppError> {
        let session = self.session.as_ref().ok_or(AppError::NoSession)?;
        if let Some(number) = picture {
            return session
                .picture(id, number)
                .map(Path::to_owned)
                .ok_or(AppError::UnknownCard);
        }
        let card = session.dealt_card(id).ok_or(AppError::UnknownCard)?;
        Ok(card.main().path.clone())
    }

    /// The file of a card, if opening it with its program runs nothing.
    pub fn openable(&self, id: CardId) -> Result<PathBuf, AppError> {
        let path = self.file_of(id, None)?;
        if runs_something(&path) || !path.is_file() {
            return Err(AppError::Locked(Lock::Risky));
        }
        Ok(path)
    }

    /// Folders for the picker (M): the themes with their keys when nothing is
    /// written, or those that match the words.
    pub fn destinations(&self, words: &str) -> Result<Vec<DestinationView>, AppError> {
        let root = self
            .destination_root()
            .ok_or(AppError::InvalidDestination)?;
        let view = |folder: &Path, key: Option<u8>| DestinationView {
            folder: folder
                .strip_prefix(&root)
                .map(|inside| inside.display().to_string())
                .unwrap_or_default(),
            full: shown(folder),
            key,
            exists: folder.is_dir(),
        };
        let themes = self.settings.themes.folders();
        if words.trim().is_empty() {
            return Ok(themes
                .iter()
                .zip(1..)
                .map(|(folder, key)| view(&root.join(folder), Some(key)))
                .collect());
        }
        // The folders of the themes count before they exist: the search on
        // the disk would not find them.
        let missing = themes
            .iter()
            .filter(|folder| fits(words, Path::new(folder.as_str())))
            .map(|folder| root.join(folder))
            .filter(|folder| !folder.is_dir());
        Ok(missing
            .chain(search_folders(&root, words, 30))
            .map(|folder| view(&folder, None))
            .collect())
    }

    /// How full the batch is.
    pub(crate) fn batch_state(&self) -> Result<BatchState, AppError> {
        Ok(BatchState {
            decided: u32::try_from(self.batch()?.len()).unwrap_or(u32::MAX),
            size: self.settings.batch_size,
        })
    }

    /// The decisions of the batch: every one that needs a step, and what stays
    /// or waits since the last batch.
    pub(crate) fn batch(&self) -> Result<Vec<Decision>, AppError> {
        Ok(self
            .store
            .pending_decisions()?
            .into_iter()
            .filter(|decision| {
                matches!(decision.choice, Choice::SetAside | Choice::Move { .. })
                    || self.unapplied.contains(&decision.id)
            })
            .collect())
    }

    /// The settings in use.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Checks, saves and starts using new settings.
    pub fn save_settings(&mut self, settings: Settings, spanish: bool) -> Result<(), AppError> {
        settings.validate().map_err(AppError::Setting)?;
        settings.save(&self.data, spanish)?;
        self.settings = settings;
        self.warnings.clear();
        self.disks = Disks::connected(&self.settings, &own_folders(&self.data))?;
        Ok(())
    }

    /// The text of the warnings about the settings, for the log.
    pub fn describe_warnings(&self) -> String {
        settings::describe(&self.warnings)
    }

    /// The time, as the window counts it.
    pub fn now() -> i64 {
        millis(Timestamp::now())
    }
}

/// SwipeSort's own entries: its data and the program itself. Not the folder of
/// the program: it may well be in Downloads, which the user wants to sort.
fn own_folders(data: &Path) -> Vec<PathBuf> {
    let program = std::env::current_exe()
        .ok()
        .and_then(|program| canonical(&program).ok());
    std::iter::once(data.to_owned()).chain(program).collect()
}
