use std::fs;
use std::path::{Path, PathBuf};

use swipesort_domain::{PathKey, Reach, Zone, ZoneReason};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_LocalAppDataLow, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile,
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Public,
    FOLDERID_RoamingAppData, FOLDERID_UserProfiles, FOLDERID_Videos, FOLDERID_Windows,
};

use crate::folders::known_folder;
use crate::volumes::Volume;

/// System entries at the root of any disk.
const DISK_SYSTEM: &[&str] = &[
    "$GetCurrent",
    "$Recycle.Bin",
    "$SysReset",
    "$WinREAgent",
    "$Windows.~BT",
    "$Windows.~WS",
    "Boot",
    "bootmgr",
    "BOOTNXT",
    "Config.Msi",
    "Documents and Settings",
    "DumpStack.log",
    "DumpStack.log.tmp",
    "EFI",
    "hiberfil.sys",
    "MSOCache",
    "pagefile.sys",
    "PerfLogs",
    "Recovery",
    "swapfile.sys",
    "System Volume Information",
    "Windows.old",
];

/// Folders that programs create in Documents and expect to find there.
const PROGRAM_DOCUMENTS: &[&str] = &[
    "Ableton",
    "Adobe",
    "Arduino",
    "Autodesk",
    "Battlefield V",
    "BioWare",
    "Custom Office Templates",
    "Dolphin Emulator",
    "Electronic Arts",
    "Euro Truck Simulator 2",
    "FeedbackHub",
    "GitHub",
    "Guitar Pro 7",
    "Guitar Pro 8",
    "IISExpress",
    "Image-Line",
    "Klei",
    "Larian Studios",
    "Max 8",
    "Max 9",
    "My Games",
    "My Web Sites",
    "Native Instruments",
    "OneNote Notebooks",
    "Outlook Files",
    "Archivos de Outlook",
    "Bloc de notas de OneNote",
    "Plantillas personalizadas de Office",
    "Paradox Interactive",
    "PCSX2",
    "PowerShell",
    "PowerToys",
    "REAPER Media",
    "Rockstar Games",
    "Saved Games",
    "SEGA",
    "Sound recordings",
    "SQL Server Management Studio",
    "Steinberg",
    "The Witcher 3",
    "Toontrack",
    "Ubisoft",
    "Virtual Machines",
    "Visual Studio 2017",
    "Visual Studio 2019",
    "Visual Studio 2022",
    "Visual Studio 2026",
    "VST3 Presets",
    "WindowsPowerShell",
    "Zoom",
];

/// Cloud folders by name, for services that do not tell Windows about them.
const CLOUD_IN_PROFILE: &[&str] = &[
    "Box",
    "Dropbox",
    "Google Drive",
    "iCloudDrive",
    "iCloudPhotos",
    "MEGA",
    "Mi unidad",
    "My Drive",
    "Nextcloud",
    "pCloud Drive",
    "Proton Drive",
];

/// The folders of this PC that SwipeSort must never change: Windows, programs,
/// their data, the cloud, the system entries of each disk, and the main folders
/// themselves, whose content can be sorted.
pub fn system_zones(volumes: &[Volume]) -> Vec<Zone> {
    let main = main_folders();
    let mut zones = ZoneList::default();

    zones.everything(known_folder(&FOLDERID_Windows), ZoneReason::Windows);
    for id in [FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86] {
        zones.everything(known_folder(&id), ZoneReason::Programs);
    }
    for id in [
        FOLDERID_ProgramData,
        FOLDERID_LocalAppData,
        FOLDERID_LocalAppDataLow,
        FOLDERID_RoamingAppData,
    ] {
        zones.everything(known_folder(&id), ZoneReason::ProgramData);
    }
    zones.everything(cloud_folders(), ZoneReason::Cloud);
    zones.everything(
        installed_programs()
            .into_iter()
            .filter(|folder| !is_too_wide(&real_path(folder), &main)),
        ZoneReason::Programs,
    );

    if let Some(documents) = known_folder(&FOLDERID_Documents) {
        zones.everything(
            PROGRAM_DOCUMENTS.iter().map(|name| documents.join(name)),
            ZoneReason::ProgramDocuments,
        );
    }
    if let Some(profile) = known_folder(&FOLDERID_Profile) {
        zones.everything(
            CLOUD_IN_PROFILE.iter().map(|name| profile.join(name)),
            ZoneReason::Cloud,
        );
        zones.everything(settings_in(&profile), ZoneReason::ProgramData);
    }
    for volume in volumes {
        for name in DISK_SYSTEM {
            zones.by_name(&volume.root.join(name), ZoneReason::DiskSystem);
        }
    }
    for folder in main {
        zones.add(&folder, Reach::FolderItself, ZoneReason::UserFolder);
    }
    zones.0
}

#[derive(Default)]
struct ZoneList(Vec<Zone>);

impl ZoneList {
    fn everything(&mut self, folders: impl IntoIterator<Item = PathBuf>, reason: ZoneReason) {
        for folder in folders {
            self.add(&folder, Reach::Everything, reason);
        }
    }

    /// Protects the folder by the name it was given and also by its real one, in
    /// case it is a link. What does not exist yet is protected by name.
    fn add(&mut self, folder: &Path, reach: Reach, reason: ZoneReason) {
        self.0.push(Zone::new(folder, reach, reason));
        self.0.push(Zone::new(&real_path(folder), reach, reason));
    }

    /// Protects the folder only by the name it was given. `Documents and Settings`
    /// is a link to `Users`: following it would protect every file of the user.
    fn by_name(&mut self, folder: &Path, reason: ZoneReason) {
        self.0.push(Zone::new(folder, Reach::Everything, reason));
    }
}

/// Where the folder really is, or the same path if it does not exist.
fn real_path(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned())
}

/// The folders the user sorts. They can be emptied, but not moved or discarded.
fn main_folders() -> Vec<PathBuf> {
    [
        FOLDERID_UserProfiles,
        FOLDERID_Profile,
        FOLDERID_Public,
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Music,
        FOLDERID_Pictures,
        FOLDERID_Videos,
    ]
    .iter()
    .filter_map(known_folder)
    .collect()
}

/// `.ssh`, `.vscode`, `.gitconfig`, `NTUSER.DAT`...: settings that programs keep
/// loose in the user's folder.
fn settings_in(profile: &Path) -> Vec<PathBuf> {
    fs::read_dir(profile)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            name.starts_with('.') || name.starts_with("ntuser.")
        })
        .map(|entry| entry.path())
        .collect()
}

/// A program that claims a whole disk or one of the main folders as its own is
/// wrong, and believing it would block everything.
fn is_too_wide(program: &Path, main: &[PathBuf]) -> bool {
    let program = PathKey::of(program);
    program.depth() < 2
        || main
            .iter()
            .any(|folder| PathKey::of(folder).is_in(&program))
}

/// Cloud folders that their service has registered in Windows, plus those of
/// OneDrive, which also announces them in other places.
fn cloud_folders() -> Vec<PathBuf> {
    const SYNC_ROOTS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager";
    const ONEDRIVE: &str = r"Software\Microsoft\OneDrive\Accounts";

    let registered = subkeys(LOCAL_MACHINE, SYNC_ROOTS)
        .into_iter()
        .filter_map(|service| service.open("UserSyncRoots").ok())
        .flat_map(|roots| {
            let values = roots.values().into_iter().flatten();
            values
                .filter_map(|(_, value)| String::try_from(value).ok())
                .collect::<Vec<_>>()
        });
    let accounts = subkeys(CURRENT_USER, ONEDRIVE)
        .into_iter()
        .filter_map(|account| account.get_string("UserFolder").ok());
    let announced = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok());

    absolute(registered.chain(accounts).chain(announced))
}

/// Where each installed program says it is.
fn installed_programs() -> Vec<PathBuf> {
    const PROGRAMS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const PROGRAMS_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let entries = [
        (LOCAL_MACHINE, PROGRAMS),
        (LOCAL_MACHINE, PROGRAMS_32),
        (CURRENT_USER, PROGRAMS),
    ];
    absolute(entries.into_iter().flat_map(|(root, path)| {
        subkeys(root, path)
            .into_iter()
            .filter_map(|program| program.get_string("InstallLocation").ok())
            .collect::<Vec<_>>()
    }))
}

fn absolute(paths: impl Iterator<Item = String>) -> Vec<PathBuf> {
    paths
        .map(|path| PathBuf::from(path.trim().trim_matches('"')))
        .filter(|path| path.is_absolute())
        .collect()
}

/// The subkeys that can be read. A missing key is as good as an empty one.
fn subkeys(root: &Key, path: &str) -> Vec<Key> {
    let Ok(key) = root.open(path) else {
        return Vec::new();
    };
    key.keys()
        .into_iter()
        .flatten()
        .filter_map(|name| key.open(name).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volumes::volumes;
    use swipesort_domain::{Conflict, ProtectedZones};

    fn zones() -> ProtectedZones {
        ProtectedZones::new(system_zones(&volumes().unwrap()))
    }

    fn variable(name: &str) -> PathBuf {
        PathBuf::from(std::env::var_os(name).unwrap())
    }

    #[test]
    fn windows_and_the_programs_are_protected() {
        let zones = zones();
        for (variable_name, reason) in [
            ("SystemRoot", ZoneReason::Windows),
            ("ProgramFiles", ZoneReason::Programs),
            ("ProgramData", ZoneReason::ProgramData),
            ("LOCALAPPDATA", ZoneReason::ProgramData),
            ("APPDATA", ZoneReason::ProgramData),
        ] {
            let inside = variable(variable_name).join("anything");
            assert_eq!(zones.guarding(&inside), Some(reason), "{variable_name}");
        }
    }

    #[test]
    fn the_user_folder_cannot_move_but_its_files_can() {
        let zones = zones();
        let profile = known_folder(&FOLDERID_Profile).unwrap();
        assert!(matches!(
            zones.conflict(&profile),
            Some(Conflict::Inside(ZoneReason::UserFolder))
        ));
        let downloads = known_folder(&FOLDERID_Downloads).unwrap();
        assert_eq!(zones.conflict(&downloads.join("setup.exe")), None);
    }

    #[test]
    fn the_old_link_to_users_does_not_protect_every_user() {
        let zones = zones();
        let profile = known_folder(&FOLDERID_Profile).unwrap();
        assert_eq!(zones.guarding(&profile.join("a new folder")), None);
    }

    #[test]
    fn the_recycle_bin_of_each_disk_is_protected() {
        let volumes = volumes().unwrap();
        let zones = ProtectedZones::new(system_zones(&volumes));
        for volume in volumes {
            assert_eq!(
                zones.guarding(&volume.root.join("$RECYCLE.BIN").join("x")),
                Some(ZoneReason::DiskSystem)
            );
        }
    }

    #[test]
    fn a_program_cannot_claim_a_whole_disk_or_a_main_folder() {
        let main = [PathBuf::from(r"C:\Users\Example\Downloads")];
        for wide in [r"C:\", r"C:\Users", r"C:\Users\Example\Downloads"] {
            assert!(is_too_wide(Path::new(wide), &main), "{wide}");
        }
        for fair in [r"D:\Games\Chess", r"C:\Users\Example\Downloads\Tool"] {
            assert!(!is_too_wide(Path::new(fair), &main), "{fair}");
        }
    }
}
