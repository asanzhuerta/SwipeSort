use serde::{Deserialize, Serialize};
use swipesort_domain::{Item, ItemKind, Timestamp};
use ts_rs::TS;

use crate::category::{Category, extension_of};
use crate::view::millis;

/// What the user wants to see in the deck (RF-12). Everything is allowed when a
/// list is empty or a limit is missing. It can change halfway through a session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Filters {
    /// Kinds of file. Empty: all of them.
    pub categories: Vec<Category>,
    /// Extensions without the dot, such as `pdf`. Empty: all of them.
    pub extensions: Vec<String>,
    /// Whether folders and projects come out.
    pub folders: bool,
    /// Smallest size, in bytes.
    #[ts(type = "number | null")]
    pub min_bytes: Option<u64>,
    /// Largest size, in bytes.
    #[ts(type = "number | null")]
    pub max_bytes: Option<u64>,
    /// Changed on or after this moment, in milliseconds since 1970.
    #[ts(type = "number | null")]
    pub changed_after: Option<i64>,
    /// Changed before this moment, in milliseconds since 1970.
    #[ts(type = "number | null")]
    pub changed_before: Option<i64>,
}

impl Filters {
    /// Everything, folders included.
    pub fn everything() -> Self {
        Self {
            folders: true,
            ..Self::default()
        }
    }

    /// Whether an entry passes. A folder is judged by itself, not by what it holds.
    pub fn allows(&self, item: &Item) -> bool {
        let is_file = item.kind == ItemKind::File;
        let by_kind = if is_file {
            self.allows_file(item)
        } else {
            self.folders && self.categories.is_empty() && self.extensions.is_empty()
        };
        by_kind && self.allows_size(item.contents.bytes) && self.allows_date(item)
    }

    fn allows_file(&self, item: &Item) -> bool {
        let category = Category::of(&item.path);
        let extension = extension_of(&item.path);
        let category_ok = self.categories.is_empty() || self.categories.contains(&category);
        let extension_ok = self.extensions.is_empty()
            || self.extensions.iter().any(|wanted| {
                wanted
                    .trim_start_matches('.')
                    .eq_ignore_ascii_case(&extension)
            });
        category_ok && extension_ok
    }

    fn allows_size(&self, bytes: u64) -> bool {
        self.min_bytes.is_none_or(|min| bytes >= min)
            && self.max_bytes.is_none_or(|max| bytes <= max)
    }

    fn allows_date(&self, item: &Item) -> bool {
        let changed = millis(changed_at(item));
        self.changed_after.is_none_or(|after| changed >= after)
            && self.changed_before.is_none_or(|before| changed < before)
    }
}

/// When the content really changed last: for a folder, its newest file.
pub(crate) fn changed_at(item: &Item) -> Timestamp {
    item.contents.newest.unwrap_or(item.stamp.modified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_items::{file, folder};

    #[test]
    fn everything_lets_everything_through() {
        let filters = Filters::everything();
        assert!(filters.allows(&file("a.pdf", 10, 0)));
        assert!(filters.allows(&folder("Old", 10, 0)));
    }

    #[test]
    fn a_kind_of_file_leaves_folders_out() {
        let filters = Filters {
            categories: vec![Category::Image],
            ..Filters::everything()
        };
        assert!(filters.allows(&file("a.JPG", 10, 0)));
        assert!(!filters.allows(&file("a.pdf", 10, 0)));
        assert!(!filters.allows(&folder("Photos", 10, 0)));
    }

    #[test]
    fn extensions_are_compared_without_dot_or_case() {
        let filters = Filters {
            extensions: vec![".WAV".to_owned()],
            ..Filters::default()
        };
        assert!(filters.allows(&file("take.wav", 10, 0)));
        assert!(!filters.allows(&file("take.mp3", 10, 0)));
    }

    #[test]
    fn size_and_date_limits_include_their_edge() {
        let filters = Filters {
            min_bytes: Some(10),
            max_bytes: Some(20),
            changed_after: Some(1_000),
            changed_before: Some(2_000),
            ..Filters::everything()
        };
        assert!(filters.allows(&file("a", 10, 1_000)));
        assert!(filters.allows(&file("a", 20, 1_999)));
        assert!(!filters.allows(&file("a", 9, 1_500)));
        assert!(!filters.allows(&file("a", 21, 1_500)));
        assert!(!filters.allows(&file("a", 15, 2_000)));
        assert!(!filters.allows(&file("a", 15, 999)));
    }
}
