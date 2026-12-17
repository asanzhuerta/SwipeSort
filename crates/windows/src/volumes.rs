use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;

use swipesort_domain::VolumeId;
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

use crate::text::{from_wide, to_wide};

/// A disk that is connected now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// Its serial number.
    pub id: VolumeId,
    /// Where it is now, as a canonical path: `\\?\C:\`.
    pub root: PathBuf,
    /// The name the user gave it. It may be empty.
    pub label: String,
    /// `NTFS`, `exFAT`...
    pub file_system: String,
}

/// The internal, external and USB disks that are connected. Network drives,
/// CDs and empty card readers are left out.
pub fn volumes() -> io::Result<Vec<Volume>> {
    // SAFETY: it takes no arguments and only returns a number.
    let letters = unsafe { GetLogicalDrives() };
    if letters == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((b'A'..=b'Z')
        .enumerate()
        .filter(|(position, _)| letters & (1 << position) != 0)
        .filter_map(|(_, letter)| read_volume(char::from(letter)))
        .collect())
}

fn read_volume(letter: char) -> Option<Volume> {
    let root = to_wide(OsStr::new(&format!(r"{letter}:\"))).ok()?;
    // SAFETY: the pointer is to a buffer that ends in zero and outlives the call.
    let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
    if drive_type != DRIVE_FIXED && drive_type != DRIVE_REMOVABLE {
        return None;
    }

    let mut label = [0u16; 261];
    let mut file_system = [0u16; 261];
    let mut serial = 0;
    // SAFETY: the root ends in zero, both buffers are as long as stated, and the
    // two null pointers are for data that is optional.
    let read = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            261,
            &raw mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            file_system.as_mut_ptr(),
            261,
        )
    };
    // An empty card reader has a letter but no disk.
    (read != 0).then(|| Volume {
        id: VolumeId(serial),
        root: PathBuf::from(format!(r"\\?\{letter}:\")),
        label: from_wide(&label).to_string_lossy().into_owned(),
        file_system: from_wide(&file_system).to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_disk_is_among_them() {
        let windows = std::fs::canonicalize(std::env::var_os("SystemRoot").unwrap()).unwrap();
        let volumes = volumes().unwrap();
        let system = volumes
            .iter()
            .find(|volume| windows.starts_with(&volume.root))
            .unwrap();
        assert_eq!(system.file_system, "NTFS");
        assert_ne!(system.id, VolumeId(0));
    }
}
