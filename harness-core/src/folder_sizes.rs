//! The disk space the working trees' build folders keep, which a command that runs on GitHub would not leave here.

use std::path::{Path, PathBuf};

use crate::git::{caches_root, origin_owner_name, pool};
use crate::go_cache::disk_size;

/// A folder's size on disk. `repository` is the `owner/name` of the working tree it is in; None for a build cache,
/// whose path names its repository's checkout.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderSize {
    pub folder: PathBuf,
    pub repository: Option<String>,
    pub bytes: u64,
}

/// The size of every cargo build folder and every working tree's `node_modules` under `home`. Reads each file's size,
/// so it takes a while.
pub fn build_folder_sizes(home: &Path) -> Vec<FolderSize> {
    let cargo = subfolders(&caches_root(home)).flat_map(|slot| subfolders(&slot)).map(|cache| (cache.join("cargo-target"), None));
    let npm = subfolders(&pool(home)).map(|tree| (tree.join("node_modules"), origin_owner_name(&tree)));
    cargo
        .chain(npm)
        .filter(|(folder, _)| folder.is_dir())
        .filter_map(|(folder, repository)| Some(FolderSize { bytes: disk_size(&folder)?, folder, repository }))
        .collect()
}

fn subfolders(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cargo_and_npm_folders_of_every_working_tree_are_measured() {
        let home = std::env::temp_dir().join(format!("harness-folder-sizes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let (cargo, npm) = (caches_root(&home).join("wt-1/Users-u-app/cargo-target"), pool(&home).join("wt-1-ant/node_modules"));
        for folder in [&cargo, &npm] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("file"), vec![1; 50_000]).unwrap();
        }
        std::fs::create_dir_all(pool(&home).join("wt-2-bee/src")).unwrap();
        let sizes = build_folder_sizes(&home);
        assert_eq!(sizes.iter().map(|s| &s.folder).collect::<Vec<_>>(), [&cargo, &npm]);
        assert!(sizes.iter().all(|s| s.bytes >= 50_000 && s.repository.is_none()), "{sizes:?}");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
