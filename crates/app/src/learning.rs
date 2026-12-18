//! What the user's own decisions teach (RF-43): what they usually do with each
//! kind of thing, and where they usually take it. It starts from the history and
//! learns from every new decision.

use std::collections::HashMap;
use std::path::Path;

use swipesort_domain::{Choice, ItemKind, Location, RelativePath, VolumeId};

use crate::category::extension_of;

/// How often the user chose each thing for one kind of entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    pub(crate) kept: u32,
    pub(crate) out: u32,
    pub(crate) moved: u32,
    pub(crate) later: u32,
    places: HashMap<(VolumeId, RelativePath), u32>,
}

impl Tally {
    pub(crate) const fn total(&self) -> u32 {
        self.kept + self.out + self.moved + self.later
    }
}

/// A place the user takes this kind of thing to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Habit {
    pub(crate) folder: RelativePath,
    /// Times it went there.
    pub(crate) times: u32,
    /// Decisions about this kind of thing, whatever they were.
    pub(crate) of: u32,
}

/// What has been learned so far.
#[derive(Debug, Default)]
pub(crate) struct Learning {
    by_kind: HashMap<String, Tally>,
}

/// Moves to one place, of all moves, from which it becomes a habit.
const LEAST_TIMES: u32 = 2;
const LEAST_SHARE_PERCENT: u32 = 60;

impl Learning {
    /// Notes one decision about the entry at `source`.
    pub(crate) fn note(&mut self, source: &Location, kind: ItemKind, choice: &Choice) {
        let tally = self
            .by_kind
            .entry(key(source.path.as_path(), kind))
            .or_default();
        match moved_to(source, choice) {
            Some(folder) => {
                tally.moved += 1;
                *tally.places.entry((source.volume, folder)).or_default() += 1;
            }
            None => match choice {
                Choice::SetAside => tally.out += 1,
                Choice::Later => tally.later += 1,
                Choice::Keep | Choice::Move { .. } => tally.kept += 1,
            },
        }
    }

    /// Takes back a decision that was undone.
    pub(crate) fn forget(&mut self, source: &Location, kind: ItemKind, choice: &Choice) {
        let Some(tally) = self.by_kind.get_mut(&key(source.path.as_path(), kind)) else {
            return;
        };
        let less = |count: &mut u32| *count = count.saturating_sub(1);
        match moved_to(source, choice) {
            Some(folder) => {
                less(&mut tally.moved);
                if let Some(count) = tally.places.get_mut(&(source.volume, folder)) {
                    less(count);
                }
            }
            None => match choice {
                Choice::SetAside => less(&mut tally.out),
                Choice::Later => less(&mut tally.later),
                Choice::Keep | Choice::Move { .. } => less(&mut tally.kept),
            },
        }
    }

    /// What the user did with this kind of entry.
    pub(crate) fn tally(&self, path: &Path, kind: ItemKind) -> Option<&Tally> {
        self.by_kind.get(&key(path, kind))
    }

    /// The place where the user usually takes this kind of entry, on its disk.
    pub(crate) fn habit(&self, volume: VolumeId, path: &Path, kind: ItemKind) -> Option<Habit> {
        let tally = self.tally(path, kind)?;
        let ((_, folder), times) = tally
            .places
            .iter()
            .filter(|((on, _), _)| *on == volume)
            .max_by(|(one, a), (other, b)| a.cmp(b).then_with(|| other.1.cmp(&one.1)))?;
        let often = *times >= LEAST_TIMES && times * 100 >= tally.moved * LEAST_SHARE_PERCENT;
        often.then(|| Habit {
            folder: folder.clone(),
            times: *times,
            of: tally.total(),
        })
    }
}

/// The folder an entry was taken to. A new name in its own folder is not a
/// place to learn: the entry stays where it was.
fn moved_to(source: &Location, choice: &Choice) -> Option<RelativePath> {
    let Choice::Move { to } = choice else {
        return None;
    };
    let folder = to.parent()?;
    let own = source.path.parent();
    (own.map(|own| own.key()) != Some(folder.key())).then_some(folder)
}

/// Entries are alike when they are files of the same extension, or projects of
/// the same kind, or folders.
fn key(path: &Path, kind: ItemKind) -> String {
    match kind {
        ItemKind::File => format!("file:{}", extension_of(path)),
        ItemKind::Project(project) => format!("project:{}", project.as_str()),
        ItemKind::Folder => "folder".to_owned(),
        ItemKind::Link => "link".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;

    const DISK: VolumeId = VolumeId(1);

    fn to(path: &str) -> Choice {
        Choice::Move {
            to: RelativePath::new(path).unwrap(),
        }
    }

    fn at(path: &str) -> Location {
        Location {
            volume: DISK,
            path: RelativePath::new(path).unwrap(),
        }
    }

    #[test]
    fn a_place_becomes_a_habit_when_it_is_the_usual_one() {
        let mut learning = Learning::default();
        let tab = Path::new("riff.gp5");
        let file = ItemKind::File;
        learning.note(&at(r"Descargas\riff.gp5"), file, &to(r"Music\Tabs\a.gp5"));
        assert_eq!(learning.habit(DISK, tab, file), None);

        learning.note(&at(r"Descargas\B.GP5"), file, &to(r"Music\Tabs\b.gp5"));
        learning.note(&at(r"Descargas\c.gp5"), file, &to(r"Other\c.gp5"));
        let habit = learning.habit(DISK, tab, file).unwrap();
        assert_eq!(habit.folder, RelativePath::new(r"Music\Tabs").unwrap());
        assert_eq!((habit.times, habit.of), (2, 3));

        // On another disk, there is no habit yet.
        assert_eq!(learning.habit(VolumeId(2), tab, file), None);
        // Nor for another kind of file.
        assert_eq!(learning.habit(DISK, Path::new("a.pdf"), file), None);
    }

    #[test]
    fn a_scattered_habit_is_not_one() {
        let mut learning = Learning::default();
        for folder in ["A", "A", "B", "C", "D"] {
            learning.note(
                &at(r"Descargas\x.pdf"),
                ItemKind::File,
                &to(&format!(r"{folder}\x.pdf")),
            );
        }
        assert_eq!(
            learning.habit(DISK, Path::new("a.pdf"), ItemKind::File),
            None
        );
    }

    #[test]
    fn a_new_name_in_its_own_folder_is_not_a_place() {
        let mut learning = Learning::default();
        let pdf = Path::new("a.pdf");
        for name in ["luz", "agua", "gas"] {
            learning.note(
                &at(r"Descargas\x.pdf"),
                ItemKind::File,
                &to(&format!(r"descargas\{name}.pdf")),
            );
        }
        assert_eq!(learning.habit(DISK, pdf, ItemKind::File), None);
        let tally = learning.tally(pdf, ItemKind::File).unwrap();
        assert_eq!((tally.kept, tally.moved), (3, 0));
        learning.forget(
            &at(r"Descargas\x.pdf"),
            ItemKind::File,
            &to(r"Descargas\luz.pdf"),
        );
        assert_eq!(learning.tally(pdf, ItemKind::File).unwrap().kept, 2);
    }

    #[test]
    fn what_is_undone_is_forgotten() {
        let mut learning = Learning::default();
        let pdf = Path::new("a.pdf");
        let source = at(r"Descargas\a.pdf");
        learning.note(&source, ItemKind::File, &Choice::SetAside);
        learning.note(&source, ItemKind::File, &Choice::Keep);
        learning.forget(&source, ItemKind::File, &Choice::SetAside);
        let tally = learning.tally(pdf, ItemKind::File).unwrap();
        assert_eq!((tally.kept, tally.out, tally.total()), (1, 0, 1));
    }
}
