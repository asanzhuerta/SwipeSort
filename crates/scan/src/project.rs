use swipesort_domain::{EntryKind, ProjectKind};

/// Something a folder has that gives away what it is.
#[derive(Debug, Clone, Copy)]
enum Clue {
    File(&'static str),
    Folder(&'static str),
    Extension(&'static str),
}

use Clue::{Extension, File, Folder};

/// Each kind of project with the clues it needs, all of them. The first one that
/// fits wins, so the kinds that break most easily go first.
const RULES: &[(ProjectKind, &[Clue])] = &[
    (ProjectKind::PythonEnvironment, &[File("pyvenv.cfg")]),
    (ProjectKind::GitWorktree, &[File(".git")]),
    (ProjectKind::Git, &[Folder(".git")]),
    (
        ProjectKind::Game,
        &[Folder("assets"), Folder("projectsettings")],
    ),
    (ProjectKind::Game, &[File("project.godot")]),
    (ProjectKind::Game, &[Extension("uproject")]),
    (ProjectKind::Reaper, &[Extension("rpp")]),
    (ProjectKind::Music, &[Extension("als")]),
    (ProjectKind::Music, &[Extension("cpr")]),
    (ProjectKind::Music, &[Extension("flp")]),
    (ProjectKind::Music, &[Extension("ptx")]),
    (ProjectKind::Media, &[Extension("aep")]),
    (ProjectKind::Media, &[Extension("drp")]),
    (ProjectKind::Media, &[Extension("kdenlive")]),
    (ProjectKind::Media, &[Extension("lrcat")]),
    (ProjectKind::Media, &[Extension("prproj")]),
    (ProjectKind::Media, &[Extension("veg")]),
    (ProjectKind::Code, &[File("build.gradle")]),
    (ProjectKind::Code, &[File("build.gradle.kts")]),
    (ProjectKind::Code, &[File("cargo.toml")]),
    (ProjectKind::Code, &[File("cmakelists.txt")]),
    (ProjectKind::Code, &[File("composer.json")]),
    (ProjectKind::Code, &[File("go.mod")]),
    (ProjectKind::Code, &[File("package.json")]),
    (ProjectKind::Code, &[File("pom.xml")]),
    (ProjectKind::Code, &[File("pyproject.toml")]),
    (ProjectKind::Code, &[File("setup.py")]),
    (ProjectKind::Code, &[Extension("csproj")]),
    (ProjectKind::Code, &[Extension("sln")]),
    (ProjectKind::Code, &[Extension("slnx")]),
    (ProjectKind::Code, &[Extension("vcxproj")]),
    (
        ProjectKind::PortableProgram,
        &[Extension("exe"), Extension("dll")],
    ),
];

/// The name, in lower case, and the kind of an entry.
pub(crate) type Child = (String, EntryKind);

/// Which project a folder is, judging only by the names it holds.
pub(crate) fn detect(children: &[Child]) -> Option<ProjectKind> {
    RULES
        .iter()
        .find(|(_, clues)| {
            clues
                .iter()
                .all(|clue| children.iter().any(|child| fits(*clue, child)))
        })
        .map(|(kind, _)| *kind)
}

fn fits(clue: Clue, (name, kind): &Child) -> bool {
    match clue {
        File(expected) => *kind == EntryKind::File && name == expected,
        Folder(expected) => *kind == EntryKind::Folder && name == expected,
        Extension(expected) => {
            *kind == EntryKind::File
                && name
                    .rsplit_once('.')
                    .is_some_and(|(_, extension)| extension == expected)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(names: &[&str]) -> Option<ProjectKind> {
        let children: Vec<Child> = names
            .iter()
            .map(|name| match name.strip_suffix('/') {
                Some(folder) => (folder.to_owned(), EntryKind::Folder),
                None => ((*name).to_owned(), EntryKind::File),
            })
            .collect();
        detect(&children)
    }

    #[test]
    fn it_recognises_each_kind() {
        for (names, expected) in [
            (&["pyvenv.cfg", "lib/"][..], ProjectKind::PythonEnvironment),
            (&[".git", "readme.md"], ProjectKind::GitWorktree),
            (&[".git/", "package.json"], ProjectKind::Git),
            (&["assets/", "projectsettings/"], ProjectKind::Game),
            (&["song.rpp", "audio/"], ProjectKind::Reaper),
            (&["package.json"], ProjectKind::Code),
            (&["tool.exe", "core.dll"], ProjectKind::PortableProgram),
        ] {
            assert_eq!(kind_of(names), Some(expected), "{names:?}");
        }
    }

    #[test]
    fn a_pile_of_files_is_not_a_project() {
        for names in [
            &["setup.exe", "photo.jpg"][..],
            &["assets/"],
            &["song.rpp-bak"],
            &["rpp"],
            &["package.json/"],
            &[],
        ] {
            assert_eq!(kind_of(names), None, "{names:?}");
        }
    }
}
