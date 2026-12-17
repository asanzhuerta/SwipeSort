use std::path::{Component, Path, Prefix};

/// A path as Windows compares it: letter case does not count, and neither does
/// the `\\?\` prefix that lifts the 260 character limit.
///
/// Names that are not valid Unicode are compared approximately. Two of them may
/// look equal when they are not, which only ever makes SwipeSort more cautious.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PathKey(Vec<String>);

impl PathKey {
    /// The key of `path`. `.` and `..` are kept as they are: callers work with
    /// canonical paths.
    pub fn of(path: &Path) -> Self {
        Self(path.components().filter_map(component_key).collect())
    }

    /// Whether this path is `folder` or something inside it.
    pub fn is_in(&self, folder: &Self) -> bool {
        self.0.starts_with(&folder.0)
    }

    /// Whether this path is inside `folder`, without being `folder` itself.
    pub fn is_strictly_in(&self, folder: &Self) -> bool {
        self.0.len() > folder.0.len() && self.is_in(folder)
    }

    /// How many levels deep the path is.
    pub fn depth(&self) -> usize {
        self.0.len()
    }
}

fn component_key(component: Component<'_>) -> Option<String> {
    match component {
        Component::Prefix(prefix) => Some(match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                format!("{}:", char::from(letter.to_ascii_uppercase()))
            }
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => upper(&format!(
                r"\\{}\{}",
                server.to_string_lossy(),
                share.to_string_lossy()
            )),
            Prefix::Verbatim(name) | Prefix::DeviceNS(name) => upper(&name.to_string_lossy()),
        }),
        // On Windows the drive already says that the path is absolute.
        Component::RootDir => (!cfg!(windows)).then(|| "/".to_owned()),
        Component::CurDir => Some(".".to_owned()),
        Component::ParentDir => Some("..".to_owned()),
        Component::Normal(name) => Some(upper(&name.to_string_lossy())),
    }
}

/// Upper case the way NTFS does it: one character always maps to one character,
/// so `ß` stays as it is instead of becoming `SS`.
fn upper(name: &str) -> String {
    name.chars()
        .map(|character| {
            let mut mapped = character.to_uppercase();
            match (mapped.next(), mapped.next()) {
                (Some(single), None) => single,
                _ => character,
            }
        })
        .collect()
}

/// The path as a person expects to read it, without the `\\?\` prefix.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(path: &str) -> PathKey {
        PathKey::of(Path::new(path))
    }

    #[test]
    fn case_does_not_matter() {
        assert_eq!(key("Música/Año"), key("MÚSICA/AÑO"));
    }

    #[test]
    fn sharp_s_is_not_two_letters() {
        assert_ne!(key("straße"), key("strasse"));
    }

    #[test]
    fn a_shared_beginning_is_not_a_shared_folder() {
        assert!(!key("Docs/Work 2").is_in(&key("Docs/Work")));
        assert!(key("Docs/Work/2").is_in(&key("Docs/Work")));
    }

    #[test]
    fn a_folder_is_in_itself_but_not_strictly() {
        assert!(key("Docs").is_in(&key("docs")));
        assert!(!key("Docs").is_strictly_in(&key("docs")));
    }

    #[cfg(windows)]
    #[test]
    fn the_long_path_prefix_does_not_matter() {
        assert_eq!(key(r"\\?\c:\Users\Example"), key(r"C:\users\example\"));
        assert_eq!(key(r"\\?\UNC\nas\disk\a"), key(r"\\NAS\disk\a"));
    }

    #[test]
    fn people_do_not_see_the_prefix() {
        assert_eq!(display_path(Path::new(r"\\?\C:\a\b")), r"C:\a\b");
        assert_eq!(display_path(Path::new(r"\\?\UNC\nas\disk")), r"\\nas\disk");
        assert_eq!(display_path(Path::new("a/b")), "a/b");
    }
}
