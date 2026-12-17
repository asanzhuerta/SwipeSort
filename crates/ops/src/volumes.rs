use std::io;
use std::path::{Path, PathBuf};

use swipesort_domain::{Location, RelativePath, VolumeId};

/// Where each disk is mounted now.
#[derive(Debug, Clone, Default)]
pub struct MountedVolumes(Vec<(VolumeId, PathBuf)>);

impl MountedVolumes {
    /// The disks that are connected to this PC.
    pub fn connected() -> io::Result<Self> {
        let volumes = swipesort_windows::volumes()?;
        Ok(Self::new(
            volumes.into_iter().map(|volume| (volume.id, volume.root)),
        ))
    }

    /// The given disks, with the canonical path of their root.
    pub fn new(volumes: impl IntoIterator<Item = (VolumeId, PathBuf)>) -> Self {
        Self(volumes.into_iter().collect())
    }

    /// Where a disk is. `None` if it is not connected, and also if two disks have
    /// the same number, as happens with a clone: there is no telling them apart.
    pub fn root_of(&self, id: VolumeId) -> Option<&Path> {
        let mut found = self.0.iter().filter(|(volume, _)| *volume == id);
        match (found.next(), found.next()) {
            (Some((_, root)), None) => Some(root),
            _ => None,
        }
    }

    /// The root of every disk.
    pub(crate) fn roots(&self) -> impl Iterator<Item = &Path> {
        self.0.iter().map(|(_, root)| root.as_path())
    }

    /// In which disk a canonical path is, and in which place of it.
    pub fn locate(&self, path: &Path) -> Option<Location> {
        self.0.iter().find_map(|(volume, root)| {
            RelativePath::between(root, path).ok().map(|path| Location {
                volume: *volume,
                path,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_the_place_of_a_path_and_back() {
        let volumes = MountedVolumes::new([
            (VolumeId(1), PathBuf::from(r"\\?\C:\")),
            (VolumeId(2), PathBuf::from(r"\\?\D:\")),
        ]);
        let path = Path::new(r"\\?\D:\Music\a.wav");
        let place = volumes.locate(path).unwrap();
        assert_eq!(place.volume, VolumeId(2));
        assert_eq!(
            place.path.under(volumes.root_of(VolumeId(2)).unwrap()),
            path
        );
    }

    #[test]
    fn two_cloned_disks_are_not_told_apart() {
        let volumes = MountedVolumes::new([
            (VolumeId(1), PathBuf::from(r"\\?\D:\")),
            (VolumeId(1), PathBuf::from(r"\\?\E:\")),
        ]);
        assert_eq!(volumes.root_of(VolumeId(1)), None);
    }
}
