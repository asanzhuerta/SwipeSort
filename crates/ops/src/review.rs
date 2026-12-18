//! The review folder: what the user discards waits here until they decide to send
//! it to the Recycle Bin (RF-70). There is one per disk, so setting something
//! aside never copies it.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use chrono::{DateTime, Local};
use swipesort_domain::{
    NotRelative, ProtectedZones, Reach, RelativePath, Timestamp, Zone, ZoneReason,
};

use crate::volumes::MountedVolumes;

/// Name of the review folder, at the root of each disk.
pub const FOLDER_NAME: &str = "SwipeSort-Revisión";

/// The list that says where everything comes from. It allows putting things back
/// by hand, without SwipeSort.
pub(crate) const INVENTORY_NAME: &str = "inventario.txt";

/// The inventory while it is being written.
pub(crate) const INVENTORY_DRAFT: &str = "inventario.txt.nuevo";

/// The name of a batch confirmed at that moment, in local time.
pub fn batch_label(at: Timestamp) -> String {
    local_time(at).format("%Y-%m-%d %H.%M.%S").to_string()
}

/// The review folders of all the disks, so that nobody sorts what is in them.
pub(crate) fn zones_of(volumes: &MountedVolumes) -> impl Iterator<Item = Zone> {
    volumes.roots().map(|root| {
        Zone::new(
            &root.join(FOLDER_NAME),
            Reach::Everything,
            ZoneReason::Review,
        )
    })
}

/// The folder of a batch inside the review folder.
/// The same zones, and the review folder of every disk on top: what is in review
/// is not something to sort.
pub fn with_review(mut zones: ProtectedZones, volumes: &MountedVolumes) -> ProtectedZones {
    for zone in zones_of(volumes) {
        zones.protect(zone);
    }
    zones
}

pub(crate) fn batch_folder(label: &str) -> Result<RelativePath, NotRelative> {
    RelativePath::new(FOLDER_NAME)?.join(label)
}

/// The names to try for an entry: its own, and then `name (2).txt`, `name (3).txt`...
pub(crate) fn names_for(name: &OsStr) -> impl Iterator<Item = OsString> {
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or(name).to_owned();
    let extension = path.extension().map(OsStr::to_owned);
    let numbered = (2u32..).map(move |number| {
        let mut name = stem.clone();
        name.push(format!(" ({number})"));
        if let Some(extension) = &extension {
            name.push(".");
            name.push(extension);
        }
        name
    });
    std::iter::once(name.to_owned()).chain(numbered)
}

/// The text of the inventory: each entry and, below it, where it was.
pub(crate) fn inventory(confirmed_at: Timestamp, entries: &[(String, String)]) -> String {
    let date = local_time(confirmed_at).format("%Y-%m-%d %H:%M");
    let mut lines = vec![
        "SwipeSort: carpeta de revisión".to_owned(),
        String::new(),
        format!("Lote del {date}. Nada de esto se ha borrado: está apartado y sigue ocupando"),
        "espacio. Para devolver algo a su sitio, usa SwipeSort o muévelo a mano a la ruta que"
            .to_owned(),
        "aparece debajo de su nombre.".to_owned(),
    ];
    for (name, origin) in entries {
        lines.extend([String::new(), name.clone(), format!("    {origin}")]);
    }
    lines.push(String::new());
    lines.join("\r\n")
}

fn local_time(at: Timestamp) -> DateTime<Local> {
    DateTime::from_timestamp_micros(at.as_micros())
        .unwrap_or_default()
        .with_timezone(&Local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_names_get_a_number_before_the_extension() {
        let names: Vec<_> = names_for(OsStr::new("a.tar.gz")).take(3).collect();
        assert_eq!(names, ["a.tar.gz", "a.tar (2).gz", "a.tar (3).gz"]);
        let names: Vec<_> = names_for(OsStr::new(".env")).take(2).collect();
        assert_eq!(names, [".env", ".env (2)"]);
    }

    #[test]
    fn the_label_can_be_the_name_of_a_folder() {
        let label = batch_label(Timestamp::from_micros(1_700_000_000_000_000));
        assert!(label.starts_with("2023-11-1"), "{label}");
        assert!(!label.contains([':', '/', '\\']), "{label}");
        assert!(batch_folder(&label).is_ok());
    }

    #[test]
    fn the_inventory_says_where_each_thing_was() {
        let entries = [("a.txt".to_owned(), r"C:\Docs\a.txt".to_owned())];
        let text = inventory(Timestamp::from_micros(0), &entries);
        assert!(text.contains("\r\na.txt\r\n    C:\\Docs\\a.txt\r\n"));
    }
}
