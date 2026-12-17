//! The scanner against real folders with invented content.

#![cfg(windows)]
#![allow(clippy::unwrap_used, reason = "these are tests")]

use std::collections::BTreeMap;
use std::path::Path;

use swipesort_domain::{
    Contents, Item, ItemKind, ProjectKind, ProtectedZones, Reach, Zone, ZoneReason,
};
use swipesort_fixtures::{Sandbox, add_difficult_cases, deny_reading};
use swipesort_scan::{ScanError, Scanner, canonical};

fn scan_with(disk: &Sandbox, zones: &ProtectedZones) -> BTreeMap<String, Item> {
    Scanner::new(zones.clone())
        .unwrap()
        .scan(disk.root())
        .unwrap()
        .into_iter()
        .map(|item| {
            let name = item.path.file_name().unwrap().to_string_lossy();
            (name.into_owned(), item)
        })
        .collect()
}

fn scan(disk: &Sandbox) -> BTreeMap<String, Item> {
    scan_with(disk, &ProtectedZones::default())
}

#[test]
fn each_entry_comes_with_the_total_of_what_it_holds() {
    let disk = Sandbox::new();
    disk.file("loose.txt", "12345");
    disk.file("folder/a.txt", "123");
    disk.file("folder/inside/b.txt", "1234");

    let items = scan(&disk);

    assert_eq!(items.len(), 2);
    assert_eq!(items["loose.txt"].kind, ItemKind::File);
    assert_eq!(items["loose.txt"].contents.bytes, 5);
    let Contents {
        files,
        folders,
        bytes,
        ..
    } = items["folder"].contents;
    assert_eq!((files, folders, bytes), (2, 1, 7));
}

#[test]
fn a_project_is_a_single_card() {
    let disk = Sandbox::new();
    disk.folder("app/.git");
    disk.file("app/node_modules/one/package.json", "{}");
    disk.file("app/node_modules/two/package.json", "{}");
    disk.file("projects/first/Cargo.toml", "");
    disk.file("projects/second/Song.RPP", "");

    let items = scan(&disk);

    assert_eq!(items["app"].kind, ItemKind::Project(ProjectKind::Git));
    assert_eq!(items["projects"].kind, ItemKind::Folder);
    assert_eq!(items["projects"].contents.projects, 2);
}

#[test]
fn links_are_not_followed() {
    let disk = Sandbox::new();
    disk.file("real/big.bin", [0; 1000]);
    disk.junction("real/loop", "real");
    disk.junction("link", "real");

    let items = scan(&disk);

    assert_eq!(items["link"].kind, ItemKind::Link);
    assert_eq!(items["link"].contents, Contents::default());
    assert_eq!(items["real"].contents.bytes, 1000);
    assert_eq!(items["real"].contents.unreadable, 0);
}

#[test]
fn nothing_difficult_is_left_out() {
    let disk = Sandbox::new();
    let cases = add_difficult_cases(&disk);

    let items = Scanner::new(ProtectedZones::default())
        .unwrap()
        .scan(disk.root())
        .unwrap();

    assert_eq!(items.len(), cases.len());
    for case in cases {
        let item = items.iter().find(|item| item.path == disk.path(&case));
        assert_eq!(item.unwrap().contents.unreadable, 0, "{case:?}");
    }
}

#[test]
fn a_thousand_nested_folders_do_not_overflow() {
    const DEPTH: usize = 1000;
    let disk = Sandbox::new();
    let deep: std::path::PathBuf = std::iter::repeat_n("d", DEPTH).collect();
    disk.file(deep.join("bottom.txt"), "x");

    let contents = scan(&disk)["d"].contents;

    assert_eq!((contents.files, contents.folders), (1, DEPTH as u64 - 1));
}

#[test]
fn what_cannot_be_read_is_counted() {
    let disk = Sandbox::new();
    disk.file("folder/secret/a.txt", "x");
    disk.file("folder/b.txt", "x");
    let _denied = deny_reading(&disk.path("folder/secret"));

    let contents = scan(&disk)["folder"].contents;

    assert_eq!((contents.files, contents.unreadable), (1, 1));
}

#[test]
fn protected_folders_are_not_entered() {
    let disk = Sandbox::new();
    disk.file("profile/AppData/x.bin", [0; 100]);
    disk.file("profile/a.txt", "x");
    let zone = |path: &Path| Zone::new(path, Reach::Everything, ZoneReason::ProgramData);
    let zones = ProtectedZones::new([zone(&disk.path("profile/AppData"))]);

    let contents = scan_with(&disk, &zones)["profile"].contents;
    assert_eq!(contents.protected, Some(ZoneReason::ProgramData));
    assert_eq!(contents.bytes, 1);

    let error = Scanner::new(zones.clone())
        .unwrap()
        .scan(&disk.path("profile/AppData"))
        .unwrap_err();
    assert!(matches!(error, ScanError::Protected { .. }));
}

#[test]
fn looking_at_one_entry_gives_the_same_as_looking_at_all() {
    let disk = Sandbox::new();
    add_difficult_cases(&disk);
    let zones = ProtectedZones::default();
    let scanner = Scanner::new(zones.clone()).unwrap();
    for item in scanner.scan(disk.root()).unwrap() {
        assert_eq!(scanner.inspect(&item.path).unwrap(), item);
    }
}

#[test]
fn looking_changes_nothing() {
    let disk = Sandbox::new();
    add_difficult_cases(&disk);
    let before = disk.tree();
    scan(&disk);
    assert_eq!(disk.tree(), before);
}

#[test]
fn a_missing_folder_is_an_error_with_its_path() {
    let error = canonical(Path::new(r"C:\does not exist\at all")).unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
}
