//! The Google Drive documents in projects' context. Each is a project context like any folder: a folder inside the
//! project's own, holding a read-only copy of the document as plain text, so everything that reads a context reads it.
//! The copies are brought up to date while Harness runs.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};
use tauri::{AppHandle, Manager};

use super::api::Google;
use super::drive::{self, DriveItem, Kind};
use super::{account, signed_in, DRIVE_AND_CONTACTS};
use crate::{db, home, with_db, workspace, Db};

/// The folder in a project's own folder that holds its copies; harness-core lists these contexts last
/// (db/project_rows.rs).
const FOLDER: &str = "google-drive";
/// How often Harness looks for changes in Drive.
const EVERY: Duration = Duration::from_secs(10 * 60);
/// The most files copied from a folder.
const MAX_FILES: usize = 200;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// proof of concept: made here at each start, as the inbox's tables are; move into harness-core's migrations when kept.
pub fn create_table(c: &Connection) -> Result<(), String> {
    c.execute_batch(
        // `listing`: the files it was copied from and when each was changed, to tell whether to copy it again.
        "CREATE TABLE IF NOT EXISTS google_drive_copies (
            path TEXT PRIMARY KEY, project_id TEXT NOT NULL, file_id TEXT NOT NULL, listing TEXT NOT NULL);",
    )
    .map_err(text)
}

struct Copy {
    path: PathBuf,
    file_id: String,
    listing: String,
}

/// The copies that are still a project's context.
fn all(c: &Connection) -> Result<Vec<Copy>, String> {
    let mut q = c
        .prepare(
            "SELECT d.path, d.file_id, d.listing FROM google_drive_copies d
             JOIN project_contexts p ON p.path = d.path AND p.project_id = d.project_id",
        )
        .map_err(text)?;
    let rows = q
        .query_map([], |r| Ok(Copy { path: r.get::<_, String>(0)?.into(), file_id: r.get(1)?, listing: r.get(2)? }))
        .map_err(text)?;
    rows.collect::<Result<_, _>>().map_err(text)
}

/// Copies the Drive file or folder `file` and adds the copy to the project's context; false when it is there already.
pub fn add(db: &Db, home: &Path, project: &str, file: &str) -> Result<bool, String> {
    // The id names the project's folder, so only a real id may.
    uuid::Uuid::parse_str(project).map_err(|_| format!("No project with id {project}."))?;
    if with_db(db, |c| path_of(c, project, file))?.is_some() {
        return Ok(false);
    }
    copy_to_project(db, home, &signed_in(db)?, project, file)
}

fn copy_to_project(db: &Db, home: &Path, google: &Google, project: &str, file: &str) -> Result<bool, String> {
    let item = drive::get(google, file)?;
    let files = files_in(google, &item)?;
    let path = free_path(&workspace::ensure(home, project)?.join(FOLDER), &item.name);
    write(home, google, &files, &path)?;
    let shown = path.to_string_lossy().into_owned();
    with_db(db, |c| {
        c.execute(
            "INSERT OR REPLACE INTO google_drive_copies (path, project_id, file_id, listing) VALUES (?1, ?2, ?3, ?4)",
            params![shown, project, file, listing(&files)],
        )
        .map_err(text)?;
        db::add_project_context(c, project, &shown)
    })
}

/// Where the project's copy of `file` is, while it is in its context.
fn path_of(c: &Connection, project: &str, file: &str) -> Result<Option<String>, String> {
    c.query_row(
        "SELECT d.path FROM google_drive_copies d
         JOIN project_contexts p ON p.path = d.path AND p.project_id = d.project_id
         WHERE d.project_id = ?1 AND d.file_id = ?2",
        [project, file],
        |r| r.get(0),
    )
    .optional()
    .map_err(text)
}

/// Takes the folder at `path` off the project's context, and deletes it if it is a Drive copy; false if it was not one of
/// the project's.
pub fn remove_project_context(c: &Connection, home: &Path, project: &str, path: &str) -> Result<bool, String> {
    let removed = db::remove_project_context(c, project, path)?;
    if removed {
        forget(c, home, path)?;
    }
    Ok(removed)
}

/// After a project context was removed: deletes it if it is a Drive copy. Any other folder is the user's and stays.
pub fn forget(c: &Connection, home: &Path, path: &str) -> Result<(), String> {
    let was_copy = c.execute("DELETE FROM google_drive_copies WHERE path = ?1", [path]).map_err(text)? > 0;
    if !was_copy {
        return Ok(());
    }
    delete_copy(home, Path::new(path))
}

/// Deletes the folder at `path`, only when it is directly inside a project's folder of Drive copies, with links
/// resolved. Every deletion here goes through this.
fn delete_copy(home: &Path, path: &Path) -> Result<(), String> {
    let Ok(real) = path.canonicalize() else { return Ok(()) };
    let projects = workspace::root(home).canonicalize().map_err(text)?;
    let inside: Vec<_> = real.strip_prefix(&projects).map(|rest| rest.iter().collect()).unwrap_or_default();
    if inside.len() != 3 || inside[1] != FOLDER {
        return Err(format!("{} is not a Google Drive copy, so it was not deleted.", path.display()));
    }
    std::fs::remove_dir_all(&real).map_err(|e| format!("Could not delete the copy at {}: {e}", path.display()))
}

/// Looks for changes in Drive every `EVERY`, on a thread of its own, while an account is signed in.
pub fn keep_up_to_date(app: AppHandle) {
    std::thread::spawn(move || loop {
        let db = app.state::<Db>();
        if let (Ok(home), Ok(Some(_))) = (home(&app), with_db(&db, |c| account::read(c, &DRIVE_AND_CONTACTS))) {
            for copy in with_db(&db, all).unwrap_or_default() {
                if let Err(e) = signed_in(&db).and_then(|google| update(&db, &home, &google, &copy)) {
                    eprintln!("Google Drive copy {}: {e}", copy.path.display());
                }
            }
        }
        std::thread::sleep(EVERY);
    });
}

fn update(db: &Db, home: &Path, google: &Google, copy: &Copy) -> Result<(), String> {
    let files = files_in(google, &drive::get(google, &copy.file_id)?)?;
    let now = listing(&files);
    if now == copy.listing && copy.path.exists() {
        return Ok(());
    }
    write(home, google, &files, &copy.path)?;
    let path = copy.path.to_string_lossy();
    let kept = with_db(db, |c| c.execute("UPDATE google_drive_copies SET listing = ?2 WHERE path = ?1", [path.as_ref(), &now]).map_err(text))?;
    // Taken off the project while it was being copied.
    if kept == 0 {
        delete_copy(home, &copy.path)?;
    }
    Ok(())
}

/// A file to copy, and the folder inside the copy it goes in.
#[derive(Debug, PartialEq)]
pub struct FileToCopy {
    pub folder: PathBuf,
    pub item: DriveItem,
}

/// `item` itself, or the files in it and its folders when it is a folder.
pub fn files_in(google: &Google, item: &DriveItem) -> Result<Vec<FileToCopy>, String> {
    if item.kind != Kind::Folder {
        return Ok(vec![FileToCopy { folder: PathBuf::new(), item: item.clone() }]);
    }
    let mut files = Vec::new();
    let mut folders = vec![(PathBuf::new(), item.id.clone())];
    while let Some((folder, id)) = folders.pop() {
        for child in drive::children(google, &id)? {
            if child.kind == Kind::Folder {
                folders.push((folder.join(file_name(&child.name)), child.id));
            } else {
                files.push(FileToCopy { folder: folder.clone(), item: child });
            }
            if files.len() + folders.len() > MAX_FILES {
                return Err(format!("\"{}\" holds more than {MAX_FILES} files. Add the folders or files you need from it instead.", item.name));
            }
        }
    }
    Ok(files)
}

fn listing(files: &[FileToCopy]) -> String {
    files.iter().map(|f| format!("{}/{} {} {}\n", f.folder.display(), f.item.name, f.item.id, f.item.modified_at)).collect()
}

/// Writes the files' copies to the folder at `path`, in place of an earlier copy only once every file is read.
fn write(home: &Path, google: &Google, files: &[FileToCopy], path: &Path) -> Result<(), String> {
    let new = path.with_file_name(format!(".new-{}", uuid::Uuid::new_v4()));
    let written = write_all(google, files, &new).and_then(|_| delete_copy(home, path)).and_then(|_| std::fs::rename(&new, path).map_err(text));
    if written.is_err() {
        let _ = delete_copy(home, &new);
    }
    written
}

fn write_all(google: &Google, files: &[FileToCopy], path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(text)?;
    for FileToCopy { folder, item } in files {
        let folder = path.join(folder);
        std::fs::create_dir_all(&folder).map_err(text)?;
        let contents = drive::read(google, item).map_err(|e| format!("\"{}\" could not be copied. {e}", item.name))?;
        for (name, content) in contents {
            let file = free_path(&folder, &name);
            std::fs::write(&file, content).map_err(text)?;
            // Read-only, as a change to the copy would not reach Drive and the next update would undo it.
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).map_err(text)?;
        }
    }
    Ok(())
}

/// `name` as a file name: Drive allows slashes and a leading dot in names.
pub fn file_name(name: &str) -> String {
    let allowed = |c: char| if c == '/' || c.is_control() { '-' } else { c };
    let name: String = name.trim().trim_start_matches('.').chars().map(allowed).take(120).collect();
    if name.is_empty() {
        "Untitled".into()
    } else {
        name
    }
}

/// The path for `name` in `folder`, numbered when it is taken, as Drive allows two files of one name.
pub fn free_path(folder: &Path, name: &str) -> PathBuf {
    let name = file_name(name);
    let (stem, end) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(stem, end)| (stem, format!(".{end}")));
    let mut path = folder.join(&name);
    let mut number = 2;
    while path.exists() {
        path = folder.join(format!("{stem} {number}{end}"));
        number += 1;
    }
    path
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
