//! The agent's side of asking the user for a secret: `harness secret request` connects to the socket the app listens
//! on (the app's side is in the app's `secrets` module) and prints the path of the file the value was saved to, and
//! `harness secret done` deletes that file. The value is never printed.

use crate::cli::RETRY_WITHOUT_SANDBOX;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

pub const SOCKET: &str = "request.sock";

/// The folder of this user's temporary folder that holds the socket and the saved secrets.
pub fn dir() -> PathBuf {
    std::env::temp_dir().join(if cfg!(debug_assertions) { "harness-secrets-dev" } else { "harness-secrets" })
}

/// The socket's path, as written and with symbolic links resolved (`/var` is one on macOS), for Claude Code's sandbox.
pub fn socket_paths() -> Vec<String> {
    let mut paths = vec![dir().join(SOCKET)];
    if let Ok(real) = dir().canonicalize() {
        paths.push(real.join(SOCKET));
    }
    paths.dedup();
    paths.iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// `harness secret request <name> <reason>`, run by an agent; returns the exit code.
pub fn request(args: &[String]) -> i32 {
    let [name, reason] = args else {
        eprintln!("{}", crate::usage("secret request"));
        return 2;
    };
    let asked = UnixStream::connect(dir().join(SOCKET)).and_then(|mut s| {
        let flat = |t: &str| t.replace(['\n', '\r'], " ");
        s.write_all(format!("{}\n{}\n", flat(name), flat(reason)).as_bytes())?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line)?;
        Ok(line)
    });
    match asked {
        Ok(line) if line.starts_with('/') => {
            print!("{line}");
            0
        }
        Ok(line) if !line.trim().is_empty() => {
            eprint!("{line}");
            1
        }
        Ok(_) => {
            eprintln!("Error: Harness closed the request.");
            1
        }
        Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => {
            eprintln!("Error: the Harness app is not answering ({e}). {RETRY_WITHOUT_SANDBOX} If that fails too, ask the user to quit Harness and open it again.");
            1
        }
        Err(e) => {
            eprintln!("Error: could not reach the Harness app ({e}). {RETRY_WITHOUT_SANDBOX} If that fails too, ask the user whether Harness is open.");
            1
        }
    }
}

/// `harness secret done <path>`, run by an agent; returns the exit code.
pub fn done(args: &[String]) -> i32 {
    let [path] = args else {
        eprintln!("{}", crate::usage("secret done"));
        return 2;
    };
    let p = Path::new(path);
    // `parent` is lexical, so a path with `..` in it never counts.
    if p.parent() != Some(dir().as_path()) || p.file_name().is_some_and(|f| f == SOCKET) {
        eprintln!("Error: {path} is not a secret file from Harness.");
        return 1;
    }
    match std::fs::remove_file(p) {
        Ok(()) => 0,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => {
            eprintln!("Error: could not delete {path}: {e}");
            1
        }
    }
}
