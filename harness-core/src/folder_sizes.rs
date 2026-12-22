//! The disk space the working trees' build folders keep, which a command that runs on GitHub would not leave here.

use std::path::{Path, PathBuf};

use crate::git::{caches_root, folder_key, origin_owner_name, pool, real};
use crate::go_cache::disk_size;

/// A folder's size on disk. `repository` is the `owner/name` of the repository it was built from, where known.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderSize {
    pub folder: PathBuf,
    pub repository: Option<String>,
    pub bytes: u64,
}

/// The size of every cargo build folder and every working tree's `node_modules` under `home`. Reads each file's size,
/// so it takes a while. A build cache's folder is named after its repository's main checkout, found among `checkouts`.
pub fn build_folder_sizes(home: &Path, checkouts: &[PathBuf]) -> Vec<FolderSize> {
    let repository_of = |cache: &Path| {
        let checkout = checkouts
            .iter()
            .find(|c| cache.ends_with(folder_key(&real(c))))?;
        origin_owner_name(checkout)
    };
    let caches = subfolders(&caches_root(home)).flat_map(|slot| subfolders(&slot));
    let cargo = caches.map(|cache| (cache.join("cargo-target"), repository_of(&cache)));
    let npm =
        subfolders(&pool(home)).map(|tree| (tree.join("node_modules"), origin_owner_name(&tree)));
    cargo
        .chain(npm)
        .filter(|(folder, _)| folder.is_dir())
        .filter_map(|(folder, repository)| {
            Some(FolderSize {
                bytes: disk_size(&folder)?,
                folder,
                repository,
            })
        })
        .collect()
}

fn subfolders(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cargo_and_npm_folders_of_every_working_tree_are_measured() {
        let home =
            std::env::temp_dir().join(format!("harness-folder-sizes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let checkout = home.join("app");
        std::fs::create_dir_all(&checkout).unwrap();
        for args in [
            &["init", "-q"][..],
            &["remote", "add", "origin", "https://github.com/o/app.git"],
        ] {
            crate::git::run("git", &checkout, args).unwrap();
        }
        let cache = caches_root(&home)
            .join("wt-1")
            .join(folder_key(&real(&checkout)));
        let (cargo, npm) = (
            cache.join("cargo-target"),
            pool(&home).join("wt-1-ant/node_modules"),
        );
        for folder in [&cargo, &npm] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("file"), vec![1; 50_000]).unwrap();
        }
        std::fs::create_dir_all(pool(&home).join("wt-2-bee/src")).unwrap();
        let sizes = build_folder_sizes(&home, &[checkout]);
        assert_eq!(
            sizes.iter().map(|s| &s.folder).collect::<Vec<_>>(),
            [&cargo, &npm]
        );
        assert!(sizes.iter().all(|s| s.bytes >= 50_000), "{sizes:?}");
        assert_eq!(
            sizes
                .iter()
                .map(|s| s.repository.as_deref())
                .collect::<Vec<_>>(),
            [Some("o/app"), None]
        );
        std::fs::remove_dir_all(&home).unwrap();
    }
}
