//! What the window receives. Everything here is data for the screen: the words
//! are chosen by the window, in the user's language, from these codes.

use serde::{Deserialize, Serialize};
use swipesort_domain::{Blocked, Timestamp, ZoneReason, display_path};
use ts_rs::TS;

use crate::category::Category;
use crate::destinations::{Confidence, Reason};
use crate::hints::{Caution, Hint};
use crate::preview::PreviewKind;

/// Milliseconds since 1970, as the window counts time.
pub(crate) const fn millis(at: Timestamp) -> i64 {
    at.as_micros().div_euclid(1000)
}

/// A path as the user writes it, without the `\\?\` that the engine uses.
pub(crate) fn shown(path: &std::path::Path) -> String {
    display_path(path)
}

/// Identifies a card while the program runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CardId(pub u32);

/// What sort of card it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardKind {
    /// A loose file.
    File,
    /// A normal folder, which can be entered.
    Folder,
    /// A folder that is one single thing.
    Project,
    /// A link to somewhere else.
    Link,
    /// Files that clearly go together.
    Group,
}

/// A card, ready to be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardView {
    /// Its number, for every request about it.
    pub id: CardId,
    /// What sort of card it is.
    pub kind: CardKind,
    /// For a project, which kind: `git`, `reaper`...
    pub project: Option<String>,
    /// For a group, what it gathers.
    pub group: Option<GroupView>,
    /// The name of the file or folder. For a group, the name of its first file.
    pub name: String,
    /// The extension of a file, in lower case and without the dot.
    pub extension: String,
    /// What a file is.
    pub category: Option<Category>,
    /// The folder where it is, from the folder of the session. Empty at the top.
    pub location: String,
    /// The full path of that folder, to show on request.
    pub folder: String,
    /// What it takes, with all it holds.
    #[ts(type = "number")]
    pub bytes: u64,
    /// How many files it holds.
    #[ts(type = "number")]
    pub files: u64,
    /// How many folders it holds.
    #[ts(type = "number")]
    pub folders: u64,
    /// Last change of the entry itself.
    #[ts(type = "number")]
    pub modified: i64,
    /// When it was created here.
    #[ts(type = "number")]
    pub created: i64,
    /// Last real change of what it holds.
    #[ts(type = "number")]
    pub changed: i64,
    /// How it can be shown.
    pub preview: PreviewKind,
    /// What helps to decide, in the order it matters.
    pub hints: Vec<Hint>,
    /// What deserves a stronger warning before it goes (RF-75).
    pub cautions: Vec<Caution>,
    /// Where it could go, and why.
    pub suggestion: Option<SuggestionView>,
    /// Why it cannot be moved, if it cannot.
    pub move_lock: Option<Lock>,
    /// Why it cannot be set aside, if it cannot.
    pub out_lock: Option<Lock>,
    /// Setting it aside asks twice (projects).
    pub confirm_out: bool,
    /// It can be entered, card by card.
    pub can_enter: bool,
    /// It can be opened with its usual program without running anything.
    pub can_open: bool,
}

/// What a group gathers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupView {
    /// Why they go together.
    pub reason: GroupReason,
    /// How many files.
    pub count: u32,
    /// Their year.
    pub year: i32,
    /// Their month, from 1 to 12.
    pub month: u32,
}

/// Why some files make one card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GroupReason {
    /// Screenshots of the same month, in the same folder.
    Screenshots,
}

/// Where a card could go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestionView {
    /// The folder, from the folder of destinations when it is inside it.
    pub folder: String,
    /// The whole path of the folder.
    pub full: String,
    /// Why there.
    pub reason: Reason,
    /// How sure the rule is.
    pub confidence: Confidence,
    /// If another file has its name there, the name it would get instead.
    pub rename: Option<String>,
}

/// Why an action is not available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Lock {
    /// Moving it could break it inside, and that cannot be checked yet.
    Risky,
    /// The destination is on another disk; that will come later.
    OtherDisk,
    /// An identical copy is already in the destination.
    AlreadyThere,
    /// Something inside is protected.
    HoldsProtected {
        /// Why it is protected.
        reason: ZoneName,
    },
    /// Something inside cannot be read.
    Unreadable,
}

/// Why a place is protected, as the window names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ZoneName {
    /// Windows itself.
    Windows,
    /// Installed programs.
    Programs,
    /// Data of programs.
    ProgramData,
    /// Folders that programs create in Documents.
    ProgramDocuments,
    /// Synchronised with the cloud.
    Cloud,
    /// One of the user's main folders.
    UserFolder,
    /// System entries of a disk.
    DiskSystem,
    /// The review folder.
    Review,
    /// Protected by the user.
    UserChoice,
}

impl From<ZoneReason> for ZoneName {
    fn from(reason: ZoneReason) -> Self {
        match reason {
            ZoneReason::Windows => Self::Windows,
            ZoneReason::Programs => Self::Programs,
            ZoneReason::ProgramData => Self::ProgramData,
            ZoneReason::ProgramDocuments => Self::ProgramDocuments,
            ZoneReason::Cloud => Self::Cloud,
            ZoneReason::UserFolder => Self::UserFolder,
            ZoneReason::DiskSystem => Self::DiskSystem,
            ZoneReason::Review => Self::Review,
            ZoneReason::UserChoice => Self::UserChoice,
        }
    }
}

/// Why something could not be done, in the stable words of the engine
/// (`in_use`, `name_taken`...). The window explains each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Problem(pub String);

impl From<Blocked> for Problem {
    fn from(reason: Blocked) -> Self {
        Self(reason.to_string())
    }
}
