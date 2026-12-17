//! What a folder card shows (RF-33): what kinds of file it holds, its biggest
//! files and some pictures. It is worked out after the card is shown, because a
//! big folder takes a moment, and the card must never wait for it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use swipesort_domain::ProtectedZones;
use ts_rs::TS;

use crate::category::Category;
use crate::preview::{PreviewKind, kind_of_file};

/// What a folder holds, at a glance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderSummary {
    /// How much each kind of file takes, the biggest first.
    pub kinds: Vec<KindShare>,
    /// The biggest files, from the folder.
    pub biggest: Vec<Biggest>,
    /// How many pictures the card can show.
    pub pictures: u32,
    /// Whether everything was looked at. A huge folder is cut short.
    pub complete: bool,
}

/// The share of one kind of file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KindShare {
    /// The kind.
    pub category: Category,
    /// What they take.
    #[ts(type = "number")]
    pub bytes: u64,
    /// How many files.
    #[ts(type = "number")]
    pub files: u64,
}

/// One of the biggest files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Biggest {
    /// Where it is, from the folder.
    pub name: String,
    /// What it takes.
    #[ts(type = "number")]
    pub bytes: u64,
}

const MOST_ENTRIES: usize = 200_000;
const BIGGEST: usize = 5;
const PICTURES: usize = 8;
/// A picture bigger than this would make the mosaic slow.
const PICTURE_BYTES: u64 = 20 * 1024 * 1024;

/// Looks through a folder, without entering links or protected places. The
/// pictures come back apart: the window asks for them by number.
pub(crate) fn summarize(folder: &Path, zones: &ProtectedZones) -> (FolderSummary, Vec<PathBuf>) {
    let zones = zones.below(folder);
    let mut kinds: BTreeMap<Category, (u64, u64)> = BTreeMap::new();
    let mut biggest: Vec<(u64, PathBuf)> = Vec::new();
    let mut pictures = Vec::new();
    let mut waiting = vec![folder.to_owned()];
    let mut seen = 0;
    let mut complete = true;

    while let Some(current) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                complete = false;
                waiting.clear();
                break;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() || zones.guarding(&path).is_some() {
                continue;
            }
            if kind.is_dir() {
                waiting.push(path);
                continue;
            }
            let bytes = entry.metadata().map_or(0, |metadata| metadata.len());
            let share = kinds.entry(Category::of(&path)).or_default();
            share.0 += bytes;
            share.1 += 1;
            keep_biggest(&mut biggest, bytes, &path);
            let small_picture = bytes <= PICTURE_BYTES && kind_of_file(&path) == PreviewKind::Image;
            if small_picture && pictures.len() < PICTURES {
                pictures.push(path);
            }
        }
    }

    let mut kinds: Vec<KindShare> = kinds
        .into_iter()
        .map(|(category, (bytes, files))| KindShare {
            category,
            bytes,
            files,
        })
        .collect();
    kinds.sort_by(|one, other| {
        other
            .bytes
            .cmp(&one.bytes)
            .then(one.category.cmp(&other.category))
    });
    let biggest = biggest
        .into_iter()
        .map(|(bytes, path)| Biggest {
            name: path
                .strip_prefix(folder)
                .unwrap_or(&path)
                .display()
                .to_string(),
            bytes,
        })
        .collect();
    let summary = FolderSummary {
        kinds,
        biggest,
        pictures: u32::try_from(pictures.len()).unwrap_or(0),
        complete,
    };
    (summary, pictures)
}

fn keep_biggest(biggest: &mut Vec<(u64, PathBuf)>, bytes: u64, path: &Path) {
    if biggest.len() == BIGGEST && biggest.last().is_some_and(|(least, _)| *least >= bytes) {
        return;
    }
    let at = biggest.partition_point(|(other, _)| *other >= bytes);
    biggest.insert(at, (bytes, path.to_owned()));
    biggest.truncate(BIGGEST);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;
    use swipesort_domain::{Reach, Zone, ZoneReason};
    use swipesort_fixtures::Sandbox;

    #[test]
    fn a_folder_is_told_by_kinds_biggest_files_and_pictures() {
        let disk = Sandbox::new();
        disk.file("Trip/a.jpg", "x".repeat(30));
        disk.file("Trip/b.png", "x".repeat(10));
        disk.file("Trip/notes/day1.txt", "x".repeat(5));
        disk.file("Trip/film.mp4", "x".repeat(100));
        disk.file("Trip/Secret/hidden.jpg", "x".repeat(500));
        let trip = disk.path("Trip");
        let zones = ProtectedZones::new([Zone::new(
            &disk.path("Trip/Secret"),
            Reach::Everything,
            ZoneReason::UserChoice,
        )]);

        let (summary, pictures) = summarize(&trip, &zones);

        let kinds: Vec<_> = summary
            .kinds
            .iter()
            .map(|share| (share.category, share.bytes, share.files))
            .collect();
        assert_eq!(
            kinds,
            [
                (Category::Video, 100, 1),
                (Category::Image, 40, 2),
                (Category::Text, 5, 1)
            ]
        );
        let biggest: Vec<_> = summary
            .biggest
            .iter()
            .map(|file| file.name.as_str())
            .collect();
        assert_eq!(biggest, ["film.mp4", "a.jpg", "b.png", r"notes\day1.txt"]);
        assert_eq!(summary.pictures, 2);
        assert_eq!(pictures.len(), 2);
        assert!(summary.complete);
    }

    #[test]
    fn only_the_five_biggest_are_kept() {
        let mut biggest = Vec::new();
        for bytes in [3, 9, 1, 7, 5, 8, 2] {
            keep_biggest(&mut biggest, bytes, Path::new("x"));
        }
        let sizes: Vec<_> = biggest.iter().map(|(bytes, _)| *bytes).collect();
        assert_eq!(sizes, [9, 8, 7, 5, 3]);
    }
}
