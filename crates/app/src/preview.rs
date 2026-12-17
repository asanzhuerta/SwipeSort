//! How a card is shown. Files are only ever read: nothing is run, and text,
//! HTML and scripts arrive at the window as plain text (RF-34).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::category::extension_of;

/// What the window can draw for a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PreviewKind {
    /// A picture the browser can draw.
    Image,
    /// A film the browser can play.
    Video,
    /// A sound the browser can play.
    Audio,
    /// A PDF, drawn page by page without its scripts.
    Pdf,
    /// The first lines of a text.
    Text,
    /// What a folder holds: pictures, kinds of file and the biggest ones.
    Folder,
    /// The pictures of a group.
    Mosaic,
    /// Only its details.
    None,
}

const IMAGES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "avif", "ico", "svg",
];
const VIDEOS: &[&str] = &["mp4", "m4v", "webm", "mov", "ogv"];
const SOUNDS: &[&str] = &[
    "mp3", "wav", "ogg", "oga", "opus", "m4a", "aac", "flac", "weba",
];
const TEXTS: &[&str] = &[
    "txt",
    "md",
    "log",
    "ini",
    "cfg",
    "conf",
    "toml",
    "yaml",
    "yml",
    "json",
    "xml",
    "csv",
    "tsv",
    "rs",
    "py",
    "js",
    "ts",
    "c",
    "h",
    "cpp",
    "hpp",
    "cs",
    "java",
    "kt",
    "go",
    "rb",
    "php",
    "html",
    "htm",
    "css",
    "sql",
    "sh",
    "ps1",
    "bat",
    "cmd",
    "lua",
    "m",
    "srt",
    "vtt",
    "tex",
    "nfo",
    "reg",
    "gitignore",
];

/// Extensions that run something when Windows opens them. They are never
/// opened from a card; the Explorer can still show where they are.
const RUNNABLE: &[&str] = &[
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "bat",
    "cmd",
    "com",
    "scr",
    "pif",
    "cpl",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "hta",
    "jar",
    "lnk",
    "url",
    "reg",
    "msc",
    "application",
    "appref-ms",
    "gadget",
    "inf",
    "scf",
    "settingcontent-ms",
    "library-ms",
    "docm",
    "xlsm",
    "pptm",
    "dotm",
    "xltm",
    "potm",
    "ppsm",
];

/// How a file is shown.
pub(crate) fn kind_of_file(path: &Path) -> PreviewKind {
    let extension = extension_of(path);
    let is = |list: &[&str]| list.contains(&extension.as_str());
    if is(IMAGES) {
        PreviewKind::Image
    } else if is(VIDEOS) {
        PreviewKind::Video
    } else if is(SOUNDS) {
        PreviewKind::Audio
    } else if extension == "pdf" {
        PreviewKind::Pdf
    } else if is(TEXTS) {
        PreviewKind::Text
    } else {
        PreviewKind::None
    }
}

/// Whether opening the file with its usual program could run something.
pub(crate) fn runs_something(path: &Path) -> bool {
    RUNNABLE.contains(&extension_of(path).as_str())
}

/// The MIME type that the window needs to draw a file. Anything else goes as
/// plain bytes, which the browser never runs.
pub(crate) fn mime_type(path: &Path) -> &'static str {
    match extension_of(path).as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        // Only ever drawn with <img>, where its scripts do not run.
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "weba" => "audio/webm",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// How much text a card shows.
const TEXT_BYTES: usize = 32 * 1024;

/// The beginning of a text file, or `None` if it does not look like text.
pub(crate) fn text_excerpt(path: &Path) -> io::Result<Option<String>> {
    let mut start = Vec::with_capacity(TEXT_BYTES);
    File::open(path)?
        .take(TEXT_BYTES as u64)
        .read_to_end(&mut start)?;
    Ok(decode(&start))
}

fn decode(bytes: &[u8]) -> Option<String> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some(from_utf16(rest, u16::from_le_bytes));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Some(from_utf16(rest, u16::from_be_bytes));
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.contains(&0) {
        return None;
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        // Cut in the middle of a character, or another encoding: Latin-1 reads
        // Spanish text written by old programs.
        Err(error) if error.error_len().is_none() => {
            String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned()
        }
        Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
    };
    Some(text)
}

fn from_utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let (pairs, _) = bytes.as_chunks::<2>();
    char::decode_utf16(pairs.iter().map(|pair| read(*pair)))
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The most that one answer to the window carries. Video asks for more.
pub(crate) const CHUNK_BYTES: u64 = 4 * 1024 * 1024;

/// The biggest file sent whole, when the window does not ask for a part.
pub(crate) const WHOLE_BYTES: u64 = 64 * 1024 * 1024;

/// A piece of a file for the window.
#[derive(Debug, PartialEq, Eq)]
pub struct Piece {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// Where they start.
    pub start: u64,
    /// The size of the whole file.
    pub total: u64,
    /// Whether it is a part, as asked with `Range`.
    pub partial: bool,
}

/// Reads the part of a file that a `Range` header asks for, or the whole file
/// if it is not too big. `None` if the range makes no sense for this file.
pub(crate) fn read_piece(path: &Path, range: Option<&str>) -> io::Result<Option<Piece>> {
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    let Some(range) = range else {
        if total > WHOLE_BYTES {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        return Ok(Some(Piece {
            bytes,
            start: 0,
            total,
            partial: false,
        }));
    };
    let Some((start, end)) = parse_range(range, total) else {
        return Ok(None);
    };
    let length = (end - start + 1).min(CHUNK_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    Ok(Some(Piece {
        bytes,
        start,
        total,
        partial: true,
    }))
}

/// The first and last byte of `bytes=a-b`, `bytes=a-` or `bytes=-n`. Several
/// ranges at once are not needed by the window, so they are refused.
fn parse_range(header: &str, total: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    if spec.contains(',') || total == 0 {
        return None;
    }
    let (first, last) = spec.split_once('-')?;
    let (start, end) = match (first.trim(), last.trim()) {
        ("", suffix) => {
            let length: u64 = suffix.parse().ok()?;
            (total.saturating_sub(length), total - 1)
        }
        (first, "") => (first.parse().ok()?, total - 1),
        (first, last) => (
            first.parse().ok()?,
            last.parse::<u64>().ok()?.min(total - 1),
        ),
    };
    (start <= end && start < total).then_some((start, end))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "these are tests")]

    use super::*;

    #[test]
    fn each_file_is_shown_its_own_way() {
        assert_eq!(kind_of_file(Path::new("a.JPG")), PreviewKind::Image);
        assert_eq!(kind_of_file(Path::new("a.mp4")), PreviewKind::Video);
        assert_eq!(kind_of_file(Path::new("a.flac")), PreviewKind::Audio);
        assert_eq!(kind_of_file(Path::new("a.pdf")), PreviewKind::Pdf);
        assert_eq!(kind_of_file(Path::new("page.html")), PreviewKind::Text);
        assert_eq!(kind_of_file(Path::new("a.heic")), PreviewKind::None);
    }

    #[test]
    fn programs_and_scripts_are_never_opened() {
        for name in ["setup.EXE", "run.bat", "macro.xlsm", "link.lnk", "x.ps1"] {
            assert!(runs_something(Path::new(name)), "{name}");
        }
        for name in [
            "photo.jpg",
            "notes.txt",
            "song.wav",
            "book.pdf",
            "sheet.xlsx",
        ] {
            assert!(!runs_something(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn text_is_read_in_its_encoding() {
        assert_eq!(decode(b"hola").as_deref(), Some("hola"));
        assert_eq!(decode(b"\xEF\xBB\xBFhola").as_deref(), Some("hola"));
        assert_eq!(decode(b"\xFF\xFEh\0o\0").as_deref(), Some("ho"));
        assert_eq!(decode(b"\xFE\xFF\0h\0o").as_deref(), Some("ho"));
        assert_eq!(decode("ñu".as_bytes()).as_deref(), Some("ñu"));
        // Cut after the first byte of «ñ».
        assert_eq!(decode(b"a\xC3").as_deref(), Some("a"));
        assert_eq!(decode(b"caf\xE9 ").as_deref(), Some("café "));
        assert_eq!(decode(b"MZ\x90\0\x03"), None);
    }

    #[test]
    fn ranges_are_read_as_browsers_write_them() {
        assert_eq!(parse_range("bytes=0-", 10), Some((0, 9)));
        assert_eq!(parse_range("bytes=2-4", 10), Some((2, 4)));
        assert_eq!(parse_range("bytes=2-99", 10), Some((2, 9)));
        assert_eq!(parse_range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(parse_range("bytes=-30", 10), Some((0, 9)));
        assert_eq!(parse_range("bytes=10-", 10), None);
        assert_eq!(parse_range("bytes=5-2", 10), None);
        assert_eq!(parse_range("bytes=0-1,4-5", 10), None);
        assert_eq!(parse_range("items=0-1", 10), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    #[test]
    #[allow(clippy::disallowed_methods, reason = "it creates its own file")]
    fn a_piece_is_cut_where_it_was_asked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.bin");
        std::fs::write(&path, b"0123456789").unwrap();
        let piece = read_piece(&path, Some("bytes=3-5")).unwrap().unwrap();
        assert_eq!(
            (piece.bytes.as_slice(), piece.start, piece.total),
            (&b"345"[..], 3, 10)
        );
        assert!(piece.partial);
        let whole = read_piece(&path, None).unwrap().unwrap();
        assert_eq!(whole.bytes.len(), 10);
        assert!(!whole.partial);
        assert_eq!(read_piece(&path, Some("bytes=20-")).unwrap(), None);
    }
}
