//! The places the start screen offers (RF-10), and the disks behind them.

use std::path::{Path, PathBuf};

use serde::Serialize;
use swipesort_domain::{PathKey, ProtectedZones, Reach, Zone, ZoneReason};
use swipesort_ops::MountedVolumes;
use swipesort_scan::canonical;
use swipesort_windows::{UserFolder, Volume};
use ts_rs::TS;

use crate::error::AppError;
use crate::settings::Settings;
use crate::view::shown;

/// A folder or a disk that can be sorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Place {
    /// Its number, to start a session there.
    pub id: u32,
    /// What it is.
    pub kind: PlaceKind,
    /// Its name: the label of a disk, or the name of a folder.
    pub name: String,
    /// Where it is.
    pub path: String,
    /// It is the whole disk, which deserves a warning (RF-11).
    pub disk_root: bool,
}

/// What a place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlaceKind {
    /// Descargas.
    Downloads,
    /// Escritorio.
    Desktop,
    /// Documentos.
    Documents,
    /// Imágenes.
    Pictures,
    /// Música.
    Music,
    /// Vídeos.
    Videos,
    /// A whole disk.
    Disk,
    /// A folder the user chose.
    Folder,
}

impl From<UserFolder> for PlaceKind {
    fn from(folder: UserFolder) -> Self {
        match folder {
            UserFolder::Downloads => Self::Downloads,
            UserFolder::Desktop => Self::Desktop,
            UserFolder::Documents => Self::Documents,
            UserFolder::Pictures => Self::Pictures,
            UserFolder::Music => Self::Music,
            UserFolder::Videos => Self::Videos,
        }
    }
}

/// The disks that are connected, and what must not be touched in them.
pub(crate) struct Disks {
    pub(crate) mounted: MountedVolumes,
    pub(crate) list: Vec<Volume>,
    /// Windows, programs, the cloud, what the user protected and SwipeSort
    /// itself. Not the review folders: the engine adds them where it needs them.
    pub(crate) zones: ProtectedZones,
}

impl Disks {
    /// Looks at the disks again, as a USB disk may have come or gone.
    pub(crate) fn connected(settings: &Settings, own: &[PathBuf]) -> Result<Self, AppError> {
        let list = swipesort_windows::volumes()?;
        let mut zones = ProtectedZones::new(swipesort_windows::system_zones(&list));
        for folder in settings.protected.iter().chain(own) {
            let folder = canonical(folder).unwrap_or_else(|_| folder.clone());
            let reason = if own.contains(&folder) {
                ZoneReason::ProgramData
            } else {
                ZoneReason::UserChoice
            };
            zones.protect(Zone::new(&folder, Reach::Everything, reason));
        }
        let mounted =
            MountedVolumes::new(list.iter().map(|volume| (volume.id, volume.root.clone())));
        Ok(Self {
            mounted,
            list,
            zones,
        })
    }
}

/// The user folders first, then each disk.
pub(crate) fn places_of(disks: &Disks) -> Vec<(PlaceKind, String, PathBuf)> {
    let mut places = Vec::new();
    for folder in UserFolder::ALL {
        let Some(path) = folder.path().and_then(|path| canonical(&path).ok()) else {
            continue;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        places.push((PlaceKind::from(folder), name, path));
    }
    for volume in &disks.list {
        places.push((PlaceKind::Disk, volume.label.clone(), volume.root.clone()));
    }
    places
}

/// Whether the folder is the root of a disk.
pub(crate) fn is_disk_root(path: &Path, disks: &Disks) -> bool {
    let key = PathKey::of(path);
    disks.mounted.roots().any(|root| PathKey::of(root) == key)
}

/// The place as the window shows it.
pub(crate) fn place(id: u32, kind: PlaceKind, name: String, path: &Path, disks: &Disks) -> Place {
    Place {
        id,
        kind,
        name,
        path: shown(path),
        disk_root: is_disk_root(path, disks),
    }
}
