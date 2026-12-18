//! Names that the user writes for a file or a folder. They are checked here,
//! before they become a decision, so that the window can say what is wrong
//! instead of the batch failing later.

use std::fs;
use std::io;

use swipesort_domain::{Location, RelativePath};

use crate::error::AppError;

/// Characters that Windows does not allow in a name.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Names that Windows keeps for devices, with or without an extension.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The longest name Windows accepts, in UTF-16 units.
const LONGEST: usize = 255;

/// The name as Windows will keep it, or why it cannot be one.
pub(crate) fn valid_name(written: &str) -> Result<&str, AppError> {
    let name = written.trim();
    let device = name.split('.').next().unwrap_or_default().trim_end();
    let wrong = name.is_empty()
        || name.encode_utf16().count() > LONGEST
        || name.ends_with('.')
        || name
            .chars()
            .any(|letter| letter.is_control() || FORBIDDEN.contains(&letter))
        || RESERVED
            .iter()
            .any(|reserved| device.eq_ignore_ascii_case(reserved));
    if wrong {
        Err(AppError::InvalidName)
    } else {
        Ok(name)
    }
}

/// Where an entry goes with the name the user wrote: in `folder`, which must
/// not hold anything with that name. Windows does not tell `a.jpg` from
/// `A.JPG`, so changing only capitals is not a new name yet.
pub(crate) fn named_in(
    folder: Option<&Location>,
    here: &Location,
    name: &str,
    root: &std::path::Path,
) -> Result<RelativePath, AppError> {
    let name = valid_name(name)?;
    let own_folder = here.path.parent();
    let to = match folder.map(|folder| &folder.path).or(own_folder.as_ref()) {
        Some(folder) => folder.join(name),
        // At the root of the disk.
        None => RelativePath::new(name),
    }
    .map_err(|_| AppError::InvalidName)?;
    if to.key() == here.path.key() {
        return Err(AppError::SameName);
    }
    match fs::symlink_metadata(to.under(root)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(to),
        Err(error) => Err(AppError::Io(error)),
        Ok(_) => Err(AppError::NameTaken),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;
    use swipesort_domain::VolumeId;

    #[test]
    fn a_name_is_trimmed_and_checked_as_windows_does() {
        assert_eq!(
            valid_name("  factura marzo.pdf ").unwrap(),
            "factura marzo.pdf"
        );
        assert_eq!(valid_name(".gitignore").unwrap(), ".gitignore");
        for wrong in [
            "",
            "   ",
            "a/b.txt",
            r"a\b.txt",
            "a:b",
            "¿qué?.txt",
            "nota.",
            "..",
            "con",
            "CON.txt",
            "lpt1.log",
            "tab\there",
        ] {
            assert!(valid_name(wrong).is_err(), "{wrong:?}");
        }
        assert!(valid_name("console.txt").is_ok());
        assert!(valid_name(&"a".repeat(LONGEST)).is_ok());
        assert!(valid_name(&"a".repeat(LONGEST + 1)).is_err());
    }

    #[test]
    #[allow(clippy::disallowed_methods, reason = "it creates its own files")]
    fn a_new_name_must_be_free_and_really_new() {
        let disk = tempfile::tempdir().unwrap();
        let root = disk.path();
        std::fs::create_dir_all(root.join(r"Descargas\Fotos")).unwrap();
        std::fs::write(root.join(r"Descargas\a.pdf"), "a").unwrap();
        std::fs::write(root.join(r"Descargas\b.pdf"), "b").unwrap();
        let here = Location {
            volume: VolumeId(1),
            path: RelativePath::new(r"Descargas\a.pdf").unwrap(),
        };
        let path = |text: &str| RelativePath::new(text).unwrap();

        // In its own folder.
        assert_eq!(
            named_in(None, &here, "luz.pdf", root).unwrap(),
            path(r"Descargas\luz.pdf")
        );
        assert!(matches!(
            named_in(None, &here, "b.pdf", root),
            Err(AppError::NameTaken)
        ));
        assert!(matches!(
            named_in(None, &here, "A.PDF", root),
            Err(AppError::SameName)
        ));
        // In another folder, where its own name is free.
        let photos = Location {
            volume: VolumeId(1),
            path: path(r"Descargas\Fotos"),
        };
        assert_eq!(
            named_in(Some(&photos), &here, "a.pdf", root).unwrap(),
            path(r"Descargas\Fotos\a.pdf")
        );
        assert!(matches!(
            named_in(None, &here, "x/y.pdf", root),
            Err(AppError::InvalidName)
        ));
    }
}
