use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A disk at a given moment: each path, counted from the root, and what it is.
pub type Tree = BTreeMap<PathBuf, Node>;

/// An entry, with everything that must survive being moved and put back.
///
/// The date of a folder is left out: Windows changes it whenever an entry goes in
/// or out, even if it comes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A file.
    File {
        /// Its bytes.
        content: Vec<u8>,
        /// Its last change.
        modified: SystemTime,
        /// Whether it is marked as read-only.
        read_only: bool,
    },
    /// A folder.
    Folder,
    /// A link.
    Link {
        /// Where it points to.
        target: PathBuf,
    },
}

/// Reads a whole folder without following links.
pub fn read_tree(root: &Path) -> Tree {
    let mut tree = Tree::new();
    let mut pending = vec![root.to_owned()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).expect("a readable folder") {
            let entry = entry.expect("a readable entry");
            let path = entry.path();
            let node = read_node(&path, &entry.metadata().expect("its details"));
            if node == Node::Folder {
                pending.push(path.clone());
            }
            let relative = path.strip_prefix(root).expect("it is inside the root");
            tree.insert(relative.to_owned(), node);
        }
    }
    tree
}

fn read_node(path: &Path, metadata: &fs::Metadata) -> Node {
    if metadata.is_symlink() {
        Node::Link {
            target: fs::read_link(path).expect("its target"),
        }
    } else if metadata.is_dir() {
        Node::Folder
    } else {
        Node::File {
            content: fs::read(path).expect("its content"),
            modified: metadata.modified().expect("its date"),
            read_only: metadata.permissions().readonly(),
        }
    }
}
