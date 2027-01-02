//! What a branch changed since it left its base, as git itself counts it
//! (ticket 0273): each file's lines from `git diff --numstat`, the blocks it
//! moved from `--color-moved`, and the files its attributes mark made. No
//! file is opened here: one git doesn't track yet is counted by git too,
//! through an index of its own ([`Scratch`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::git;

/// The commit at which `head` left `base`. During a merge, with `merging`,
/// `head` is taken for the commit that the merge will be, so what it brings
/// from the base is no change of the branch.
///
/// # Errors
///
/// Git can't tell: why.
pub fn left_base(root: &Path, base: &str, head: &str, merging: bool) -> Result<String, String> {
    let heads = if merging {
        git::merge_heads(root)?
    } else {
        Vec::new()
    };
    let mut args = vec!["merge-base", base, head];
    args.extend(heads.iter().map(String::as_str));
    git::text(root, &args)
}

/// An index of its own beside a worktree's, and a folder for what a git that
/// writes it stores, so that neither the worktree's index nor its objects
/// change. Both go when it is dropped.
#[derive(Debug)]
pub struct Scratch {
    dir: PathBuf,
    /// The repository's own objects.
    objects: OsString,
}

impl Scratch {
    /// A copy of the index of the worktree `root`.
    ///
    /// # Errors
    ///
    /// Git can't name the index, or it can't be copied.
    pub fn of(root: &Path) -> Result<Self, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let args = [
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "index",
            "--git-path",
            "objects",
        ];
        let paths = git::text(root, &args)?;
        let mut paths = paths.lines();
        let index = paths.next().unwrap_or_default();
        let objects = paths.next().unwrap_or_default().into();
        let dir = std::env::temp_dir().join(format!(
            "shuyi-crew-index-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // Never one that is there: it would be another's.
        std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let scratch = Self { dir, objects };
        let made = std::fs::create_dir(scratch.dir.join("objects"))
            .and_then(|()| std::fs::copy(index, scratch.index()));
        match made {
            Ok(_) => Ok(scratch),
            // A repository with nothing staged yet may have none.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(scratch),
            Err(e) => Err(format!("the index can't be copied: {e}")),
        }
    }

    fn index(&self) -> PathBuf {
        self.dir.join("index")
    }

    /// Runs `git args` in `dir` on this index.
    ///
    /// # Errors
    ///
    /// Git didn't run, or it failed: why.
    pub fn git(&self, dir: &Path, args: &[&str]) -> Result<Output, String> {
        let out = git::finish(
            git::command(dir)
                .env("GIT_INDEX_FILE", self.index())
                .env("GIT_OBJECT_DIRECTORY", self.dir.join("objects"))
                .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.objects)
                .args(args),
            args,
        )?;
        succeeded(out, args)
    }

    /// Lists in this index, with none of their content, the files `paths` of
    /// the worktree `root`, which git doesn't track.
    fn add_untracked(&self, root: &Path, paths: &[&str]) -> Result<(), String> {
        let list = self.dir.join("paths");
        std::fs::write(&list, paths.join("\0")).map_err(|e| format!("{}: {e}", list.display()))?;
        let from = format!("--pathspec-from-file={}", list.display());
        let args = [
            "--literal-pathspecs",
            "add",
            "--intent-to-add",
            &from,
            "--pathspec-file-nul",
        ];
        self.git(root, &args).map(drop)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `out`, or why `git args` failed.
fn succeeded(out: Output, args: &[&str]) -> Result<Output, String> {
    if out.status.success() {
        return Ok(out);
    }
    Err(format!(
        "`git {}` failed: {}",
        args.join(" "),
        git::reason(&out)
    ))
}

/// The side of a diff that is not the base.
#[derive(Debug)]
enum Side {
    /// What a commit holds.
    Commit(String),
    /// What an index holds.
    Index(Scratch),
    /// The files of the worktree, those git doesn't track yet included.
    Worktree(Option<Scratch>),
}

/// The change of the worktree `root` from the commit `from` to a side.
#[derive(Debug)]
pub struct Changed<'a> {
    root: &'a Path,
    from: String,
    side: Side,
}

/// How git is told to paint a removed line that it finds elsewhere too.
const MOVED: &str = "magenta ul";
/// How such a line starts, and no other does.
const MOVED_START: &str = "\x1b[4;35m-";

impl<'a> Changed<'a> {
    /// From `from` to what `commit` holds.
    pub fn to_commit(root: &'a Path, from: String, commit: &str) -> Self {
        let side = Side::Commit(commit.to_owned());
        Self { root, from, side }
    }

    /// From `from` to what the index `scratch` holds.
    pub fn to_index(root: &'a Path, from: String, scratch: Scratch) -> Self {
        let side = Side::Index(scratch);
        Self { root, from, side }
    }

    /// From `from` to the worktree's files.
    ///
    /// # Errors
    ///
    /// Git can't list those it doesn't track.
    pub fn to_worktree(root: &'a Path, from: String) -> Result<Self, String> {
        let args = ["ls-files", "--others", "--exclude-standard", "-z"];
        let out = succeeded(git::run(root, &args)?, &args)?;
        let text = String::from_utf8_lossy(&out.stdout);
        // One that ends in `/` is another repository's folder.
        let untracked: Vec<&str> = text
            .split('\0')
            .filter(|p| !p.is_empty() && !p.ends_with('/'))
            .collect();
        let scratch = if untracked.is_empty() {
            None
        } else {
            let scratch = Scratch::of(root)?;
            scratch.add_untracked(root, &untracked)?;
            Some(scratch)
        };
        let side = Side::Worktree(scratch);
        Ok(Self { root, from, side })
    }

    /// The commit it is counted from.
    pub fn from(&self) -> &str {
        &self.from
    }

    /// The output of `git diff` with `options`, `before` ahead of `diff`, of
    /// this change in `paths`, or of all of it.
    fn diff(&self, before: &[&str], options: &[&str], paths: &[String]) -> Result<Output, String> {
        let mut args = before.to_vec();
        args.extend(["diff", "-M", "--no-ext-diff", "--no-textconv"]);
        args.extend(options);
        let scratch = match &self.side {
            Side::Commit(commit) => {
                args.extend([self.from.as_str(), commit]);
                None
            }
            Side::Index(scratch) => {
                args.extend(["--cached", self.from.as_str()]);
                Some(scratch)
            }
            Side::Worktree(scratch) => {
                args.push(&self.from);
                scratch.as_ref()
            }
        };
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
        match scratch {
            Some(scratch) => scratch.git(self.root, &args),
            None => succeeded(git::run(self.root, &args)?, &args),
        }
    }

    /// Each changed file and its lines, added and removed together: a
    /// renamed one under its new path, a binary one left out.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn lines(&self) -> Result<Vec<(String, u64)>, String> {
        let out = self.diff(&[], &["--numstat", "-z"], &[])?;
        Ok(numstat(&String::from_utf8_lossy(&out.stdout)))
    }

    /// The removed lines of each file that only moved, in the same file or to
    /// another, re-indented or not, as `git diff --color-moved` finds them.
    /// `but`, [`all_but`]'s pathspecs, says which files are no part of it.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn moved(&self, but: &[String]) -> Result<BTreeMap<String, u64>, String> {
        let painted = [
            format!("color.diff.oldMoved={MOVED}"),
            format!("color.diff.oldMovedAlternative={MOVED}"),
        ];
        let before = [
            "-c",
            &painted[0],
            "-c",
            &painted[1],
            "-c",
            "color.diff.old=red",
            "-c",
            "core.quotePath=false",
        ];
        let options = [
            "-U0",
            "--color=always",
            "--color-moved=blocks",
            "--color-moved-ws=allow-indentation-change",
            "--ws-error-highlight=none",
            "--submodule=short",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ];
        let mut paths = vec![".".to_owned()];
        paths.extend_from_slice(but);
        let out = self.diff(&before, &options, &paths)?;
        Ok(moved_lines(&String::from_utf8_lossy(&out.stdout)))
    }

    /// Those of `paths` that the project's attributes mark
    /// `linguist-generated`.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn generated(&self, paths: &[&str]) -> Result<BTreeSet<String>, String> {
        if paths.is_empty() {
            return Ok(BTreeSet::new());
        }
        let args = ["check-attr", "--stdin", "-z", "linguist-generated"];
        let out = succeeded(git::run_with(self.root, &args, &paths.join("\0"))?, &args)?;
        let text = String::from_utf8_lossy(&out.stdout);
        let fields: Vec<&str> = text.split('\0').collect();
        Ok(fields
            .as_chunks()
            .0
            .iter()
            .filter(|[_, _, value]| matches!(*value, "set" | "true"))
            .map(|[path, _, _]| (*path).to_owned())
            .collect())
    }
}

/// The pathspec of everything but what `glob` names, as
/// [`shuyi_crew_plan::glob_matches`] reads it: only `*` is special there.
pub fn all_but(glob: &str) -> String {
    let mut spec = ":(top,exclude,glob)".to_owned();
    for c in glob.chars() {
        if matches!(c, '?' | '[' | '\\') {
            spec.push('\\');
        }
        spec.push(c);
    }
    spec
}

/// The pathspecs of everything but what [`Changed::generated`] finds.
pub const ALL_BUT_GENERATED: [&str; 2] = [
    ":(top,exclude,attr:linguist-generated)",
    ":(top,exclude,attr:linguist-generated=true)",
];

/// `git diff --numstat -z`'s files: `<added>\t<removed>\t<path>`, a renamed
/// one's two paths in the next two fields, a binary one's numbers `-`.
fn numstat(text: &str) -> Vec<(String, u64)> {
    let mut files = Vec::new();
    let mut fields = text.split('\0');
    while let Some(entry) = fields.next() {
        let mut parts = entry.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let path = if path.is_empty() {
            fields.next();
            fields.next().unwrap_or_default()
        } else {
            path
        };
        if let (Ok(added), Ok(removed)) = (added.parse::<u64>(), removed.parse::<u64>()) {
            files.push((path.to_owned(), added + removed));
        }
    }
    files
}

/// `line` without its colors.
fn plain(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('\x1b') {
        text.push_str(before);
        rest = after.split_once('m').map_or("", |(_, rest)| rest);
    }
    text + rest
}

/// How many lines of each file a colored diff paints [`MOVED`], under the
/// path [`numstat`] gives it: its new one, or a deleted file's old one.
fn moved_lines(diff: &str) -> BTreeMap<String, u64> {
    let mut files: BTreeMap<String, u64> = BTreeMap::new();
    let mut path = String::new();
    // Before a file's first hunk: a removed line may look like a header.
    let mut header = false;
    for line in diff.lines() {
        if line.starts_with(MOVED_START) {
            *files.entry(path.clone()).or_default() += 1;
            continue;
        }
        let line = plain(line);
        if line.starts_with("diff --git ") {
            header = true;
        } else if header && line.starts_with("@@") {
            header = false;
        } else if header {
            let named = |side: &str| {
                let name = line.strip_prefix(side)?;
                Some(name.trim_end_matches('\t').to_owned())
            };
            if let Some(name) = named("--- a/").or_else(|| named("+++ b/")) {
                path = name;
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numstat_reads_a_rename_under_its_new_path_and_no_binary_file() {
        let text = "3\t1\ta b.rs\0-\t-\timage.png\x000\t2\t\0old.rs\0new.rs\x005\t0\tlast.md\0";
        let want = [("a b.rs", 4), ("new.rs", 2), ("last.md", 5)];
        assert_eq!(numstat(text), want.map(|(p, n)| (p.to_owned(), n)));
        assert_eq!(numstat(""), []);
    }

    #[test]
    fn a_moved_line_counts_under_its_file_and_a_removed_header_is_none() {
        let diff = "\x1b[1mdiff --git a/a.rs b/a.rs\x1b[m\n\x1b[1m--- a/a.rs\x1b[m\n\
                    \x1b[1m+++ b/a.rs\x1b[m\n\x1b[36m@@ -1,3 +0,0 @@\x1b[m\n\
                    \x1b[4;35m-moved\x1b[m\n\x1b[31m--- a/b.rs\x1b[m\n\x1b[4;35m-moved\x1b[m\n\
                    \x1b[1mdiff --git a/gone é.rs b/gone é.rs\x1b[m\n\
                    \x1b[1m--- a/gone é.rs\t\x1b[m\n\x1b[1m+++ /dev/null\x1b[m\n\
                    \x1b[36m@@ -1 +0,0 @@\x1b[m\n\x1b[4;35m-moved\x1b[m\n";
        let want = [("a.rs", 2), ("gone é.rs", 1)];
        let want: BTreeMap<String, u64> = want.map(|(p, n)| (p.to_owned(), n)).into();
        assert_eq!(moved_lines(diff), want);
    }

    #[test]
    fn a_glob_is_gits_with_only_its_stars_special() {
        assert_eq!(all_but("a/**/b*"), ":(top,exclude,glob)a/**/b*");
        assert_eq!(all_but("a[1]?"), ":(top,exclude,glob)a\\[1]\\?");
    }
}
