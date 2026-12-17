//! The cards of a folder: which entries make one card together (RF-19), and in
//! which order they come out (RF-18).

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use swipesort_domain::{Item, ItemKind, Timestamp};

use crate::category::Category;
use crate::destinations::{is_screenshot, local_month, local_year};
use crate::hints::is_easy;
use crate::view::{CardId, GroupReason, GroupView};

/// One card: an entry, or several that clearly go together.
#[derive(Debug, Clone)]
pub(crate) struct Card {
    pub(crate) id: CardId,
    /// Never empty. The first one names the card.
    pub(crate) items: Vec<Item>,
    pub(crate) group: Option<GroupView>,
    /// It is quick to decide about, so it comes first.
    pub(crate) easy: bool,
}

impl Card {
    pub(crate) fn main(&self) -> &Item {
        &self.items[0]
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.items.iter().map(|item| item.contents.bytes).sum()
    }

    pub(crate) fn name(&self) -> String {
        self.main()
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Which card comes first: the easy ones, then the biggest.
    pub(crate) fn order(&self, other: &Self) -> Ordering {
        other
            .easy
            .cmp(&self.easy)
            .then_with(|| other.bytes().cmp(&self.bytes()))
            .then_with(|| self.name().cmp(&other.name()))
    }
}

/// Files that are fewer than this do not make a group.
const LEAST_IN_GROUP: usize = 3;

/// Separates the screenshots that share month from the rest of the files.
pub(crate) fn group(files: Vec<Item>) -> (Vec<(GroupView, Vec<Item>)>, Vec<Item>) {
    let mut by_month: BTreeMap<(i32, u32), Vec<Item>> = BTreeMap::new();
    let mut rest = Vec::new();
    for item in files {
        let name = item
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_one = item.kind == ItemKind::File
            && Category::of(&item.path) == Category::Image
            && is_screenshot(&name);
        if is_one {
            let at = item.stamp.modified;
            by_month
                .entry((local_year(at), local_month(at)))
                .or_default()
                .push(item);
        } else {
            rest.push(item);
        }
    }
    let mut groups = Vec::new();
    for ((year, month), mut items) in by_month {
        if items.len() < LEAST_IN_GROUP {
            rest.append(&mut items);
            continue;
        }
        items.sort_by(|one, other| one.path.cmp(&other.path));
        let view = GroupView {
            reason: GroupReason::Screenshots,
            count: u32::try_from(items.len()).unwrap_or(u32::MAX),
            year,
            month,
        };
        groups.push((view, items));
    }
    (groups, rest)
}

/// Makes the cards of some entries of a folder, numbering them from `next`.
pub(crate) fn cards_of(
    items: Vec<Item>,
    folders: &HashSet<String>,
    now: Timestamp,
    next: &mut u32,
) -> Vec<Card> {
    let mut take_id = || {
        let id = CardId(*next);
        *next += 1;
        id
    };
    let (files, others): (Vec<Item>, Vec<Item>) = items
        .into_iter()
        .partition(|item| item.kind == ItemKind::File);
    let (groups, files) = group(files);
    let mut cards = Vec::new();
    for (view, items) in groups {
        cards.push(Card {
            id: take_id(),
            items,
            group: Some(view),
            easy: false,
        });
    }
    for item in files.into_iter().chain(others) {
        cards.push(Card {
            id: take_id(),
            easy: is_easy(&item, folders, now),
            items: vec![item],
            group: None,
        });
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_items::{file, folder};

    const MARCH_2023: i64 = 1_678_000_000_000;
    const MAY_2023: i64 = 1_684_000_000_000;

    #[test]
    fn screenshots_of_the_same_month_make_one_card() {
        let files = vec![
            file("Captura de pantalla 1.png", 1, MARCH_2023),
            file("Screenshot 2.png", 1, MARCH_2023),
            file("captura 3.png", 1, MARCH_2023),
            file("Screenshot 4.png", 1, MAY_2023),
            file("photo.png", 1, MARCH_2023),
        ];
        let (groups, rest) = group(files);
        assert_eq!(groups.len(), 1);
        let (view, items) = &groups[0];
        assert_eq!((view.count, view.year, view.month), (3, 2023, 3));
        assert_eq!(items.len(), 3);
        let mut left: Vec<_> = rest
            .iter()
            .map(|item| item.path.file_name().unwrap().to_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["Screenshot 4.png", "photo.png"]);
    }

    #[test]
    fn easy_cards_come_first_and_then_the_biggest() {
        let now = Timestamp::from_micros(MAY_2023 * 1000);
        let folders: HashSet<String> = ["fotos".to_owned()].into();
        let mut next = 7;
        let items = vec![
            file("small.txt", 10, MARCH_2023),
            folder("Huge", 10_000, MARCH_2023),
            file("fotos.zip", 5, MARCH_2023),
            file("medium.txt", 100, MARCH_2023),
        ];
        let mut cards = cards_of(items, &folders, now, &mut next);
        cards.sort_by(Card::order);
        let names: Vec<_> = cards.iter().map(Card::name).collect();
        assert_eq!(names, ["fotos.zip", "Huge", "medium.txt", "small.txt"]);
        let mut ids: Vec<_> = cards.iter().map(|card| card.id.0).collect();
        ids.sort_unstable();
        assert_eq!(ids, [7, 8, 9, 10]);
        assert_eq!(next, 11);
    }
}
