use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a file is, for the user: the filters (RF-12) and the folder cards
/// (RF-33) speak in these terms, not in extensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Category {
    /// Photos, screenshots, drawings.
    Image,
    /// Films and clips.
    Video,
    /// Songs, recordings, samples.
    Audio,
    /// PDF, Word, Excel, presentations.
    Document,
    /// Plain text and notes.
    Text,
    /// Compressed files.
    Archive,
    /// Installers of programs.
    Installer,
    /// Source code.
    Code,
    /// Guitar tablatures.
    Tab,
    /// Anything else.
    Other,
}

const GROUPS: &[(Category, &[&str])] = &[
    (
        Category::Image,
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif",
            "svg", "ico", "raw", "cr2", "nef", "arw", "dng", "psd",
        ],
    ),
    (
        Category::Video,
        &[
            "mp4", "mkv", "mov", "avi", "wmv", "webm", "m4v", "mpg", "mpeg", "3gp", "flv",
        ],
    ),
    (
        Category::Audio,
        &[
            "wav", "mp3", "flac", "ogg", "opus", "m4a", "aac", "wma", "aif", "aiff", "mid", "midi",
        ],
    ),
    (
        Category::Document,
        &[
            "pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp",
            "epub",
        ],
    ),
    (
        Category::Text,
        &[
            "txt", "md", "log", "ini", "cfg", "toml", "yaml", "yml", "json", "xml",
        ],
    ),
    (
        Category::Archive,
        &[
            "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "zst", "iso", "cab",
        ],
    ),
    (
        Category::Installer,
        &["exe", "msi", "msix", "appx", "msixbundle"],
    ),
    (
        Category::Code,
        &[
            "rs", "py", "js", "ts", "c", "h", "cpp", "hpp", "cs", "java", "kt", "go", "rb", "php",
            "html", "css", "sql", "sh", "ps1", "bat", "ipynb", "m", "lua",
        ],
    ),
    (
        Category::Tab,
        &["gp", "gp3", "gp4", "gp5", "gpx", "gp7", "gp8", "ptb", "tg"],
    ),
];

impl Category {
    /// All of them, in the order they are offered in the filters.
    pub const ALL: [Self; 10] = [
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Document,
        Self::Text,
        Self::Archive,
        Self::Installer,
        Self::Code,
        Self::Tab,
        Self::Other,
    ];

    /// The category of a file by its extension.
    pub fn of(path: &Path) -> Self {
        let extension = extension_of(path);
        GROUPS
            .iter()
            .find(|(_, extensions)| extensions.contains(&extension.as_str()))
            .map_or(Self::Other, |(category, _)| *category)
    }
}

/// The extension in lower case and without the dot, or nothing.
pub(crate) fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_by_the_extension_whatever_its_case() {
        assert_eq!(Category::of(Path::new("IMG_0001.JPG")), Category::Image);
        assert_eq!(Category::of(Path::new("song.Wav")), Category::Audio);
        assert_eq!(Category::of(Path::new("setup.exe")), Category::Installer);
        assert_eq!(Category::of(Path::new("riff.gp5")), Category::Tab);
        assert_eq!(Category::of(Path::new("no extension")), Category::Other);
        assert_eq!(Category::of(Path::new(".gitignore")), Category::Other);
    }

    #[test]
    fn no_extension_is_in_two_groups() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, extensions) in GROUPS {
            for extension in *extensions {
                assert!(seen.insert(extension), "{extension}");
            }
        }
    }
}
