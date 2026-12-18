//! Where each thing could go (RF-40, RF-42, RF-43). The rules follow the template
//! of themes; what the user has done before comes first. Each proposal says why,
//! and how sure it is.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use chrono::{DateTime, Datelike, Local};
use serde::Serialize;
use swipesort_domain::{Item, ItemKind, Location, ProjectKind, RelativePath, Timestamp, VolumeId};
use ts_rs::TS;

use crate::category::{Category, extension_of};
use crate::learning::{Habit, Learning};
use crate::settings::Themes;

/// Why a place is proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Reason {
    /// The user took this kind of thing there `times` of the `of` times they
    /// decided about it.
    Habit {
        /// Times there.
        times: u32,
        /// Decisions about this kind, whatever they were.
        of: u32,
    },
    /// It is a screenshot.
    Screenshot,
    /// It is a photo or a video of a camera or a phone, from that year.
    Photo {
        /// The year.
        year: i32,
        /// Where the year comes from.
        from: YearSource,
    },
    /// It is a document.
    Document,
    /// It is a recording.
    Recording,
    /// It is a guitar tablature.
    Tab,
    /// It is a project of a music program.
    MusicProject,
    /// It is a project of code or of a game.
    Project,
    /// It is a program that runs without being installed.
    Portable,
}

/// Where the year of a photo comes from, in the order they are trusted (RF-42).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum YearSource {
    /// The date the camera saved inside the file.
    Inside,
    /// The date in its name.
    Name,
    /// The last time it was changed.
    Changed,
}

/// How sure a proposal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    /// A guess.
    Low,
    /// Likely.
    Medium,
    /// Clear.
    High,
}

/// A place for a card, on a disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Suggestion {
    pub(crate) volume: VolumeId,
    pub(crate) folder: RelativePath,
    pub(crate) reason: Reason,
    pub(crate) confidence: Confidence,
}

/// What the rules need to know.
pub(crate) struct Places<'a> {
    /// The folder of destinations, where the themes are.
    pub(crate) root: Option<&'a Location>,
    pub(crate) themes: &'a Themes,
    pub(crate) learning: &'a Learning,
}

/// Where an entry could go, if anywhere.
pub(crate) fn suggest(item: &Item, at: &Location, places: &Places<'_>) -> Option<Suggestion> {
    if let Some(habit) = places.learning.habit(at.volume, &item.path, item.kind) {
        let confidence = habit_confidence(&habit);
        return Some(Suggestion {
            volume: at.volume,
            folder: habit.folder,
            reason: Reason::Habit {
                times: habit.times,
                of: habit.of,
            },
            confidence,
        });
    }
    let (theme, extra, reason, confidence) = by_rule(item, places.themes)?;
    let root = places.root?;
    let mut folder = RelativePath::new(theme)
        .ok()
        .map(|theme| root.path.join(theme.as_path()))?
        .ok()?;
    if let Some(extra) = extra {
        folder = folder.join(extra).ok()?;
    }
    Some(Suggestion {
        volume: root.volume,
        folder,
        reason,
        confidence,
    })
}

/// A habit is sure when most of these things went there, and only a guess
/// when most of them stayed.
fn habit_confidence(habit: &Habit) -> Confidence {
    if habit.times >= 5 && habit.times * 2 >= habit.of {
        Confidence::High
    } else if habit.times * 4 >= habit.of {
        Confidence::Medium
    } else {
        Confidence::Low
    }
}

type Rule<'a> = (&'a str, Option<String>, Reason, Confidence);

fn by_rule<'a>(item: &Item, themes: &'a Themes) -> Option<Rule<'a>> {
    match item.kind {
        ItemKind::Project(ProjectKind::Reaper | ProjectKind::Music) => Some((
            &themes.music_projects,
            None,
            Reason::MusicProject,
            Confidence::High,
        )),
        ItemKind::Project(ProjectKind::PortableProgram) => {
            Some((&themes.portable, None, Reason::Portable, Confidence::High))
        }
        ItemKind::Project(
            ProjectKind::Git
            | ProjectKind::GitWorktree
            | ProjectKind::Code
            | ProjectKind::PythonEnvironment
            | ProjectKind::Game,
        ) => Some((&themes.projects, None, Reason::Project, Confidence::Medium)),
        ItemKind::File => by_file_rule(item, themes),
        ItemKind::Project(ProjectKind::Media) | ItemKind::Folder | ItemKind::Link => None,
    }
}

fn by_file_rule<'a>(item: &Item, themes: &'a Themes) -> Option<Rule<'a>> {
    let name = item.path.file_name()?.to_string_lossy().to_lowercase();
    match Category::of(&item.path) {
        Category::Image if is_screenshot(&name) => Some((
            &themes.screenshots,
            None,
            Reason::Screenshot,
            Confidence::High,
        )),
        Category::Image | Category::Video => {
            let inside = year_inside(&item.path);
            if inside.is_none() && !looks_like_camera(&name) {
                return None;
            }
            let (year, from) = photo_year(&name, inside, item.stamp.modified);
            let confidence = if from == YearSource::Changed {
                Confidence::Medium
            } else {
                Confidence::High
            };
            Some((
                &themes.photos,
                Some(year.to_string()),
                Reason::Photo { year, from },
                confidence,
            ))
        }
        Category::Audio if sounds_like_recording(&name) => Some((
            &themes.recordings,
            None,
            Reason::Recording,
            Confidence::Medium,
        )),
        Category::Tab => Some((&themes.tabs, None, Reason::Tab, Confidence::High)),
        Category::Document => Some((&themes.documents, None, Reason::Document, Confidence::Low)),
        _ => None,
    }
}

const SCREENSHOTS: &[&str] = &[
    "screenshot",
    "screen shot",
    "captura de pantalla",
    "captura",
    "recorte de pantalla",
    "snip",
];

/// Whether the name is the one Windows, a phone or a snipping tool gives.
pub(crate) fn is_screenshot(name: &str) -> bool {
    let name = name.to_lowercase();
    SCREENSHOTS.iter().any(|start| name.starts_with(start))
}

const CAMERAS: &[&str] = &[
    "img_",
    "img-",
    "dsc",
    "dcim",
    "pxl_",
    "vid_",
    "vid-",
    "mvimg",
    "pano_",
    "burst",
    "photo",
    "foto",
    "whatsapp image",
    "whatsapp video",
    "gopr",
    "mov_",
    "p_20",
];

fn looks_like_camera(name: &str) -> bool {
    CAMERAS.iter().any(|start| name.starts_with(start))
}

const RECORDINGS: &[&str] = &[
    "grabaci",
    "recording",
    "voice",
    "nota de voz",
    "audio_",
    "ptt-",
    "rec_",
    "memo",
];

fn sounds_like_recording(name: &str) -> bool {
    RECORDINGS.iter().any(|word| name.contains(word))
}

/// The year of a photo: inside the file, else in its name, else its last change.
pub(crate) fn photo_year(name: &str, inside: Option<i32>, changed: Timestamp) -> (i32, YearSource) {
    let latest = local_year(Timestamp::now()) + 1;
    if let Some(year) = inside.filter(|year| (1990..=latest).contains(year)) {
        return (year, YearSource::Inside);
    }
    if let Some(year) = year_in_name(name, latest) {
        return (year, YearSource::Name);
    }
    (local_year(changed), YearSource::Changed)
}

/// The year in which a moment falls, here.
pub(crate) fn local_year(at: Timestamp) -> i32 {
    local(at).year()
}

/// The month in which a moment falls, here, from 1 to 12.
pub(crate) fn local_month(at: Timestamp) -> u32 {
    local(at).month()
}

fn local(at: Timestamp) -> DateTime<Local> {
    DateTime::from_timestamp_micros(at.as_micros())
        .unwrap_or_default()
        .with_timezone(&Local)
}

/// The year of the date that the camera saved in the file.
fn year_inside(path: &Path) -> Option<i32> {
    let readable = ["jpg", "jpeg", "tif", "tiff", "heic", "heif", "png", "webp"];
    if !readable.contains(&extension_of(path).as_str()) {
        return None;
    }
    let mut reader = BufReader::new(File::open(path).ok()?);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    let field = [exif::Tag::DateTimeOriginal, exif::Tag::DateTime]
        .into_iter()
        .find_map(|tag| exif.get_field(tag, exif::In::PRIMARY))?;
    let exif::Value::Ascii(texts) = &field.value else {
        return None;
    };
    let date = exif::DateTime::from_ascii(texts.first()?).ok()?;
    Some(i32::from(date.year))
}

/// A date written in a name: `20230812`, `2023-08-12`, `2023_08_12`...
fn year_in_name(name: &str, latest: i32) -> Option<i32> {
    let bytes = name.as_bytes();
    let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
    let number =
        |from: usize, length: usize| -> Option<u32> { name.get(from..from + length)?.parse().ok() };
    let valid = |year: u32, month: u32, day: u32| {
        let year = i32::try_from(year).ok()?;
        ((1990..=latest).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day))
            .then_some(year)
    };
    for start in 0..bytes.len() {
        if start > 0 && digit(start - 1) {
            continue;
        }
        let run = (start..bytes.len()).take_while(|&at| digit(at)).count();
        if (run == 8 || run == 14)
            && let Some(year) = valid(
                number(start, 4)?,
                number(start + 4, 2)?,
                number(start + 6, 2)?,
            )
        {
            return Some(year);
        }
        let separated = run == 4
            && matches!(bytes.get(start + 4), Some(b'-' | b'_' | b'.'))
            && digit(start + 5)
            && digit(start + 6)
            && bytes.get(start + 7) == bytes.get(start + 4)
            && digit(start + 8)
            && digit(start + 9);
        if separated
            && let Some(year) = valid(
                number(start, 4)?,
                number(start + 5, 2)?,
                number(start + 8, 2)?,
            )
        {
            return Some(year);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;
    use crate::test_items::{file, folder, project};
    use swipesort_domain::VolumeId;

    fn places<'a>(root: &'a Location, themes: &'a Themes, learning: &'a Learning) -> Places<'a> {
        Places {
            root: Some(root),
            themes,
            learning,
        }
    }

    fn root() -> Location {
        Location {
            volume: VolumeId(1),
            path: RelativePath::new(r"Users\Ejemplo\Documents").unwrap(),
        }
    }

    fn suggested(item: &Item) -> Option<(String, Reason)> {
        let (root, themes, learning) = (root(), Themes::default(), Learning::default());
        let at = Location {
            volume: VolumeId(1),
            path: RelativePath::new(r"Users\Ejemplo\Downloads\x").unwrap(),
        };
        suggest(item, &at, &places(&root, &themes, &learning))
            .map(|found| (found.folder.as_path().display().to_string(), found.reason))
    }

    #[test]
    fn each_theme_has_its_folder() {
        let (folder_of, reason) =
            suggested(&file("Captura de pantalla 2023-03-01.png", 1, 0)).unwrap();
        assert_eq!(folder_of, r"Users\Ejemplo\Documents\Personal\Capturas");
        assert_eq!(reason, Reason::Screenshot);
        let (folder_of, _) = suggested(&file("riff.gp5", 1, 0)).unwrap();
        assert_eq!(folder_of, r"Users\Ejemplo\Documents\Música\Tablaturas");
        let (folder_of, _) = suggested(&project("Demo", ProjectKind::Reaper)).unwrap();
        assert_eq!(folder_of, r"Users\Ejemplo\Documents\Música\Proyectos");
        assert_eq!(suggested(&file("setup.exe", 1, 0)), None);
        assert_eq!(suggested(&folder("Old", 1, 0)), None);
    }

    #[test]
    fn photos_go_to_the_year_in_their_name() {
        let (folder_of, reason) = suggested(&file("IMG_20230812_2041.jpg", 1, 0)).unwrap();
        assert_eq!(
            folder_of,
            r"Users\Ejemplo\Documents\Personal\Fotos y vídeos\2023"
        );
        assert_eq!(
            reason,
            Reason::Photo {
                year: 2023,
                from: YearSource::Name
            }
        );
        // A picture that is not from a camera has no rule.
        assert_eq!(suggested(&file("logo.png", 1, 0)), None);
    }

    #[test]
    fn a_habit_comes_before_the_rules() {
        let (root, themes, mut learning) = (root(), Themes::default(), Learning::default());
        let to = |path: &str| swipesort_domain::Choice::Move {
            to: RelativePath::new(path).unwrap(),
        };
        for name in ["a.gp5", "b.gp5"] {
            let source = Location {
                volume: VolumeId(1),
                path: RelativePath::new(format!(r"Descargas\{name}")).unwrap(),
            };
            learning.note(&source, ItemKind::File, &to(&format!(r"Guitarra\{name}")));
        }
        let item = file("c.gp5", 1, 0);
        let found = suggest(&item, &root, &places(&root, &themes, &learning)).unwrap();
        assert_eq!(found.folder, RelativePath::new("Guitarra").unwrap());
        assert_eq!(found.reason, Reason::Habit { times: 2, of: 2 });
        assert_eq!(found.confidence, Confidence::Medium);

        // Most of them stayed where they were: the habit is only a guess.
        for name in [
            "d.gp5", "e.gp5", "f.gp5", "g.gp5", "h.gp5", "i.gp5", "j.gp5",
        ] {
            let source = Location {
                volume: VolumeId(1),
                path: RelativePath::new(format!(r"Descargas\{name}")).unwrap(),
            };
            learning.note(&source, ItemKind::File, &swipesort_domain::Choice::Keep);
        }
        let found = suggest(&item, &root, &places(&root, &themes, &learning)).unwrap();
        assert_eq!(found.reason, Reason::Habit { times: 2, of: 9 });
        assert_eq!(found.confidence, Confidence::Low);
    }

    #[test]
    fn the_year_comes_from_inside_then_the_name_then_the_last_change() {
        let changed = Timestamp::from_micros(1_600_000_000_000_000);
        let changed_year = local_year(changed);
        assert_eq!(
            photo_year("img_20190101.jpg", Some(2017), changed),
            (2017, YearSource::Inside)
        );
        assert_eq!(
            photo_year("img_20190101.jpg", None, changed),
            (2019, YearSource::Name)
        );
        assert_eq!(
            photo_year("img.jpg", Some(1200), changed),
            (changed_year, YearSource::Changed)
        );
    }

    #[test]
    fn dates_in_names_are_found_however_they_are_written() {
        assert_eq!(year_in_name("img_20230812_2041", 2030), Some(2023));
        assert_eq!(year_in_name("pxl_20210101_123456789", 2030), Some(2021));
        assert_eq!(year_in_name("20220304150000", 2030), Some(2022));
        assert_eq!(
            year_in_name("whatsapp image 2020-05-06 at 10.11", 2030),
            Some(2020)
        );
        assert_eq!(year_in_name("scan_2018_11_30", 2030), Some(2018));
        assert_eq!(year_in_name("1691872861000", 2030), None);
        assert_eq!(year_in_name("20231340", 2030), None);
        assert_eq!(year_in_name("20990101", 2030), None);
        assert_eq!(year_in_name("2023-08_12", 2030), None);
    }
}
