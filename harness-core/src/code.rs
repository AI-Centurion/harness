//! `harness code def|refs|outline`: reading code by its definitions, in the languages source.rs lists, so an agent gets a
//! function's whole body, the places a name is used, or a file's layout without searching and then printing line
//! ranges. `def` and `refs` search the files git lists under the current folder (files.rs), source.rs parses
//! them and syntax.rs finds their definitions.

mod def;
mod files;
mod outline;
mod refs;
mod source;
mod syntax;

use std::path::Path;

pub use def::def;
pub use outline::outline;
pub use refs::refs;

/// `harness code def <name>`: every definition of `<name>`, or of `<Owner>::<name>` (also `<Owner>.<name>`) for one
/// in the impl block, trait or class `<Owner>` or defined on it, with its doc comments and numbered lines.
pub fn def_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code def", def)
}

/// `harness code refs <name>`: one line for each line that uses `<name>` other than to define it.
pub fn refs_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code refs", refs)
}

/// `harness code outline <file>`: the file's definitions, nested, with their line ranges.
pub fn outline_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code outline", outline)
}

/// Runs `run` on the current folder and the command's one argument, or fails with command `name`'s usage.
fn with_one_arg(args: &[String], name: &str, run: fn(&Path, &str) -> Result<String, String>) -> i32 {
    let [arg] = args else {
        eprintln!("{}", crate::usage(name));
        return 2;
    };
    crate::print(std::env::current_dir().map_err(|e| e.to_string()).and_then(|dir| run(&dir, arg)))
}

#[cfg(test)]
mod kinds_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod tests;
