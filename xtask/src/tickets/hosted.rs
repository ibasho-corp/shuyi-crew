//! `cargo xtask tickets landed <id>`, this repository's `land.landed`
//! (ticket 0134, `docs/shuyi-crew-ron.md`): the copy of a landed ticket
//! that was never committed in this checkout goes ([`landed`]).

use std::path::Path;

use super::sessions::{Runner, Tickets};
use super::wait::git;

/// Removes each `tickets/open/<id>-*.md` of the checkout `root` that git
/// doesn't track there, once `origin/main` has the ticket in
/// `tickets/done/`: the copy a ticket was planned from before it was on
/// `main`, which would else be listed as work for good. Any other is left.
/// What it did, a line each.
///
/// # Errors
///
/// `git` failed, or a file couldn't be read or removed: why.
pub fn landed(root: &Path, id: &str, runner: &dyn Runner) -> Result<Vec<String>, String> {
    let open = root.join("tickets").join("open");
    let said = |e: std::io::Error| format!("{}: {e}", open.display());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&open).map_err(said)? {
        let name = entry.map_err(said)?.file_name();
        let name = name.to_string_lossy().into_owned();
        if name.starts_with(&format!("{id}-"))
            && Path::new(&name).extension().is_some_and(|e| e == "md")
        {
            names.push(name);
        }
    }
    names.sort();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let tree = git(
        runner,
        root,
        &[
            "ls-tree",
            "-r",
            "--name-only",
            "origin/main",
            "--",
            "tickets/done",
        ],
    )?;
    let done = Tickets::from_tree(&tree).done.contains(id);
    let mut lines = Vec::new();
    for name in names {
        let path = format!("tickets/open/{name}");
        let tracked = !git(runner, root, &["ls-files", "--", &path])?
            .trim()
            .is_empty();
        lines.push(if tracked {
            let changed = !git(runner, root, &["status", "--porcelain", "--", &path])?
                .trim()
                .is_empty();
            let how = if changed {
                "tracked here, with changes"
            } else {
                "tracked here: a merge of main moves it"
            };
            format!("left {path}: {how}")
        } else if !done {
            format!("left {path}: {id} isn't in tickets/done/ on origin/main")
        } else {
            std::fs::remove_file(open.join(&name)).map_err(|e| format!("{path}: {e}"))?;
            format!("removed {path}: {id} is done on origin/main")
        });
    }
    Ok(lines)
}

#[cfg(test)]
mod tests;
