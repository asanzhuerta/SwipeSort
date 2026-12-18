//! What helps to decide about a card (RF-30), and what deserves a stronger
//! warning before it goes (RF-75). Each hint is a fact that can be checked; none
//! is a guess presented as one.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use swipesort_domain::{Item, ItemKind, ProjectKind, Timestamp};
use ts_rs::TS;

use crate::category::Category;
use crate::filters::changed_at;
use crate::learning::Learning;
use crate::view::millis;

/// One fact about a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Hint {
    /// It came from the internet, from that site if Windows noted it.
    Downloaded {
        /// The site, without the rest of the address.
        from: Option<String>,
        /// When it arrived, in milliseconds since 1970.
        #[ts(type = "number")]
        at: i64,
    },
    /// It arrived on this disk long after its content last changed: it was
    /// copied or extracted here.
    Arrived {
        /// When, in milliseconds since 1970.
        #[ts(type = "number")]
        at: i64,
    },
    /// An archive whose folder of the same name is next to it.
    ExtractedNextTo {
        /// The name of that folder.
        folder: String,
    },
    /// An installer that has been there for a while.
    OldInstaller {
        /// Its last change, in milliseconds since 1970.
        #[ts(type = "number")]
        since: i64,
    },
    /// Nothing in it has changed for a long time.
    Untouched {
        /// Its last change, in milliseconds since 1970.
        #[ts(type = "number")]
        since: i64,
    },
    /// It was edited a moment ago, after it arrived here.
    Recent {
        /// Its last change, in milliseconds since 1970.
        #[ts(type = "number")]
        since: i64,
    },
    /// A program has it open now.
    InUse,
    /// There are more files of its kind next to it.
    Neighbours {
        /// How many, besides this one.
        count: u32,
        /// Their kind.
        category: Category,
    },
    /// What the user did with things like this one (RF-43).
    Decisions {
        /// How many decisions.
        total: u32,
        /// How many stayed.
        kept: u32,
        /// How many went to review.
        out: u32,
        /// How many were moved.
        moved: u32,
        /// How many were left for later.
        later: u32,
    },
    /// The folder holds projects, which are moved only as a whole.
    Projects {
        /// How many.
        #[ts(type = "number")]
        count: u64,
    },
    /// Some of what it holds cannot be read.
    Unreadable {
        /// How many entries.
        #[ts(type = "number")]
        count: u64,
    },
    /// It is a link: what it points to stays where it is.
    Link,
}

/// What asks for a stronger warning before it goes to review (RF-75).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Caution {
    /// More than 5 GB or more than 1,000 files.
    Big {
        /// Its size.
        #[ts(type = "number")]
        bytes: u64,
        /// Its files.
        #[ts(type = "number")]
        files: u64,
    },
    /// A project of a music program, with its recordings.
    MusicProject,
    /// A git repository: there may be work that is not uploaded.
    Repository,
    /// A folder with projects inside.
    HoldsProjects {
        /// How many.
        #[ts(type = "number")]
        count: u64,
    },
}

/// What is around a card, in its folder.
pub(crate) struct Surroundings<'a> {
    /// Names of the folders next to it, in lower case.
    pub(crate) folders: &'a HashSet<String>,
    /// How many files of each kind are next to it, itself included.
    pub(crate) kinds: &'a HashMap<Category, u32>,
    pub(crate) learning: &'a Learning,
    pub(crate) now: Timestamp,
}

const DAY_MICROS: i64 = 24 * 60 * 60 * 1_000_000;
const HOUR_MICROS: i64 = 60 * 60 * 1_000_000;
/// How much later than its last change a file must arrive to say so.
const ARRIVED_LATER_DAYS: i64 = 2;
const UNTOUCHED_DAYS: u32 = 365;
const RECENT_DAYS: u32 = 7;
const OLD_INSTALLER_DAYS: u32 = 30;
const BIG_BYTES: u64 = 5 * 1024 * 1024 * 1024;
const BIG_FILES: u64 = 1000;

/// The facts about one entry, the most useful first.
pub(crate) fn hints(item: &Item, around: &Surroundings<'_>) -> Vec<Hint> {
    let mut hints = Vec::new();
    let changed = changed_at(item);
    let days = days_since(changed, around.now);
    if item.kind == ItemKind::File {
        match download_hint(&item.path, millis(item.stamp.created)) {
            Some(download) => hints.push(download),
            None if arrived_later(item) => hints.push(Hint::Arrived {
                at: millis(item.stamp.created),
            }),
            None => {}
        }
        if is_in_use(&item.path) {
            hints.push(Hint::InUse);
        }
        if let Some(folder) = extracted_next_to(item, around.folders) {
            hints.push(Hint::ExtractedNextTo { folder });
        }
        if old_installer(item, around.now).is_some() {
            hints.push(Hint::OldInstaller {
                since: millis(item.stamp.modified),
            });
        }
    }
    if item.kind == ItemKind::Link {
        hints.push(Hint::Link);
    }
    let since = millis(changed);
    if days >= UNTOUCHED_DAYS {
        hints.push(Hint::Untouched { since });
    } else if days <= RECENT_DAYS && edited_after_arriving(item) {
        hints.push(Hint::Recent { since });
    }
    if let Some(tally) = around.learning.tally(&item.path, item.kind)
        && tally.total() >= 3
    {
        hints.push(Hint::Decisions {
            total: tally.total(),
            kept: tally.kept,
            out: tally.out,
            moved: tally.moved,
            later: tally.later,
        });
    }
    if item.kind == ItemKind::File {
        let category = Category::of(&item.path);
        let count = around
            .kinds
            .get(&category)
            .copied()
            .unwrap_or(0)
            .saturating_sub(1);
        if count >= 2 && category != Category::Other {
            hints.push(Hint::Neighbours { count, category });
        }
    }
    if item.kind != ItemKind::File && item.contents.projects > 0 {
        hints.push(Hint::Projects {
            count: item.contents.projects,
        });
    }
    if item.contents.unreadable > 0 {
        hints.push(Hint::Unreadable {
            count: item.contents.unreadable,
        });
    }
    hints
}

/// What deserves a stronger warning.
pub(crate) fn cautions(item: &Item) -> Vec<Caution> {
    let mut cautions = Vec::new();
    let contents = &item.contents;
    if item.kind != ItemKind::File && (contents.bytes > BIG_BYTES || contents.files > BIG_FILES) {
        cautions.push(Caution::Big {
            bytes: contents.bytes,
            files: contents.files,
        });
    }
    match item.kind {
        ItemKind::Project(ProjectKind::Reaper | ProjectKind::Music) => {
            cautions.push(Caution::MusicProject);
        }
        ItemKind::Project(ProjectKind::Git | ProjectKind::GitWorktree) => {
            cautions.push(Caution::Repository);
        }
        ItemKind::Folder if contents.projects > 0 => cautions.push(Caution::HoldsProjects {
            count: contents.projects,
        }),
        _ => {}
    }
    cautions
}

/// Whether the entry is easy to decide about: it comes first in the deck (RF-18).
pub(crate) fn is_easy(item: &Item, folders: &HashSet<String>, now: Timestamp) -> bool {
    item.kind == ItemKind::File
        && (extracted_next_to(item, folders).is_some() || old_installer(item, now).is_some())
}

/// A file copied or extracted here keeps the date of its content, so it
/// arrives long after that date.
fn arrived_later(item: &Item) -> bool {
    item.stamp.created.as_micros() - item.stamp.modified.as_micros()
        > ARRIVED_LATER_DAYS * DAY_MICROS
}

/// A file changes when it arrives; only a change well after that is an edit.
/// A folder changes whenever something in it does.
fn edited_after_arriving(item: &Item) -> bool {
    item.kind != ItemKind::File
        || item.stamp.modified.as_micros() - item.stamp.created.as_micros() > HOUR_MICROS
}

fn days_since(at: Timestamp, now: Timestamp) -> u32 {
    let days = (now.as_micros() - at.as_micros()).max(0) / DAY_MICROS;
    u32::try_from(days).unwrap_or(u32::MAX)
}

/// An archive with a folder of the same name next to it: probably extracted.
/// The contents are compared in phase 4; here it only says what it sees.
fn extracted_next_to(item: &Item, folders: &HashSet<String>) -> Option<String> {
    if Category::of(&item.path) != Category::Archive {
        return None;
    }
    let stem = item.path.file_stem()?.to_string_lossy().to_lowercase();
    // `fotos.tar.gz` is extracted to `fotos`.
    let stem = stem.strip_suffix(".tar").unwrap_or(&stem);
    folders.contains(stem).then(|| {
        item.path
            .file_stem()
            .map(|name| name.to_string_lossy().trim_end_matches(".tar").to_owned())
            .unwrap_or_default()
    })
}

fn old_installer(item: &Item, now: Timestamp) -> Option<u32> {
    let days = days_since(item.stamp.modified, now);
    (Category::of(&item.path) == Category::Installer && days >= OLD_INSTALLER_DAYS).then_some(days)
}

/// That the file came from the internet, with the site Windows noted when it
/// was downloaded, if it noted one.
fn download_hint(path: &Path, at: i64) -> Option<Hint> {
    let mut stream = OsString::from(path.as_os_str());
    stream.push(":Zone.Identifier");
    let mut text = String::new();
    File::open(PathBuf::from(stream))
        .ok()?
        .take(4096)
        .read_to_string(&mut text)
        .ok()?;
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
    };
    // Zone 3 is the internet; 4, sites that are not trusted.
    if !matches!(value("ZoneId="), Some("3" | "4")) {
        return None;
    }
    let site = value("HostUrl=")
        .and_then(host_of)
        .or_else(|| value("ReferrerUrl=").and_then(host_of));
    Some(Hint::Downloaded { from: site, at })
}

/// The name of the site in an address: `https://www.example.org/a?b` → `example.org`.
fn host_of(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    if !matches!(scheme, "http" | "https" | "ftp") {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?;
    let host = host.split(':').next()?.trim_start_matches("www.");
    (!host.is_empty()).then(|| host.to_lowercase())
}

fn is_in_use(path: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    swipesort_windows::check_relocatable(path).is_err_and(|error| {
        matches!(
            error.raw_os_error(),
            Some(SHARING_VIOLATION | LOCK_VIOLATION)
        )
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;

    const NONE: Vec<Hint> = Vec::new();
    use crate::test_items::{file, folder, project};

    const NOW: Timestamp = Timestamp::from_micros(1_700_000_000_000_000);

    fn days_ago(days: i64) -> i64 {
        (NOW.as_micros() - days * DAY_MICROS) / 1000
    }

    fn hints_for(item: &Item, folders: &[&str], kinds: &[(Category, u32)]) -> Vec<Hint> {
        let folders = folders.iter().map(|name| (*name).to_owned()).collect();
        let kinds = kinds.iter().copied().collect();
        let learning = Learning::default();
        let around = Surroundings {
            folders: &folders,
            kinds: &kinds,
            learning: &learning,
            now: NOW,
        };
        hints(item, &around)
    }

    #[test]
    fn an_archive_with_its_folder_next_to_it_says_so() {
        let found = hints_for(&file("Fotos.ZIP", 1, days_ago(30)), &["fotos"], &[]);
        assert_eq!(
            found[0],
            Hint::ExtractedNextTo {
                folder: "Fotos".to_owned()
            }
        );
        let found = hints_for(&file("data.tar.gz", 1, days_ago(30)), &["data"], &[]);
        assert_eq!(
            found[0],
            Hint::ExtractedNextTo {
                folder: "data".to_owned()
            }
        );
        assert_eq!(
            hints_for(&file("Fotos.zip", 1, days_ago(30)), &["otras"], &[]),
            NONE
        );
    }

    /// A file whose content last changed `changed` days ago and that arrived
    /// here `arrived` days ago.
    fn arrived(name: &str, changed: i64, arrived: i64) -> Item {
        let mut item = file(name, 1, days_ago(changed));
        item.stamp.created = Timestamp::from_micros(days_ago(arrived) * 1000);
        item
    }

    #[test]
    fn time_is_told_only_when_it_says_something() {
        let old = hints_for(&file("a.txt", 1, days_ago(400)), &[], &[]);
        assert_eq!(
            old,
            [Hint::Untouched {
                since: days_ago(400)
            }]
        );
        assert_eq!(hints_for(&file("a.txt", 1, days_ago(100)), &[], &[]), NONE);
        let installer = hints_for(&file("setup.msi", 1, days_ago(100)), &[], &[]);
        assert_eq!(
            installer,
            [Hint::OldInstaller {
                since: days_ago(100)
            }]
        );
    }

    #[test]
    fn a_recent_change_counts_only_if_it_came_after_arriving() {
        // Downloaded two days ago: that is when it arrived, not an edit.
        assert_eq!(hints_for(&file("a.txt", 1, days_ago(2)), &[], &[]), NONE);
        let edited = hints_for(&arrived("a.txt", 2, 30), &[], &[]);
        assert_eq!(edited, [Hint::Recent { since: days_ago(2) }]);
    }

    #[test]
    fn a_file_copied_here_says_when_it_arrived() {
        let copied = hints_for(&arrived("a.txt", 400, 3), &[], &[]);
        assert_eq!(
            copied,
            [
                Hint::Arrived { at: days_ago(3) },
                Hint::Untouched {
                    since: days_ago(400)
                }
            ]
        );
        // A day of difference is only how long it took to arrive.
        assert_eq!(hints_for(&arrived("a.txt", 101, 100), &[], &[]), NONE);
    }

    #[test]
    fn neighbours_of_the_same_kind_are_counted_without_itself() {
        let found = hints_for(
            &file("a.jpg", 1, days_ago(100)),
            &[],
            &[(Category::Image, 3)],
        );
        assert_eq!(
            found,
            [Hint::Neighbours {
                count: 2,
                category: Category::Image
            }]
        );
        assert_eq!(
            hints_for(
                &file("a.jpg", 1, days_ago(100)),
                &[],
                &[(Category::Image, 2)]
            ),
            NONE
        );
    }

    #[test]
    fn big_folders_and_projects_ask_for_more_care() {
        let mut big = folder("Old", 6 * 1024 * 1024 * 1024, 0);
        big.contents.files = 10;
        assert_eq!(
            cautions(&big),
            [Caution::Big {
                bytes: big.contents.bytes,
                files: 10
            }]
        );
        assert_eq!(
            cautions(&project("Demo", ProjectKind::Reaper)),
            [Caution::MusicProject]
        );
        assert_eq!(
            cautions(&project("app", ProjectKind::Git)),
            [Caution::Repository]
        );
        assert_eq!(cautions(&file("a.txt", 1, 0)), []);
    }

    #[test]
    fn the_site_is_kept_without_the_rest_of_the_address() {
        assert_eq!(
            host_of("https://www.example.org/a/b?c=d").as_deref(),
            Some("example.org")
        );
        assert_eq!(
            host_of("http://user@files.example.com:8080/x").as_deref(),
            Some("files.example.com")
        );
        assert_eq!(host_of("about:internet"), None);
        assert_eq!(host_of("file:///C:/x"), None);
    }

    #[test]
    #[allow(clippy::disallowed_methods, reason = "it creates its own files")]
    fn windows_notes_where_a_download_came_from() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.zip");
        std::fs::write(&path, "x").unwrap();
        assert_eq!(download_hint(&path, 5), None);
        let mut stream = OsString::from(path.as_os_str());
        stream.push(":Zone.Identifier");
        std::fs::write(
            PathBuf::from(stream),
            "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://www.example.org/x.zip\r\n",
        )
        .unwrap();
        let from = Some("example.org".to_owned());
        assert_eq!(
            download_hint(&path, 5),
            Some(Hint::Downloaded { from, at: 5 })
        );
    }
}
