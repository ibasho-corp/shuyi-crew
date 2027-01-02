//! The main chat's pull requests join the course by themselves (ticket
//! 0295): no agent has to remember `pr --add`.
//!
//! [`note`] is the rail on `git`'s part. Before each `git commit` and `git
//! push` of the conductor's session, its sub-agents' included as they have
//! its session id, it writes which branch that works on in the store's
//! `joined/`, a file for each. The command hasn't run yet, so where it makes
//! the branch or the worktree itself, and its words don't say which, its
//! folder is noted, and the branch read there later ([`resolve`]).
//!
//! [`look`] is the watcher's and the `Stop` hook's: it asks GitHub for the
//! open pull requests of the noted branches, and puts each on the course as
//! `pr --add` does ([`ready::join`]). Another chat's branch is never noted,
//! so its pull request never joins.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::github::{self, State};
use crate::hook::{
    Cd, GitCall, Sep, Shell, absolute, cd_target, drive_path, git_call, normal, placed, readable,
    same_dir, segments,
};
use crate::landing::number;
use crate::pull::Reader;
use crate::ready;
use crate::store::{Event, Kind, Store, start_item};
use crate::watch::question;
use crate::{course, git, scope};

/// The store's folder of the notes.
const DIR: &str = "joined";

/// What a [`look`] that failed is said with.
pub const UNREAD: &str = "the main chat's own pull requests weren't looked for";

/// How long GitHub has to answer a [`look`].
const ASK: Duration = Duration::from_secs(10);

/// One noted branch, or a folder whose branch isn't known yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Noted {
    /// The branch, as `origin` names it; `None` until it is read.
    branch: Option<String>,
    /// The worktree, or the folder the command names.
    worktree: PathBuf,
    /// When, in seconds since the Unix epoch.
    at: u64,
    /// The journal's last event then: a course that ended since takes the
    /// note with it.
    event: u64,
}

impl Noted {
    /// Its file: one a branch, so two hooks at once never mix two.
    fn file(&self, store: &Store) -> PathBuf {
        let (kind, of) = match &self.branch {
            Some(branch) => ("branch", branch.clone()),
            None => ("folder", self.worktree.to_string_lossy().into_owned()),
        };
        let digest = Sha256::digest(of.as_bytes());
        let hex = digest[..8].iter().fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
        store.dir().join(DIR).join(format!("{kind}-{hex}.json"))
    }

    fn write(&self, store: &Store) -> Result<(), String> {
        let path = self.file(store);
        let new = path.with_extension(std::process::id().to_string());
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let written = fs::create_dir_all(store.dir().join(DIR))
            .and_then(|()| fs::write(&new, text + "\n"))
            .and_then(|()| fs::rename(&new, &path));
        written.or_else(|e| {
            let _ = fs::remove_file(&new);
            // Another hook has it open, which notes the same branch.
            if path.is_file() {
                return Ok(());
            }
            Err(format!("{}: {e}", path.display()))
        })
    }

    /// Takes the note away, unless the branch was worked on again meanwhile.
    fn forget(&self, store: &Store) {
        let path = self.file(store);
        if read(&path).as_ref() == Some(self) {
            let _ = fs::remove_file(path);
        }
    }
}

fn read(path: &Path) -> Option<Noted> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn all(store: &Store) -> Vec<Noted> {
    let Ok(files) = fs::read_dir(store.dir().join(DIR)) else {
        return Vec::new();
    };
    files
        .filter_map(|file| Some(file.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| read(&path))
        .collect()
}

// ---- The note ---------------------------------------------------------------

/// Notes the branches that the `git commit`s and `git push`es of `command`,
/// run by `session` in `cwd`, work on, where that is the conductor's session
/// and a course is in force.
pub fn note(
    place: &git::Place,
    config: &Config,
    session: &str,
    cwd: &Path,
    command: &str,
    shell: Shell,
) -> Result<(), String> {
    if config.land.to != Target::PullRequest {
        return Ok(());
    }
    let calls = calls(command, shell);
    let works = |c: &&GitCall| c.commits() || c.sub == "push";
    let pending = || place.common.join(crate::store::DIR).join(DIR).is_dir();
    if calls.is_empty() || (!calls.iter().any(|c| works(&c)) && !pending()) {
        return Ok(());
    }
    let store = Store::open(&place.root)?;
    if !scope::is_conductor(&store, session) {
        return Ok(());
    }
    // Before this command takes away a worktree, or works on in it.
    for noted in all(&store).iter().filter(|n| n.branch.is_none()) {
        resolve(place, &store, noted)?;
    }
    if !calls.iter().any(|c| works(&c)) {
        return Ok(());
    }
    let events = store.events()?;
    if course::now(&events).is_none() {
        return Ok(());
    }
    let runs = branches_of_items(&events);
    let (at, event) = (question::now(), events.last().map_or(0, number));
    let mut failed = None;
    for (n, call) in calls.iter().enumerate().filter(|(_, c)| works(c)) {
        let folder = folder(cwd, call);
        let there = if folder.is_dir() {
            git::place(&folder)?
        } else {
            None
        };
        let another = there
            .as_ref()
            .is_some_and(|p| !same_dir(&p.common, &place.common));
        // Another repository's.
        if another && !call.lost {
            continue;
        }
        let worktree = there.filter(|_| !another);
        let root = worktree.as_ref().map_or(&folder, |p| &p.root);
        for branch in branches(cwd, &calls[..n], call, worktree.as_ref())? {
            if let Some(name) = &branch
                && (*name == config.land.main || runs.contains(name.as_str()))
            {
                continue;
            }
            if branch.is_none() && call.lost {
                continue;
            }
            let noted = Noted {
                branch,
                worktree: root.clone(),
                at,
                event,
            };
            if let Err(e) = noted.write(&store) {
                failed.get_or_insert(e);
            }
        }
    }
    failed.map_or(Ok(()), Err)
}

/// The branches items' own runs were ever on: their pull requests are theirs.
fn branches_of_items(events: &[Event]) -> BTreeSet<&str> {
    events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Start { parent: None, .. }) && start_item(e).is_some())
        .filter_map(|e| e.branch.as_deref())
        .collect()
}

fn folder(cwd: &Path, call: &GitCall) -> PathBuf {
    normal(&call.dirs.iter().fold(cwd.to_path_buf(), |b, d| b.join(d)))
}

/// The branches `call` works on, after `before` in one command, in
/// `worktree` if that is there already; `None` for one that only its folder
/// will tell.
fn branches(
    cwd: &Path,
    before: &[GitCall],
    call: &GitCall,
    worktree: Option<&git::Place>,
) -> Result<Vec<Option<String>>, String> {
    let (mut found, here) = match call.sub.as_str() {
        "push" => pushed(&call.args),
        _ => (Vec::new(), true),
    };
    if !here {
        return Ok(found);
    }
    let folder = folder(cwd, call);
    let made = before.iter().rev().find_map(|c| {
        // Where neither can be told, the last one counts.
        let same = if c.lost || call.lost {
            c.lost == call.lost
        } else {
            same_worktree(&self::folder(cwd, c), &folder)
        };
        if c.sub == "worktree" {
            let (path, branch) = added_worktree(&c.args)?;
            let at = normal(&self::folder(cwd, c).join(path));
            return is_in(&folder, &at).then_some(branch);
        }
        same.then(|| switched(c, worktree))
            .flatten()
            .map(Goes::branch)
    });
    match (made, worktree) {
        (Some(branch), _) => found.push(branch),
        // Detached, a push names the branch itself.
        (None, Some(place)) if !call.lost => {
            found.extend(git::current_branch(&place.root)?.map(Some));
        }
        (None, _) => found.push(None),
    }
    Ok(found)
}

/// Whether two folders are in one worktree, as far as is there now.
fn same_worktree(a: &Path, b: &Path) -> bool {
    let top = |dir: &Path| {
        let found = dir.ancestors().find(|d| d.join(".git").exists());
        found.unwrap_or(dir).to_path_buf()
    };
    same_dir(&top(a), &top(b))
}

/// Whether `dir` is `top` or a folder in it.
fn is_in(dir: &Path, top: &Path) -> bool {
    dir.ancestors().any(|d| same_dir(d, top))
}

/// The branches a `git push` with `args` names, as `origin` will have them,
/// and whether it pushes the one checked out too.
pub fn pushed(args: &[String]) -> (Vec<Option<String>>, bool) {
    let mut names = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-d" | "--delete" | "--tags" => return (Vec::new(), false),
            "-o" | "--push-option" | "--receive-pack" | "--exec" | "--repo" => {
                words.next();
            }
            // What follows is the shell's.
            w if w.contains(['>', '<']) => break,
            w if w.starts_with('-') => {}
            w => names.push(w),
        }
    }
    let refs = names.get(1..).unwrap_or_default();
    if refs.is_empty() {
        return (Vec::new(), true);
    }
    let (mut found, mut here) = (Vec::new(), false);
    for name in refs {
        let name = name.trim_start_matches('+');
        let (from, to) = name.split_once(':').unwrap_or((name, name));
        let to = to.strip_prefix("refs/heads/").unwrap_or(to);
        if from.is_empty() || to.starts_with("refs/") {
            continue;
        }
        if matches!(to, "" | "HEAD" | "@") || !readable(to) {
            here = true;
        } else {
            found.push(Some(to.to_owned()));
        }
    }
    (found, here)
}

/// The path and the branch of a `git worktree add` with `args`: no branch
/// where only the worktree will tell.
fn added_worktree(args: &[String]) -> Option<(&str, Option<String>)> {
    let args = args.strip_prefix(&["add".to_owned()])?;
    let (mut branch, mut names) = (None, Vec::new());
    let mut words = args.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "-b" | "-B" => branch = words.next(),
            "--reason" => {
                words.next();
            }
            w if w.contains(['>', '<']) => break,
            w if w.starts_with('-') => {}
            w => names.push(w),
        }
    }
    let path = *names.first()?;
    Some((path, branch.filter(|b| readable(b)).map(str::to_owned)))
}

/// Where a `git switch` goes.
enum Goes {
    /// To this branch.
    To(String),
    /// To one that can't be read.
    Somewhere,
}

impl Goes {
    fn to(name: Option<&str>) -> Self {
        name.filter(|b| readable(b))
            .map_or(Self::Somewhere, |b| Self::To(b.to_owned()))
    }

    fn branch(self) -> Option<String> {
        match self {
            Self::To(branch) => Some(branch),
            Self::Somewhere => None,
        }
    }
}

/// Where the `git switch` or `git checkout` `call` goes, in `worktree`;
/// `None` where it goes nowhere.
fn switched(call: &GitCall, worktree: Option<&git::Place>) -> Option<Goes> {
    let switch = match call.sub.as_str() {
        "switch" => true,
        "checkout" => false,
        _ => return None,
    };
    let mut words = call.args.iter().map(String::as_str);
    let mut name = None;
    while let Some(word) = words.next() {
        match word {
            "-c" | "-C" | "--create" | "--force-create" | "--orphan" if switch => {
                return Some(Goes::to(words.next()));
            }
            "-b" | "-B" | "--orphan" if !switch => {
                return Some(Goes::to(words.next()));
            }
            // Of files, or of a commit.
            "--" if !switch => return None,
            w if w.contains(['>', '<']) => break,
            "-" => return Some(Goes::Somewhere),
            w if w.starts_with('-') => {}
            w => {
                name.get_or_insert(w);
            }
        }
    }
    let name = name?;
    if !readable(name) {
        return Some(Goes::Somewhere);
    }
    let there = |at: &str| {
        worktree.is_some_and(|w| git::has_ref(&w.root, &format!("{at}{name}")).unwrap_or(false))
    };
    let is_branch =
        there("refs/heads/") || there(&format!("refs/remotes/{}/", crate::refs::REMOTE));
    (switch || is_branch).then(|| Goes::to(is_branch.then_some(name)))
}

/// The `git` calls of `command`, each in the folder it most likely runs in.
/// A claim needs to be sure of that (`hook`'s own reading); a note is better
/// off with the folder of `cd x && check 2>&1 | tail && git commit`, of `cd
/// x || exit`, and of a variable the command itself sets.
fn calls(command: &str, shell: Shell) -> Vec<GitCall> {
    let segments = segments(command, shell);
    let mut vars: BTreeMap<String, String> = BTreeMap::new();
    let (mut dirs, mut lost) = (Vec::new(), false);
    let mut calls = Vec::new();
    let mut before = Sep::Then;
    for (words, after) in &segments {
        let apart = matches!(before, Sep::Or | Sep::Apart) || *after == Sep::Apart;
        before = *after;
        let words: Vec<String> = bare(words).iter().map(|w| expanded(w, &vars)).collect();
        if let Some(set) = assigned(&words) {
            vars.extend(set);
            continue;
        }
        match cd_target(&words) {
            Cd::Not => {}
            _ if apart => {}
            Cd::To(dir) => {
                let dir = on_this_system(&dir, shell);
                if absolute(&dir) {
                    dirs.clear();
                    lost = false;
                }
                dirs.push(dir);
            }
            Cd::Lost => lost = true,
        }
        let Some(mut call) = git_call(&words) else {
            continue;
        };
        call.dirs = call
            .dirs
            .iter()
            .map(|d| on_this_system(d, shell))
            .collect::<Vec<_>>();
        if call.sub == "worktree" {
            call.args = call.args.iter().map(|a| on_this_system(a, shell)).collect();
        }
        call.lost = !placed(&call.dirs) && (lost || call.dirs.iter().any(|d| !readable(d)));
        call.dirs.splice(0..0, dirs.iter().cloned());
        calls.push(call);
    }
    calls
}

fn on_this_system(word: &str, shell: Shell) -> String {
    if cfg!(windows) && shell == Shell::Posix {
        drive_path(word)
    } else {
        word.to_owned()
    }
}

/// `words` without the brackets and the shell's own words around a call.
fn bare(words: &[String]) -> Vec<String> {
    let own = |w: &&String| {
        matches!(
            w.as_str(),
            "if" | "then" | "else" | "elif" | "do" | "while" | "until" | "!" | "time" | "{" | "("
        )
    };
    let mut words: Vec<String> = words.iter().skip_while(own).cloned().collect();
    if let Some(first) = words.first_mut()
        && first.starts_with('(')
    {
        *first = first.trim_start_matches('(').to_owned();
        if let Some(last) = words.last_mut() {
            *last = last.trim_end_matches(')').to_owned();
        }
    }
    words
}

/// What `words` set, where they are nothing but that: `a=b`, and
/// PowerShell's `$a = b`.
fn assigned(words: &[String]) -> Option<Vec<(String, String)>> {
    let words = match words {
        [name, is, value] if name.starts_with('$') && is == "=" => &[format!("{name}={value}")][..],
        [word, rest @ ..] if matches!(word.as_str(), "export" | "local" | "readonly") => rest,
        words => words,
    };
    let one = |word: &String| {
        let (name, value) = word.split_once('=')?;
        let name = name.strip_prefix('$').unwrap_or(name);
        let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        plain.then(|| (name.to_owned(), value.to_owned()))
    };
    (!words.is_empty())
        .then(|| words.iter().map(one).collect())
        .flatten()
}

/// `word` with each variable of `vars` put in.
fn expanded(word: &str, vars: &BTreeMap<String, String>) -> String {
    let mut parts = word.split('$');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (braced, text) = part
            .strip_prefix('{')
            .map_or((false, part), |text| (true, text));
        let end = text
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(text.len());
        let (name, rest) = text.split_at(end);
        let rest = if braced {
            rest.strip_prefix('}')
        } else {
            Some(rest)
        };
        if let (Some(value), Some(rest)) = (vars.get(name), rest) {
            out.push_str(value);
            out.push_str(rest);
        } else {
            out.push('$');
            out.push_str(part);
        }
    }
    out
}

// ---- The look ---------------------------------------------------------------

/// Puts the folder `noted` in its branch's place, once the command made it:
/// the branch its worktree was on at its first commit since, by git's own
/// log there, or the one it went to.
fn resolve(place: &git::Place, store: &Store, noted: &Noted) -> Result<(), String> {
    if !noted.worktree.is_dir() {
        return Ok(());
    }
    let Some(there) = git::place(&noted.worktree)? else {
        return Ok(());
    };
    if !same_dir(&there.common, &place.common) {
        noted.forget(store);
        return Ok(());
    }
    let args = ["log", "-g", "--date=unix", "--format=%gd%x09%gs", "HEAD"];
    let log = git::text(&there.root, &args)?;
    let now = git::current_branch(&there.root)?;
    let Some(branch) = branch_in(&log, noted.at, now) else {
        return Ok(());
    };
    if git::has_branch(&there.root, &branch)? {
        let known = Noted {
            branch: Some(branch),
            worktree: there.root,
            ..noted.clone()
        };
        known.write(store)?;
    }
    noted.forget(store);
    Ok(())
}

/// The branch of the first commit since `at` in `log`, a worktree's log of
/// `HEAD`, newest first, or the one it went to where none was made; `now`,
/// the one it is on. `None` while nothing was done.
fn branch_in(log: &str, at: u64, now: Option<String>) -> Option<String> {
    let moved = |what: &str| {
        let (from, to) = what
            .strip_prefix("checkout: moving from ")?
            .split_once(" to ")?;
        Some((from.to_owned(), to.to_owned()))
    };
    let rows: Vec<(u64, &str)> = log
        .lines()
        .rev()
        .filter_map(|line| {
            let (when, what) = line.split_once('\t')?;
            let when = when.split_once("@{")?.1.strip_suffix('}')?;
            Some((when.parse().ok()?, what))
        })
        .collect();
    let since = rows.iter().position(|(when, _)| *when >= at)?;
    let mut on = None;
    for (n, (_, what)) in rows.iter().enumerate().skip(since) {
        if let Some((_, to)) = moved(what) {
            on = Some(to);
        } else if what.starts_with("commit") {
            return on
                .or_else(|| rows[n..].iter().find_map(|(_, w)| Some(moved(w)?.0)))
                .or(now);
        }
    }
    on
}

/// Puts on the course each open pull request of a noted branch that isn't on
/// it, and lets go of the notes that are over. Whether one joined.
pub fn look(root: &Path, config: &Config, store: &Store) -> Result<bool, String> {
    let mut noted = all(store);
    if noted.is_empty() || config.land.to != Target::PullRequest {
        return Ok(false);
    }
    let events = store.events()?;
    let ended = events
        .iter()
        .rfind(|e| matches!(e.kind, Kind::CourseEnded {}))
        .map_or(0, number);
    noted.retain(|n| {
        let over = n.event < ended;
        if over {
            n.forget(store);
        }
        !over
    });
    let Reader::GitHub(repo) = Reader::of(root, config) else {
        return Ok(false);
    };
    if course::now(&events).is_none() {
        return Ok(false);
    }
    if noted.iter().any(|n| n.branch.is_none())
        && let Some(place) = git::place(root)?
    {
        for folder in noted.iter().filter(|n| n.branch.is_none()) {
            resolve(&place, store, folder)?;
        }
        noted = all(store);
    }
    let runs = branches_of_items(&events);
    let on: BTreeSet<String> = (course::added(&events).into_iter())
        .map(|a| a.branch)
        .collect();
    let mut asked: BTreeMap<&str, &Noted> = BTreeMap::new();
    for one in &noted {
        match one.branch.as_deref() {
            Some(branch) if runs.contains(branch) || branch == config.land.main => {
                one.forget(store);
            }
            Some(branch) if !on.contains(branch) => drop(asked.insert(branch, one)),
            _ => {}
        }
    }
    if asked.is_empty() {
        return Ok(false);
    }
    let names: Vec<&str> = asked.keys().copied().collect();
    let read = github::read(root, &repo, &names, Instant::now() + ASK);
    let (mut joined, mut failed) = (false, None);
    for (branch, prs) in read {
        let prs = match prs {
            Ok(prs) => prs,
            Err(why) => {
                failed.get_or_insert(why);
                continue;
            }
        };
        let mut open = prs.iter().filter(|pr| pr.state == State::Open).peekable();
        // It ended after the last work on its branch: one that ended before
        // may have a next one to come.
        if open.peek().is_none()
            && let Some(one) = asked.get(branch.as_str())
            && (prs.iter().filter_map(|pr| pr.ended_at)).any(|at| at >= one.at)
        {
            one.forget(store);
        }
        for pr in open {
            match ready::join(root, store, &repo, pr, true) {
                Ok(how) => joined |= how == ready::Joined::Added,
                Err(why) => drop(failed.get_or_insert(why)),
            }
        }
    }
    failed.map_or(Ok(joined), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(command: &str, shell: Shell) -> Vec<(String, Vec<String>, bool)> {
        calls(command, shell)
            .into_iter()
            .map(|c| (c.sub, c.dirs, c.lost))
            .collect()
    }

    #[test]
    fn a_call_is_read_in_the_folder_it_most_likely_runs_in() {
        for command in [
            "cd /work/x && git commit -m a",
            "cd /work/x && check 2>&1 | tail -3 && git commit -m a",
            "cd /work/x || exit 1; git commit -m a",
            "W=/work/x; cd \"$W\" && git commit -m a",
            "export W=/work; cd ${W}/x\ngit commit -m a",
            "(cd /work/x && git commit -m a)",
            "cd - ; git -C /work/x commit -m a",
            "cd /work && if git -C x commit -m a; then echo; fi",
        ] {
            let all = calls(command, Shell::Posix);
            let [call] = all.as_slice() else {
                panic!("{command}: {all:?}");
            };
            assert!(!call.lost, "{command}");
            assert!(
                same_dir(&folder(Path::new("/c"), call), Path::new("/work/x")),
                "{command}: {call:?}"
            );
        }
        let ps = "$w = 'D:\\w'\nSet-Location $w\ngit commit -m a";
        assert_eq!(
            read(ps, Shell::PowerShell),
            [("commit".to_owned(), vec!["D:\\w".to_owned()], false)]
        );
        for command in ["cd \"$W\" && git commit", "cd - && git commit"] {
            assert!(calls(command, Shell::Posix)[0].lost, "{command}");
        }
        // It changes no folder of what follows.
        assert_eq!(
            read("cd /work | x; git push", Shell::Posix),
            [("push".to_owned(), vec![], false)]
        );
    }

    #[test]
    fn a_push_says_which_branches_it_makes() {
        let of = |text: &str| {
            let args: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
            let (found, here) = pushed(&args);
            (found.into_iter().flatten().collect::<Vec<_>>(), here)
        };
        let named = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        assert_eq!(of(""), (named(&[]), true));
        assert_eq!(of("-u origin HEAD"), (named(&[]), true));
        assert_eq!(of("origin 2>"), (named(&[]), true));
        assert_eq!(of("origin $b"), (named(&[]), true));
        assert_eq!(of("-u origin a"), (named(&["a"]), false));
        assert_eq!(
            of("origin +HEAD:refs/heads/a b:c"),
            (named(&["a", "c"]), false)
        );
        for nothing in ["origin --delete a", "origin :a", "origin refs/tags/v1"] {
            assert_eq!(of(nothing), (named(&[]), false), "{nothing}");
        }
    }

    #[test]
    fn a_folder_has_the_branch_of_its_first_commit_since() {
        let now = || Some("now".to_owned());
        let log = "HEAD@{90}\tcheckout: moving from b to other\n\
                   HEAD@{80}\tcommit: x\n\
                   HEAD@{80}\tcheckout: moving from main to b\n\
                   HEAD@{70}\tcommit: older\n";
        let is = |at, name: Option<&str>| assert_eq!(branch_in(log, at, now()).as_deref(), name);
        is(75, Some("b"));
        is(70, Some("main"));
        is(85, Some("other"));
        is(95, None);
        let made = "HEAD@{80}\tcommit: x\nHEAD@{80}\t\n";
        assert_eq!(branch_in(made, 80, now()), now());
    }
}
