use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Sandbox, without_prefix};

/// Adds the entries that usually break programs that handle files. Returns the
/// relative path of each one that sits at the root of the disk.
pub fn add_difficult_cases(disk: &Sandbox) -> Vec<PathBuf> {
    let deep: PathBuf = (0..12)
        .map(|level| format!("level {level:02} {}", "x".repeat(40)))
        .collect();
    let names = [
        OsString::from("ñandú 日本 🎸.txt"),
        OsString::from("ends with a dot."),
        OsString::from("ends with a space "),
        // A device name, which can only be created with the `\\?\` prefix.
        OsString::from("nul.txt"),
        OsString::from("x".repeat(255)),
        // Half of an emoji: valid for NTFS, not for Unicode.
        OsString::from_wide(&[0x61, 0xD83C, 0x62]),
    ];

    let mut cases = Vec::new();
    for name in names {
        disk.file(&name, "difficult name");
        cases.push(PathBuf::from(name));
    }

    disk.file(deep.join("bottom.txt"), "more than 260 characters");
    cases.push(PathBuf::from(deep.iter().next().expect("the first level")));

    disk.file("empty.txt", "");
    disk.folder("empty folder");
    let read_only = disk.file("read only.txt", "x");
    let mut permissions = fs::metadata(&read_only).expect("its details").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&read_only, permissions).expect("its attribute");

    disk.file("loop/a.txt", "x");
    disk.junction("loop/back to the start", "loop");
    disk.junction("link to a folder", "loop");

    cases.extend(
        [
            "empty.txt",
            "empty folder",
            "read only.txt",
            "loop",
            "link to a folder",
        ]
        .map(PathBuf::from),
    );
    cases
}

/// A folder that nobody can list until this value is dropped.
#[derive(Debug)]
pub struct DeniedFolder(PathBuf);

/// Forbids everybody from listing `folder`.
pub fn deny_reading(folder: &Path) -> DeniedFolder {
    icacls(folder, &["/deny", "*S-1-1-0:(RD)"]);
    DeniedFolder(folder.to_owned())
}

impl Drop for DeniedFolder {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

fn icacls(folder: &Path, arguments: &[&str]) {
    let output = Command::new("icacls")
        .arg(without_prefix(folder))
        .args(arguments)
        .output()
        .expect("icacls");
    assert!(output.status.success(), "{output:?}");
}
