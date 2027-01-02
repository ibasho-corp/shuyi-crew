//! The removal of a landed run's worktree, whole or not at all (ticket
//! 0215). `git worktree remove` deletes file by file and stops at the first
//! it can't, which on Windows is any file or folder in use: it then leaves a
//! folder without its `.git`, where a git command answers for the checkout
//! above it.
//!
//! So the worktree is moved aside first ([`ASIDE`]), in one rename: Windows
//! refuses to rename a folder in use, and leaves it as it was. Elsewhere a
//! folder that can't be emptied is looked for before anything is deleted
//! ([`stuck`]). Only then is it emptied, its `.git` last. Should that fail all
//! the same, it is put back, the files already deleted written again from its
//! index (one git ignores, a build's output, isn't in it); a call killed after
//! the move is finished by the next one.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{git, process};

/// What the folder's name ends in while it is being removed.
const ASIDE: &str = ".removing";

/// Where `worktree` is moved to.
pub fn aside_of(worktree: &Path) -> PathBuf {
    let mut name = worktree.as_os_str().to_owned();
    name.push(ASIDE);
    PathBuf::from(name)
}

/// Whether a removal of `worktree` was cut off after its move.
pub fn begun(worktree: &Path) -> bool {
    aside_of(worktree).is_dir()
}

/// Removes `worktree`, one of `root`'s repository, or says why it is still
/// there, whole. One with changes git would lose, a locked one and one with
/// submodules are refused, as `git worktree remove` refuses them.
pub fn remove(root: &Path, worktree: &Path) -> Result<(), String> {
    let aside = aside_of(worktree);
    if aside.is_dir() {
        finish(root, worktree, &aside)?;
        if !worktree.is_dir() {
            return Ok(());
        }
    }
    // Without it, git would answer for the checkout the folder is in.
    if !worktree.join(".git").is_file() {
        return Err("it has no `.git` file, so git no longer knows it as a worktree".to_owned());
    }
    clean(worktree, false)?;
    stuck(worktree)?;
    moved(root, worktree, &aside)?;
    finish(root, worktree, &aside)
}

/// Empties and removes `aside`, `worktree` moved, or puts it back.
fn finish(root: &Path, worktree: &Path, aside: &Path) -> Result<(), String> {
    if !aside.join(".git").exists() {
        // Cut off in git's own last step: nothing else is left in it.
        return fs::remove_dir(aside).map_err(|e| format!("{}: {e}", aside.display()));
    }
    // A move cut off between the rename and git's own record of it: until
    // git knows the folder there, nothing in it is deleted.
    if !recorded(root, aside) {
        let repaired = run(root, &["worktree", "repair", &aside.to_string_lossy()]);
        if !recorded(root, aside) {
            // Git has it where it was.
            if !worktree.exists() {
                let _ = fs::rename(aside, worktree);
            }
            let why = repaired.err().unwrap_or_default();
            return Err(format!("git doesn't know it as moved aside: {why}"));
        }
    }
    // Looked at again now that nobody works at its path: a file written
    // before the move is seen here.
    let removed = clean(aside, true)
        .and_then(|()| empty(aside))
        .and_then(|()| {
            // Forced for the files just deleted, which git takes as changes.
            let aside = aside.to_string_lossy();
            run(root, &["worktree", "remove", "--force", &aside])
        });
    removed.map_err(|why| match put_back(root, worktree, aside) {
        Ok(()) => why,
        Err(e) if aside.exists() => format!("{why}; what is left is in {} ({e})", aside.display()),
        Err(e) => format!("{why}; {e}"),
    })
}

/// Whether git lists `dir` as one of `root`'s worktrees.
fn recorded(root: &Path, dir: &Path) -> bool {
    let key = |path: &Path| {
        let real = fs::canonicalize(path);
        process::key(real.as_deref().unwrap_or(path))
    };
    let dir = key(dir);
    git::text(root, &["worktree", "list", "--porcelain"]).is_ok_and(|listed| {
        listed
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .any(|path| key(Path::new(path)) == dir)
    })
}

/// Moves `aside` back to `worktree`, with each file deleted from it.
fn put_back(root: &Path, worktree: &Path, aside: &Path) -> Result<(), String> {
    if worktree.exists() {
        return Err(format!("{} is there again", worktree.display()));
    }
    if !aside.join(".git").exists() {
        return Err("its `.git` is gone".to_owned());
    }
    // Before the move: one that fails, or is killed here, stays aside, where
    // the next call goes on. It writes only the files that are missing.
    run(aside, &["checkout-index", "--all", "--quiet", "--index"])?;
    moved(root, aside, worktree)
}

/// Refuses `dir` when a folder in it can't be emptied: on Unix, one its
/// owner may not write to or list. Windows refuses the rename instead.
fn stuck(dir: &Path) -> Result<(), String> {
    if cfg!(not(unix)) {
        return Ok(());
    }
    let mut left = vec![dir.to_owned()];
    while let Some(dir) = left.pop() {
        let failed = |e: std::io::Error| format!("{} can't be read: {e}", dir.display());
        if fs::symlink_metadata(&dir)
            .map_err(failed)?
            .permissions()
            .readonly()
        {
            return Err(format!("{} is read-only", dir.display()));
        }
        for entry in fs::read_dir(&dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            if entry.file_type().map_err(failed)?.is_dir() {
                left.push(entry.path());
            }
        }
    }
    Ok(())
}

/// Moves the worktree `from` to `to`, which mustn't be there: git would
/// move it inside. Git renames the folder, then records it: where the record
/// fails, the folder is renamed back.
fn moved(root: &Path, from: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        return Err(format!("{} is in the way", to.display()));
    }
    let args = [from.to_string_lossy(), to.to_string_lossy()];
    run(root, &["worktree", "move", &args[0], &args[1]]).map_err(|why| {
        if from.exists() || !to.exists() {
            return why;
        }
        match fs::rename(to, from) {
            Ok(()) => why,
            Err(e) => format!("{why}; it is in {} ({e})", to.display()),
        }
    })
}

/// Refuses the worktree at `dir` when it holds changes: any, or, once
/// `emptied` was begun, any but deleted files.
pub fn clean(dir: &Path, emptied: bool) -> Result<(), String> {
    let args = [
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let out = git::run(dir, &args)?;
    if !out.status.success() {
        return Err(git::reason(&out));
    }
    let listed = String::from_utf8_lossy(&out.stdout).into_owned();
    match listed.lines().find(|l| !(emptied && l.starts_with(" D "))) {
        None => Ok(()),
        Some(first) => Err(format!(
            "it has modified or untracked files (`{}`)",
            first.trim()
        )),
    }
}

/// Deletes all `dir` holds but its `.git`.
fn empty(dir: &Path) -> Result<(), String> {
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    for entry in fs::read_dir(dir).map_err(|e| failed(dir, e))? {
        let entry = entry.map_err(|e| failed(dir, e))?;
        if entry.file_name() == ".git" {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| failed(&path, e))?;
        let deleted = if kind.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            // A link to a folder is a folder's to delete on Windows.
            fs::remove_file(&path).or_else(|e| fs::remove_dir(&path).map_err(|_| e))
        };
        deleted.map_err(|e| failed(&path, e))?;
    }
    Ok(())
}

/// `git args` in `dir`, its failure in git's words.
fn run(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = git::run(dir, args)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(git::reason(&out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A repository with the worktree `wt`, `sub/a.txt` tracked in it.
    fn repository(name: &str) -> (PathBuf, PathBuf) {
        let top =
            std::env::temp_dir().join(format!("shuyi-crew-removal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let root = top.join("repo");
        fs::create_dir_all(root.join("sub")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(root.join("sub/a.txt"), "a\n").unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| git::text(&root, args).unwrap_or_else(|e| panic!("{e}"));
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&["config", "user.name", "test"]);
        git(&["config", "user.email", "test@example.invalid"]);
        git(&["config", "commit.gpgsign", "false"]);
        git(&["add", "."]);
        git(&["commit", "--quiet", "-m", "start"]);
        let worktree = top.join("wt");
        let at = worktree.to_string_lossy().into_owned();
        git(&["worktree", "add", "--quiet", "-b", "t", &at]);
        (root, worktree)
    }

    fn whole(worktree: &Path) {
        assert!(worktree.join(".git").is_file());
        assert!(worktree.join("sub/a.txt").is_file());
        let top = git::toplevel(worktree).unwrap_or_else(|e| panic!("{e}"));
        assert!(Path::new(&top).ends_with("wt"), "{top}");
        assert_eq!(clean(worktree, false), Ok(()));
        assert!(!begun(worktree));
    }

    fn done(root: &Path) {
        let _ = fs::remove_dir_all(root.parent().unwrap_or(root));
    }

    fn registered(root: &Path) -> usize {
        git::text(root, &["worktree", "list"]).map_or(0, |l| l.lines().count())
    }

    #[test]
    fn a_clean_worktree_goes_whole_and_one_with_changes_or_a_lock_stays() {
        let (root, worktree) = repository("clean");
        fs::write(worktree.join("left.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
        let why = remove(&root, &worktree).err().unwrap_or_default();
        assert!(why.contains("left.txt"), "{why}");
        fs::remove_file(worktree.join("left.txt")).unwrap_or_else(|e| panic!("{e}"));
        whole(&worktree);

        let at = worktree.to_string_lossy().into_owned();
        run(&root, &["worktree", "lock", &at]).unwrap_or_else(|e| panic!("{e}"));
        assert!(remove(&root, &worktree).is_err());
        whole(&worktree);
        run(&root, &["worktree", "unlock", &at]).unwrap_or_else(|e| panic!("{e}"));

        assert_eq!(remove(&root, &worktree), Ok(()));
        assert!(!worktree.exists() && !begun(&worktree));
        assert_eq!(registered(&root), 1);
        done(&root);
    }

    // Killed after the move, some of it deleted: the next call ends it. One
    // that can't be ended is put back, its deleted files written again.
    #[test]
    fn a_removal_cut_off_is_ended_or_put_back() {
        let (root, worktree) = repository("cut");
        let aside = aside_of(&worktree);
        moved(&root, &worktree, &aside).unwrap_or_else(|e| panic!("{e}"));
        fs::remove_dir_all(aside.join("sub")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(aside.join("new.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
        assert!(begun(&worktree));
        assert!(remove(&root, &worktree).is_err());
        fs::remove_file(worktree.join("new.txt")).unwrap_or_else(|e| panic!("{e}"));
        whole(&worktree);

        moved(&root, &worktree, &aside).unwrap_or_else(|e| panic!("{e}"));
        fs::remove_dir_all(aside.join("sub")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(remove(&root, &worktree), Ok(()));
        assert!(!worktree.exists() && !begun(&worktree));
        assert_eq!(registered(&root), 1);
        done(&root);
    }

    // Git can't record the move: nothing is deleted, and the folder is back.
    #[test]
    fn a_folder_git_cant_record_is_not_emptied() {
        let (root, worktree) = repository("unrepaired");
        fs::rename(&worktree, aside_of(&worktree)).unwrap_or_else(|e| panic!("{e}"));
        let record = root.join(".git/worktrees/wt/gitdir");
        let text = fs::read_to_string(&record).unwrap_or_else(|e| panic!("{e}"));
        fs::remove_file(&record).unwrap_or_else(|e| panic!("{e}"));
        fs::create_dir_all(record.join("in-the-way")).unwrap_or_else(|e| panic!("{e}"));
        let why = remove(&root, &worktree).err().unwrap_or_default();
        assert!(why.contains("git doesn't know it"), "{why}");
        fs::remove_dir_all(&record).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&record, text).unwrap_or_else(|e| panic!("{e}"));
        whole(&worktree);
        assert_eq!(remove(&root, &worktree), Ok(()));
        done(&root);
    }

    // The files can't be written again (the index is locked): it stays aside,
    // and the next call puts it back whole.
    #[test]
    fn a_restoration_that_fails_is_tried_again() {
        let (root, worktree) = repository("locked");
        let aside = aside_of(&worktree);
        moved(&root, &worktree, &aside).unwrap_or_else(|e| panic!("{e}"));
        fs::remove_dir_all(aside.join("sub")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(aside.join("new.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
        let lock = root.join(".git/worktrees/wt/index.lock");
        fs::write(&lock, "").unwrap_or_else(|e| panic!("{e}"));
        let why = remove(&root, &worktree).err().unwrap_or_default();
        assert!(why.contains("what is left is in"), "{why}");
        assert!(begun(&worktree) && !worktree.exists());
        assert!(aside.join(".git").is_file());

        fs::remove_file(&lock).unwrap_or_else(|e| panic!("{e}"));
        assert!(remove(&root, &worktree).is_err());
        fs::remove_file(worktree.join("new.txt")).unwrap_or_else(|e| panic!("{e}"));
        whole(&worktree);
        assert_eq!(remove(&root, &worktree), Ok(()));
        done(&root);
    }

    // Renamed with git's record of it not written: ended by the next call,
    // or put back whole.
    #[test]
    fn a_folder_moved_without_gits_record_is_still_removed() {
        let (root, worktree) = repository("unrecorded");
        let aside = aside_of(&worktree);
        fs::rename(&worktree, &aside).unwrap_or_else(|e| panic!("{e}"));
        fs::write(aside.join("new.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
        assert!(remove(&root, &worktree).is_err());
        fs::remove_file(worktree.join("new.txt")).unwrap_or_else(|e| panic!("{e}"));
        whole(&worktree);
        fs::rename(&worktree, &aside).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(remove(&root, &worktree), Ok(()));
        assert!(!worktree.exists() && !begun(&worktree));
        assert_eq!(registered(&root), 1);
        done(&root);
    }

    // The folder the incident left: no `.git`, inside another checkout.
    #[test]
    fn a_folder_without_its_git_is_left_alone() {
        let (root, _) = repository("bare");
        let folder = root.join("left");
        fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
        let why = remove(&root, &folder).err().unwrap_or_default();
        assert!(why.contains("no `.git` file"), "{why}");
        assert!(folder.is_dir());
        done(&root);
    }
}
