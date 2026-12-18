//! Turns a card into what the window draws, and works out what can be done with
//! it. The engine checks everything again before acting; this is so the user
//! sees the reasons before deciding.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use swipesort_domain::{Item, ItemKind, Location, RelativePath, Timestamp, VolumeId};
use swipesort_ops::MountedVolumes;

use crate::category::{Category, extension_of};
use crate::deck::Card;
use crate::destinations::{Places, Suggestion, suggest};
use crate::filters::changed_at;
use crate::hints::{Surroundings, cautions, hints};
use crate::learning::Learning;
use crate::preview::{PreviewKind, kind_of_file, runs_something};
use crate::view::{CardKind, CardView, Lock, SuggestionView, ZoneName, millis, shown};

/// What is needed to describe a card.
pub(crate) struct Lens<'a> {
    /// The folder of the session.
    pub(crate) root: &'a Path,
    pub(crate) volumes: &'a MountedVolumes,
    pub(crate) places: Places<'a>,
    /// The folder of destinations, to show proposals from it.
    pub(crate) destinations: Option<&'a Path>,
    pub(crate) now: Timestamp,
}

/// Where one entry would end up in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Placement {
    /// With its own name.
    Free(RelativePath),
    /// Another file has its name there, so it would get this one (RF-45).
    Renamed(RelativePath),
    /// An identical copy is already there.
    Identical,
}

/// The card as the window draws it.
pub(crate) fn describe(
    card: &Card,
    folders: &HashSet<String>,
    kinds: &HashMap<Category, u32>,
    lens: &Lens<'_>,
) -> CardView {
    let item = card.main();
    let around = Surroundings {
        folders,
        kinds,
        learning: lens.places.learning,
        now: lens.now,
    };
    let suggestion = suggestion_for(card, lens);
    let placement = suggestion
        .as_ref()
        .and_then(|found| placement_of(item, found, lens.volumes));
    let (move_lock, out_lock) = locks(card, suggestion.as_ref(), placement.as_ref(), lens.volumes);
    let parent = item.path.parent().unwrap_or(&item.path);
    let is_file = item.kind == ItemKind::File;
    CardView {
        id: card.id,
        kind: kind_of(card),
        project: match item.kind {
            ItemKind::Project(project) => Some(project.as_str().to_owned()),
            _ => None,
        },
        group: card.group.clone(),
        name: card.name(),
        extension: if is_file {
            extension_of(&item.path)
        } else {
            String::new()
        },
        category: is_file.then(|| Category::of(&item.path)),
        location: parent
            .strip_prefix(lens.root)
            .map_or_else(|_| shown(parent), |inside| inside.display().to_string()),
        folder: shown(parent),
        bytes: card.bytes(),
        files: card.items.iter().map(|item| item.contents.files).sum(),
        folders: item.contents.folders,
        modified: millis(item.stamp.modified),
        created: millis(item.stamp.created),
        changed: millis(changed_at(item)),
        preview: preview_of(card),
        hints: if card.group.is_some() {
            Vec::new()
        } else {
            hints(item, &around)
        },
        cautions: cautions(item),
        suggestion: suggestion.map(|found| view_of(&found, placement.as_ref(), lens)),
        move_lock,
        out_lock,
        confirm_out: matches!(item.kind, ItemKind::Project(_)),
        can_enter: !is_file && item.kind != ItemKind::Link,
        can_open: is_file && card.group.is_none() && !runs_something(&item.path),
    }
}

/// Where the card could go.
pub(crate) fn suggestion_for(card: &Card, lens: &Lens<'_>) -> Option<Suggestion> {
    let item = card.main();
    let at = lens.volumes.locate(&item.path)?;
    suggest(item, &at, &lens.places)
}

fn kind_of(card: &Card) -> CardKind {
    if card.group.is_some() {
        return CardKind::Group;
    }
    match card.main().kind {
        ItemKind::File => CardKind::File,
        ItemKind::Folder => CardKind::Folder,
        ItemKind::Project(_) => CardKind::Project,
        ItemKind::Link => CardKind::Link,
    }
}

fn preview_of(card: &Card) -> PreviewKind {
    if card.group.is_some() {
        return PreviewKind::Mosaic;
    }
    let item = card.main();
    match item.kind {
        ItemKind::File => kind_of_file(&item.path),
        ItemKind::Folder | ItemKind::Project(_) => PreviewKind::Folder,
        ItemKind::Link => PreviewKind::None,
    }
}

fn view_of(found: &Suggestion, placement: Option<&Placement>, lens: &Lens<'_>) -> SuggestionView {
    let full = lens.volumes.root_of(found.volume).map_or_else(
        || found.folder.as_path().to_owned(),
        |root| found.folder.under(root),
    );
    let folder = lens
        .destinations
        .and_then(|destinations| full.strip_prefix(destinations).ok())
        .map_or_else(|| shown(&full), |inside| inside.display().to_string());
    SuggestionView {
        folder,
        full: shown(&full),
        reason: found.reason,
        confidence: found.confidence,
        rename: match placement {
            Some(Placement::Renamed(to)) => to
                .as_path()
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
            _ => None,
        },
    }
}

/// Why it cannot be moved, and why it cannot be set aside.
pub(crate) fn locks(
    card: &Card,
    suggestion: Option<&Suggestion>,
    placement: Option<&Placement>,
    volumes: &MountedVolumes,
) -> (Option<Lock>, Option<Lock>) {
    let item = card.main();
    let contents = &item.contents;
    let held = card.items.iter().find_map(|item| item.contents.protected);
    if let Some(reason) = held {
        let lock = Lock::HoldsProtected {
            reason: ZoneName::from(reason),
        };
        return (Some(lock.clone()), Some(lock));
    }
    if card.items.iter().any(|item| item.contents.unreadable > 0) {
        return (Some(Lock::Unreadable), Some(Lock::Unreadable));
    }
    let risky = matches!(item.kind, ItemKind::Project(_) | ItemKind::Link)
        || (item.kind == ItemKind::Folder && contents.projects > 0);
    let move_lock = if risky {
        Some(Lock::Risky)
    } else if suggestion.is_some_and(|found| Some(found.volume) != volume_of(item, volumes)) {
        Some(Lock::OtherDisk)
    } else if placement == Some(&Placement::Identical) {
        Some(Lock::AlreadyThere)
    } else {
        None
    };
    (move_lock, None)
}

fn volume_of(item: &Item, volumes: &MountedVolumes) -> Option<VolumeId> {
    volumes.locate(&item.path).map(|place| place.volume)
}

/// Where an entry ends up if it goes to the folder of a suggestion.
pub(crate) fn placement_of(
    item: &Item,
    found: &Suggestion,
    volumes: &MountedVolumes,
) -> Option<Placement> {
    place_in(
        item,
        &Location {
            volume: found.volume,
            path: found.folder.clone(),
        },
        volumes,
    )
}

/// Where an entry ends up in a folder of a disk, keeping its name if it can.
pub(crate) fn place_in(
    item: &Item,
    folder: &Location,
    volumes: &MountedVolumes,
) -> Option<Placement> {
    let root = volumes.root_of(folder.volume)?;
    let name = item.path.file_name()?;
    let wanted = folder.path.join(name).ok()?;
    let target = wanted.under(root);
    match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(Placement::Free(wanted)),
        Err(_) => None,
        Ok(found) => {
            let same = item.kind == ItemKind::File
                && found.is_file()
                && found.len() == item.stamp.bytes
                && same_content(&item.path, &target).unwrap_or(false);
            if same {
                return Some(Placement::Identical);
            }
            free_name(&folder.path, &item.path, root).map(Placement::Renamed)
        }
    }
}

/// `nombre (2).ext`, `nombre (3).ext`... the first that is free.
fn free_name(folder: &RelativePath, path: &Path, root: &Path) -> Option<RelativePath> {
    let stem = path.file_stem()?.to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    (2..100).find_map(|number| {
        let candidate = folder.join(format!("{stem} ({number}){extension}")).ok()?;
        matches!(fs::symlink_metadata(candidate.under(root)), Err(error) if error.kind() == io::ErrorKind::NotFound)
            .then_some(candidate)
    })
}

/// Files bigger than this are not compared: they are treated as different, so
/// nothing is lost.
const COMPARED_BYTES: u64 = 16 * 1024 * 1024;

fn same_content(one: &Path, other: &Path) -> io::Result<bool> {
    if fs::metadata(one)?.len() > COMPARED_BYTES {
        return Ok(false);
    }
    Ok(fs::read(one)? == fs::read(other)?)
}

/// The folders of the destinations, for the picker: the themes with their key,
/// and the folders found under the folder of destinations.
pub(crate) fn search_folders(root: &Path, words: &str, limit: usize) -> Vec<PathBuf> {
    let words = words_of(words);
    let mut found = Vec::new();
    let mut waiting = vec![(root.to_owned(), 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 20_000 || found.len() >= limit {
                return found;
            }
            let is_folder = entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir() && !kind.is_symlink());
            if !is_folder {
                continue;
            }
            let path = entry.path();
            if path
                .strip_prefix(root)
                .is_ok_and(|inside| has_all(&words, inside))
            {
                found.push(path.clone());
            }
            if depth < 3 {
                waiting.push((path, depth + 1));
            }
        }
    }
    found.sort();
    found
}

/// Whether a folder, from the folder of destinations, has every word written.
pub(crate) fn fits(words: &str, folder: &Path) -> bool {
    has_all(&words_of(words), folder)
}

fn words_of(text: &str) -> Vec<String> {
    fold(text).split_whitespace().map(str::to_owned).collect()
}

fn has_all(words: &[String], folder: &Path) -> bool {
    let folder = fold(folder);
    words.iter().all(|word| folder.contains(word.as_str()))
}

/// Lower case and without accents, so that «musica» finds «Música».
fn fold(text: impl AsRef<Path>) -> String {
    text.as_ref()
        .to_string_lossy()
        .to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// What the rules need from the session and the settings.
pub(crate) fn places<'a>(
    root: Option<&'a Location>,
    themes: &'a crate::settings::Themes,
    learning: &'a Learning,
) -> Places<'a> {
    Places {
        root,
        themes,
        learning,
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::disallowed_methods,
        reason = "these are tests"
    )]

    use super::*;
    use swipesort_fixtures::Sandbox;
    use swipesort_scan::Scanner;

    const DISK: VolumeId = VolumeId(3);

    fn setup() -> (Sandbox, MountedVolumes, Scanner) {
        let disk = Sandbox::new();
        let volumes = MountedVolumes::new([(DISK, disk.root().to_owned())]);
        let scanner = Scanner::new(swipesort_domain::ProtectedZones::default()).unwrap();
        (disk, volumes, scanner)
    }

    fn folder(path: &str) -> Location {
        Location {
            volume: DISK,
            path: RelativePath::new(path).unwrap(),
        }
    }

    #[test]
    fn a_free_name_is_kept() {
        let (disk, volumes, scanner) = setup();
        disk.file("in/a.txt", "a");
        let item = scanner.inspect(&disk.path("in/a.txt")).unwrap();
        let placement = place_in(&item, &folder("out"), &volumes).unwrap();
        assert_eq!(
            placement,
            Placement::Free(RelativePath::new(r"out\a.txt").unwrap())
        );
    }

    #[test]
    fn an_identical_copy_is_noticed_and_a_different_one_renames() {
        let (disk, volumes, scanner) = setup();
        disk.file("in/a.txt", "same");
        disk.file("same/a.txt", "same");
        disk.file("other/a.txt", "different");
        disk.file("other/a (2).txt", "taken too");
        let item = scanner.inspect(&disk.path("in/a.txt")).unwrap();
        assert_eq!(
            place_in(&item, &folder("same"), &volumes),
            Some(Placement::Identical)
        );
        assert_eq!(
            place_in(&item, &folder("other"), &volumes),
            Some(Placement::Renamed(
                RelativePath::new(r"other\a (3).txt").unwrap()
            ))
        );
    }

    #[test]
    fn folders_are_found_without_accents_or_case() {
        let disk = Sandbox::new();
        disk.folder("Música/Tablaturas");
        disk.folder("Personal/Capturas");
        let found = search_folders(disk.root(), "MUSICA tabla", 10);
        assert_eq!(found, [disk.path("Música/Tablaturas")]);
        assert_eq!(search_folders(disk.root(), "", 10).len(), 4);
    }

    #[test]
    fn a_folder_fits_when_it_has_every_word() {
        assert!(fits("fotos VIDEOS", Path::new("Personal/Fotos y vídeos")));
        assert!(!fits("fotos viajes", Path::new("Personal/Fotos y vídeos")));
    }
}
