use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FileAttributeTagInfo, GetFileInformationByHandleEx, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

use crate::text::to_wide;

/// Changes the place of a file, a folder or a link within its disk.
///
/// It fails if there is already something at `to`, and it fails instead of
/// copying if `to` is in another disk. Links are moved themselves, not what they
/// point to. It does not return until the change is on the disk.
pub fn relocate(from: &Path, to: &Path) -> io::Result<()> {
    let from = to_wide(from.as_os_str())?;
    let to = to_wide(to.as_os_str())?;
    // SAFETY: both pointers are to buffers that end in zero and outlive the call.
    let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if moved == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Checks that Windows would let `path` be moved right now: nobody has it open
/// in a way that forbids it and there is permission. It changes nothing and does
/// not read the content.
///
/// In a folder it does not look at what is inside.
pub fn check_relocatable(path: &Path) -> io::Result<()> {
    open_entry(path, DELETE).map(drop)
}

/// Whether the content of an entry lives in the cloud, or is synchronised with it.
/// Reading it could download it. `metadata` must not follow links.
pub fn is_in_cloud(path: &Path, metadata: &Metadata) -> io::Result<bool> {
    const ONLINE_ONLY: u32 = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

    let attributes = metadata.file_attributes();
    if attributes & ONLINE_ONLY != 0 {
        return Ok(true);
    }
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 || metadata.is_symlink() {
        return Ok(false);
    }
    reparse_tag(path).map(is_cloud_tag)
}

/// `IO_REPARSE_TAG_CLOUD` and its variants from `_1` to `_F`.
const fn is_cloud_tag(tag: u32) -> bool {
    const CLOUD: u32 = 0x9000_001A;
    const VARIANT: u32 = 0x0000_F000;
    tag & !VARIANT == CLOUD
}

fn reparse_tag(path: &Path) -> io::Result<u32> {
    let entry = open_entry(path, FILE_READ_ATTRIBUTES)?;
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    let size = u32::try_from(size_of_val(&info)).map_err(io::Error::other)?;
    // SAFETY: the handle is open, and the pointer and the size describe `info`,
    // which is the structure this kind of query fills in.
    let filled = unsafe {
        GetFileInformationByHandleEx(
            entry.as_raw_handle(),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            size,
        )
    };
    if filled == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info.ReparseTag)
}

/// Opens the entry itself, even if it is a folder or a link.
fn open_entry(path: &Path, access: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods, reason = "tests build their own files")]
mod tests {
    use super::*;
    use std::fs;

    const SHARING_VIOLATION: i32 = 32;
    const ALREADY_EXISTS: i32 = 183;

    #[test]
    fn it_never_replaces_what_was_there() {
        let disk = tempfile::tempdir().unwrap();
        let (from, to) = (disk.path().join("a"), disk.path().join("b"));
        fs::write(&from, "mine").unwrap();
        fs::write(&to, "theirs").unwrap();

        let error = relocate(&from, &to).unwrap_err();

        assert_eq!(error.raw_os_error(), Some(ALREADY_EXISTS));
        assert_eq!(fs::read_to_string(&from).unwrap(), "mine");
        assert_eq!(fs::read_to_string(&to).unwrap(), "theirs");
    }

    #[test]
    fn it_knows_when_a_file_is_in_use() {
        let disk = tempfile::tempdir().unwrap();
        let path = disk.path().join("a");
        fs::write(&path, "x").unwrap();
        check_relocatable(&path).unwrap();

        let _in_use = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();

        let error = check_relocatable(&path).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(SHARING_VIOLATION));
    }

    #[test]
    fn checking_does_not_delete() {
        let disk = tempfile::tempdir().unwrap();
        let folder = disk.path().join("folder");
        fs::create_dir(&folder).unwrap();
        check_relocatable(&folder).unwrap();
        assert!(folder.is_dir());
    }

    #[test]
    fn a_normal_file_is_not_in_the_cloud() {
        let disk = tempfile::tempdir().unwrap();
        let path = disk.path().join("a");
        fs::write(&path, "x").unwrap();
        let metadata = fs::symlink_metadata(&path).unwrap();
        assert!(!is_in_cloud(&path, &metadata).unwrap());
    }

    #[test]
    fn all_the_cloud_tags_count() {
        for tag in [0x9000_001A, 0x9000_101A, 0x9000_601A, 0x9000_F01A] {
            assert!(is_cloud_tag(tag), "{tag:#x}");
        }
        // Symbolic link, junction and deduplicated file.
        for tag in [0xA000_000C, 0xA000_0003, 0x8000_0013] {
            assert!(!is_cloud_tag(tag), "{tag:#x}");
        }
    }
}
