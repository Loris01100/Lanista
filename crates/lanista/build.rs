//! Gives the game the short hash of the commit it is built from, as `LANISTA_COMMIT`,
//! followed by `-dirty` when tracked files differ from it, and `unknown` outside a git
//! repository or without git.

use std::process::Command;

/// The output of `git <args>`, trimmed, if git ran and succeeded.
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn main() {
    let commit = git(&["rev-parse", "--short", "HEAD"]).map_or_else(
        || "unknown".to_owned(),
        |hash| {
            let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
                .is_some_and(|changes| !changes.is_empty());
            if dirty { format!("{hash}-dirty") } else { hash }
        },
    );
    println!("cargo:rustc-env=LANISTA_COMMIT={commit}");
    // A new commit or checkout changes HEAD or the index; an edit makes
    // the tree dirty. Cargo then runs this again.
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        println!("cargo:rerun-if-changed={dir}/index");
    }
    for tracked in [
        "../../crates",
        "../../data",
        "../../assets",
        "../../Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={tracked}");
    }
}
