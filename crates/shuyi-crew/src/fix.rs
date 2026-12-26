//! One owner per failing check (ticket 0084): `shuyi-crew fix`'s claims,
//! after Shuyi Engine's engine#3755, its key taken from the caller.
//!
//! A check that fails on `main` is fixed by one session, the one that
//! claims it, and every later session finds that claim without a message:
//! the claim is a ref, `refs/shuyi-crew/fixes/<key>`, on `origin` when the
//! clone has one and local when it has none, as a project's reserved ids
//! are ([`crate::ids`]). It points at a commit of the empty tree with no
//! parent, reachable from no branch, whose message names the check, the
//! owner's branch, its item and pull request when known, the `main`
//! commit the failure was seen on and why ([`Claim`]). A new ref is
//! pushed with an empty lease, so the first claim wins; a renewal, a
//! takeover and a give-up replace it leased on the commit they read, so of
//! two writers one wins.
//!
//! The key is the check's name as CI or the test runner prints it,
//! normalised (whitespace runs one space, trimmed), its SHA-256's first 12
//! hex digits after a readable prefix of the name ([`key`]). Shuyi Crew
//! never reads a project's output to make one (`AGENTS.md` rule 4): the
//! caller names the check.
//!
//! What is pure here: the key, the claim's message written and read back,
//! the staleness rule ([`standing`]) and the wait's loop ([`wait`]). The
//! ref I/O is [`Refs`]. Reading a pull request's state is the binary's: it
//! runs the project's `land.pr_state`, or `gh`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::{git, refs};

/// Where the claims live.
pub const PREFIX: &str = "refs/shuyi-crew/fixes/";

/// The schema name of `fix who --json`.
pub const SCHEMA: &str = "shuyi-crew/fix-who/v1";

/// Seconds without a push, and without an open pull request, after which
/// a claim is stale.
pub const STALE_AFTER: u64 = 2 * 60 * 60;

/// The most characters of the readable prefix of a key.
const READABLE: usize = 40;

/// The hex digits of a key's hash.
const HASH_DIGITS: usize = 12;

/// The default seconds between two of `fix wait`'s looks.
pub const DEFAULT_INTERVAL: u64 = 120;

/// The fewest seconds between two of `fix wait`'s looks.
pub const MIN_INTERVAL: u64 = 30;

/// Failed looks in a row after which `fix wait` gives up (exit 1).
pub const FAILURES: u32 = 3;

/// `fix wait`'s exit when nobody fixes the check any more: the claim is
/// stale, its owner gave up, or there is none. The next step is to claim it.
pub const EXIT_CLAIM_IT: u8 = 5;

/// `fix wait`'s exit when `--timeout` runs out first.
pub const EXIT_TIMEOUT: u8 = 4;

/// The name `check` is keyed by: whitespace runs one space, trimmed.
pub fn normalised(check: &str) -> String {
    check.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The key of `check`: a readable prefix of its normalised name (at most
/// [`READABLE`] characters of `a`-`z`, `0`-`9` and `_`, each run of any
/// other a `-`), then `-` and the first [`HASH_DIGITS`] hex digits of the
/// normalised name's SHA-256. Two spellings that normalise alike give one
/// key.
///
/// # Errors
///
/// A name that is empty once normalised, or holds a control character.
pub fn key(check: &str) -> Result<String, String> {
    let name = normalised(check);
    if name.is_empty() {
        return Err("a check's name is needed: the failing check as CI prints it".to_owned());
    }
    if name.chars().any(char::is_control) {
        return Err("a check's name is one line, with no control character".to_owned());
    }
    let mut readable = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if readable.chars().count() >= READABLE {
            break;
        }
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            readable.push(c);
        } else if !readable.is_empty() && !readable.ends_with('-') {
            readable.push('-');
        }
    }
    let readable = readable.trim_end_matches('-');
    let readable = if readable.is_empty() {
        "check"
    } else {
        readable
    };
    let digest = Sha256::digest(name.as_bytes());
    let mut hash = String::new();
    for b in &digest[..HASH_DIGITS / 2] {
        let _ = write!(hash, "{b:02x}");
    }
    Ok(format!("{readable}-{hash}"))
}

/// The ref of `check`'s claim: [`PREFIX`] and its [`key`].
///
/// # Errors
///
/// As [`key`].
pub fn ref_name(check: &str) -> Result<String, String> {
    Ok(format!("{PREFIX}{}", key(check)?))
}

const CHECK: &str = "Check: ";
const BRANCH: &str = "Branch: ";
const ITEM: &str = "Item: ";
const PR: &str = "Pr: ";
const SEEN: &str = "Seen: ";
const WHY: &str = "Why: ";
const GAVE_UP: &str = "Gave-up: yes";

/// One claim, as its commit's message holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The check's name, normalised.
    pub check: String,
    /// The owner's branch.
    pub branch: String,
    /// The owner's item, when its journal has a start open on the branch.
    pub item: Option<String>,
    /// The owner's pull request, when it named one.
    pub pr: Option<u32>,
    /// The `main` commit the failure was seen on.
    pub seen: String,
    /// Why the owner claims it: one line.
    pub why: String,
    /// The owner gave up: anyone may claim it at once.
    pub gave_up: bool,
}

impl Claim {
    /// Its commit's message, before the nonce: a subject naming the ref,
    /// then one field a line. A field's value is one line: a newline in it
    /// would read as another field.
    pub fn message(&self) -> String {
        let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut message = format!(
            "Fix {}\n\n{CHECK}{}\n{BRANCH}{}\n",
            key(&self.check).unwrap_or_else(|_| "check".to_owned()),
            one(&self.check),
            one(&self.branch)
        );
        if let Some(item) = &self.item {
            let _ = writeln!(message, "{ITEM}{}", one(item));
        }
        if let Some(pr) = self.pr {
            let _ = writeln!(message, "{PR}{pr}");
        }
        let _ = writeln!(message, "{SEEN}{}", one(&self.seen));
        let _ = writeln!(message, "{WHY}{}", one(&self.why));
        if self.gave_up {
            let _ = writeln!(message, "{GAVE_UP}");
        }
        message
    }

    /// The claim a commit's `message` holds: `None` when it names no
    /// check, branch or seen commit.
    pub fn read(message: &str) -> Option<Self> {
        let field = |prefix: &str| {
            message
                .lines()
                .find_map(|l| l.strip_prefix(prefix))
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Some(Self {
            check: field(CHECK)?,
            branch: field(BRANCH)?,
            item: field(ITEM),
            pr: field(PR).and_then(|n| n.parse().ok()),
            seen: field(SEEN)?,
            why: field(WHY).unwrap_or_default(),
            gave_up: message.lines().any(|l| l.trim() == GAVE_UP),
        })
    }

    /// Its owner, in a few words: the branch, then its pull request and
    /// item when known.
    pub fn owner(&self) -> String {
        let mut owner = self.branch.clone();
        let mut more = Vec::new();
        if let Some(pr) = self.pr {
            more.push(format!("#{pr}"));
        }
        if let Some(item) = &self.item {
            more.push(item.clone());
        }
        if !more.is_empty() {
            let _ = write!(owner, " ({})", more.join(", "));
        }
        owner
    }
}

/// Where the owner's pull request stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrState {
    /// Open.
    Open,
    /// Merged.
    Merged,
    /// Closed unmerged.
    Closed,
    /// The branch has none.
    Missing,
    /// It couldn't be read: why.
    Unknown(String),
}

/// A project's `land.pr_state` answer, or a `gh`-built one, read: one word
/// on a line of its own, `open`, `merged`, `closed` or `none` (any case);
/// `draft` is an open one (ticket 0131).
/// Lines around it are let be, so a test runner's own lines are no answer.
pub fn pr_word(out: &str) -> Option<PrState> {
    out.lines()
        .find_map(|l| match l.trim().to_ascii_lowercase().as_str() {
            "open" | "draft" => Some(PrState::Open),
            "merged" => Some(PrState::Merged),
            "closed" => Some(PrState::Closed),
            "none" => Some(PrState::Missing),
            _ => None,
        })
}

/// Where a claim stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// Its owner fixes the check: wait for it.
    Open,
    /// Nobody fixes it any more: claim it.
    Stale,
    /// The fix landed, the claim not released yet: merge `main`.
    Landed,
}

impl Standing {
    /// Its word, in the text.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Stale => "stale",
            Self::Landed => "landed",
        }
    }
}

/// What a claim's standing is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The time now, in seconds since the epoch.
    pub now: u64,
    /// The last time it was renewed: the later of its claim commit's time
    /// and the owner's branch's tip's, in seconds since the epoch.
    pub renewed: u64,
    /// The owner's pull request.
    pub pr: PrState,
    /// The owner's branch's tip is on `main` and is past the commit the
    /// failure was seen on: its fix landed.
    pub tip_landed: bool,
    /// The owner gave up.
    pub gave_up: bool,
}

/// The rule: a claim is **landed** when its pull request merged or its
/// branch's tip is on `main`; **stale** when its owner gave up, its pull
/// request closed unmerged, or its branch has no pull request and nothing
/// was pushed for [`STALE_AFTER`]; else **open**. A pull request that
/// can't be read leaves it open: whether one is open is unknown. The
/// string says why.
pub fn standing(facts: &Facts) -> (Standing, String) {
    let quiet = facts.now.saturating_sub(facts.renewed);
    if facts.gave_up {
        return (Standing::Stale, "its owner gave up".to_owned());
    }
    if facts.pr == PrState::Merged {
        return (Standing::Landed, "its pull request merged".to_owned());
    }
    if facts.tip_landed {
        return (Standing::Landed, "its branch is on main".to_owned());
    }
    match &facts.pr {
        PrState::Closed => (
            Standing::Stale,
            "its pull request closed unmerged".to_owned(),
        ),
        PrState::Missing if quiet >= STALE_AFTER => (
            Standing::Stale,
            format!("no pull request, and no push for {}", age(quiet)),
        ),
        PrState::Missing => (
            Standing::Open,
            format!("no pull request yet, last pushed {} ago", age(quiet)),
        ),
        PrState::Open => (Standing::Open, "its pull request is open".to_owned()),
        PrState::Unknown(why) => (
            Standing::Open,
            format!("its pull request can't be read ({why}), so it is taken as open"),
        ),
        PrState::Merged => unreachable!("answered above"),
    }
}

/// `secs` in hours and minutes: `2h 05m`, or `7m`.
pub fn age(secs: u64) -> String {
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if h == 0 {
        format!("{m}m")
    } else {
        format!("{h}h {m:02}m")
    }
}

/// One claim as `fix who` and `announce` show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FixClaim {
    /// The check's key.
    pub key: String,
    /// The check's name.
    pub check: String,
    /// The owner's branch.
    pub branch: String,
    /// The owner's item, when known.
    pub item: Option<String>,
    /// The owner's pull request, when it named one.
    pub pr: Option<u32>,
    /// The `main` commit the failure was seen on.
    pub seen: String,
    /// Why the owner claims it.
    pub why: String,
    /// Seconds since it was claimed or renewed, or its branch pushed.
    pub age_secs: u64,
    /// Open, stale or landed.
    pub standing: Standing,
    /// Why it stands so.
    pub standing_why: String,
}

impl FixClaim {
    /// Its line of text: `<check>: <standing> (<why>), <owner>, seen on
    /// <sha>, <age>`.
    pub fn line(&self) -> String {
        let claim = self.claim();
        format!(
            "{}: {} ({}); owner {}, seen on {}, {} ago",
            self.check,
            self.standing.word(),
            self.standing_why,
            claim.owner(),
            short(&self.seen),
            age(self.age_secs)
        )
    }

    /// The [`Claim`] it shows.
    pub fn claim(&self) -> Claim {
        Claim {
            check: self.check.clone(),
            branch: self.branch.clone(),
            item: self.item.clone(),
            pr: self.pr,
            seen: self.seen.clone(),
            why: self.why.clone(),
            gave_up: false,
        }
    }
}

/// `fix who --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/fix-who/v1")]
pub struct FixWhoV1 {
    /// `shuyi-crew/fix-who/v1`.
    pub schema: String,
    /// The check asked about, when one was.
    pub check: Option<String>,
    /// The claims: every one, or the asked check's (none: nobody).
    pub claims: Vec<FixClaim>,
}

/// The first 12 characters of a commit id.
pub fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// The line a claim's owner answers each `[shuyi-intent]` with while the
/// claim is open (`announce --step`).
pub fn courtesy(claim: &Claim, owner_item: &str) -> String {
    let pr = claim
        .pr
        .map_or_else(|| "its pull request".to_owned(), |n| format!("#{n}"));
    format!(
        "[shuyi-fix] {owner_item} fixing {} on main since {} ({pr}): your push fails it until \
         {pr} lands; don't fix or suggest it; fix wait {}",
        claim.check,
        short(&claim.seen),
        claim.check
    )
}

// ---- The refs ---------------------------------------------------------------

/// Why a claim's ref wasn't written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    /// It no longer was what the write was leased on: another writer won.
    Lost,
    /// The write failed for another reason (offline, no rights): why.
    Refused(String),
}

/// The claims' refs of the clone at `root`: on `origin` when it has one,
/// else local refs every worktree shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refs {
    /// The checkout's root.
    pub root: PathBuf,
    /// Whether the clone has `origin`.
    pub remote: bool,
}

impl Refs {
    /// The claims' refs of the checkout at `root`.
    ///
    /// # Errors
    ///
    /// When git can't say whether the clone has `origin`.
    pub fn new(root: &Path) -> Result<Self, String> {
        Ok(Self {
            root: root.to_path_buf(),
            remote: git::has_remote(root, refs::REMOTE)?,
        })
    }

    /// Every claim's ref and its commit, read from `origin` (each commit
    /// fetched, so its message reads here) or the clone.
    ///
    /// # Errors
    ///
    /// When `origin` or git can't answer.
    pub fn list(&self) -> Result<Vec<(String, String)>, String> {
        let pairs: Vec<(String, String)> = if self.remote {
            refs::list(&self.root, &format!("{PREFIX}*"))?
        } else {
            git::text(
                &self.root,
                &[
                    "for-each-ref",
                    "--format=%(refname)%09%(objectname)",
                    PREFIX,
                ],
            )?
            .lines()
            .filter_map(|line| {
                let (name, commit) = line.split_once('\t')?;
                Some((name.to_owned(), commit.to_owned()))
            })
            .collect()
        };
        let pairs: Vec<(String, String)> = pairs
            .into_iter()
            .filter(|(name, _)| name.starts_with(PREFIX))
            .collect();
        if self.remote && !pairs.is_empty() {
            let names: Vec<String> = pairs.iter().map(|(n, _)| n.clone()).collect();
            refs::fetch_commits(&self.root, &names)?;
        }
        Ok(pairs)
    }

    /// The commit `name` points at, if it exists, fetched so it reads here.
    ///
    /// # Errors
    ///
    /// When `origin` or git can't answer.
    pub fn get(&self, name: &str) -> Result<Option<String>, String> {
        if self.remote {
            let found = refs::listed(&self.root, name)?;
            if found.is_some() {
                refs::fetch_commits(&self.root, &[name.to_owned()])?;
            }
            Ok(found)
        } else {
            let args = ["rev-parse", "--verify", "--quiet", name];
            let out = git::run(&self.root, &args)?;
            Ok(out
                .status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned()))
        }
    }

    /// The claim the commit `commit` (already here) holds, and its time in
    /// seconds since the epoch: `None` when it holds none.
    pub fn read(&self, commit: &str) -> Option<(Claim, u64)> {
        let text = git::text(&self.root, &["cat-file", "commit", commit]).ok()?;
        let (head, message) = text.split_once("\n\n")?;
        let time = head
            .lines()
            .find_map(|l| l.strip_prefix("committer "))
            .and_then(|l| l.rsplit(' ').nth(1))
            .and_then(|t| t.parse().ok())?;
        Some((Claim::read(message)?, time))
    }

    /// A commit for `claim`: the empty tree, no parent, its message and a
    /// nonce.
    ///
    /// # Errors
    ///
    /// When git can't make it.
    pub fn commit(&self, claim: &Claim) -> Result<String, String> {
        refs::commit_with(&self.root, &claim.message())
    }

    /// Creates `name` at `commit` only while it doesn't exist.
    ///
    /// # Errors
    ///
    /// [`NotWritten::Lost`] when it exists.
    pub fn create(&self, name: &str, commit: &str) -> Result<(), NotWritten> {
        if self.remote {
            return refs::create(&self.root, name, commit).map_err(|e| match e {
                refs::NotCreated::Lost { .. } => NotWritten::Lost,
                refs::NotCreated::Refused(why) => NotWritten::Refused(why),
            });
        }
        // An empty old value: only while the ref doesn't exist.
        self.local(&["update-ref", name, commit, ""])
            .map_err(|why| match self.get(name) {
                Ok(Some(found)) if found != commit => NotWritten::Lost,
                _ => NotWritten::Refused(why),
            })
    }

    /// Moves `name` from `old` to `new` only while it points at `old`.
    ///
    /// # Errors
    ///
    /// [`NotWritten::Lost`] when it no longer does.
    pub fn replace(&self, name: &str, old: &str, new: &str) -> Result<(), NotWritten> {
        let written = if self.remote {
            refs::replace(&self.root, name, old, new)
        } else {
            self.local(&["update-ref", name, new, old])
        };
        written.map_err(|why| self.lost_if(name, old, why))
    }

    /// Deletes `name` only while it points at `own`.
    ///
    /// # Errors
    ///
    /// [`NotWritten::Lost`] when it no longer does.
    pub fn delete(&self, name: &str, own: &str) -> Result<(), NotWritten> {
        let written = if self.remote {
            refs::delete(&self.root, name, own)
        } else {
            self.local(&["update-ref", "-d", name, own])
        };
        written.map_err(|why| self.lost_if(name, own, why))
    }

    /// A failed leased write's why: [`NotWritten::Lost`] when `name` is
    /// read to point elsewhere than `old` now.
    fn lost_if(&self, name: &str, old: &str, why: String) -> NotWritten {
        match self.get(name) {
            Ok(found) if found.as_deref() != Some(old) => NotWritten::Lost,
            _ => NotWritten::Refused(why),
        }
    }

    /// A local `git update-ref`, its old value checked by git: why it
    /// failed.
    fn local(&self, args: &[&str]) -> Result<(), String> {
        let out = git::run(&self.root, args)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            ))
        }
    }
}

// ---- The wait ---------------------------------------------------------------

/// What one of `fix wait`'s looks saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// No claim of the check.
    Nobody,
    /// A claim, and where it stands.
    Held(FixClaim),
}

/// Tells the time and sleeps: the real one, or a test's.
pub trait Clock {
    /// The time since some fixed start.
    fn now(&self) -> Duration;
    /// Waits `span`.
    fn sleep(&self, span: Duration);
}

/// The [`Clock`] that sleeps.
#[derive(Debug, Clone, Copy)]
pub struct RealClock {
    start: std::time::Instant,
}

impl Default for RealClock {
    fn default() -> Self {
        Self {
            start: std::time::Instant::now(),
        }
    }
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn sleep(&self, span: Duration) {
        std::thread::sleep(span);
    }
}

/// How `fix wait` ended: its exit code and its answer, the next step on
/// its last line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waited {
    /// 0 when the fix landed, [`EXIT_CLAIM_IT`], [`EXIT_TIMEOUT`], or 1
    /// when [`FAILURES`] looks in a row failed.
    pub code: u8,
    /// What it saw, then the next step.
    pub text: String,
    /// How many looks it made.
    pub looks: u32,
}

/// Waits on `check`'s fix: looks with `look` every `interval`, and returns
/// when its claim is released after it was seen held (the fix landed),
/// when it stands landed, when it is stale or there is none to wait on,
/// when [`FAILURES`] looks in a row failed, or when `timeout` runs out.
/// Each failed look's why goes to `warn`.
pub fn wait(
    check: &str,
    interval: Duration,
    timeout: Option<Duration>,
    clock: &dyn Clock,
    look: &mut dyn FnMut() -> Result<Seen, String>,
    warn: &mut dyn FnMut(&str),
) -> Waited {
    let start = clock.now();
    let mut held: Option<FixClaim> = None;
    let mut failures = 0;
    let mut looks = 0;
    let merge = "next: `git merge origin/main`, run the checks, push, then `gh pr ready` if your \
                 pull request waits as a draft";
    let claim_it = format!(
        "next: claim it, `shuyi-crew fix claim {check:?} --seen <main commit> --why <text>`, and \
         fix it on a branch from origin/main"
    );
    loop {
        looks += 1;
        match look() {
            Ok(Seen::Nobody) => {
                let (code, text) = match &held {
                    Some(claim) => (
                        0,
                        format!(
                            "landed: {}'s claim of {check} was released as landed\n{merge}",
                            claim.branch
                        ),
                    ),
                    None => (
                        EXIT_CLAIM_IT,
                        format!("nobody: no session claims {check}\n{claim_it}"),
                    ),
                };
                return Waited { code, text, looks };
            }
            Ok(Seen::Held(claim)) => {
                failures = 0;
                match claim.standing {
                    Standing::Landed => {
                        return Waited {
                            code: 0,
                            text: format!("landed: {}\n{merge}", claim.line()),
                            looks,
                        };
                    }
                    Standing::Stale => {
                        return Waited {
                            code: EXIT_CLAIM_IT,
                            text: format!("stale: {}\n{claim_it}", claim.line()),
                            looks,
                        };
                    }
                    Standing::Open => held = Some(claim),
                }
            }
            Err(why) => {
                failures += 1;
                warn(&format!("look {looks} failed ({failures} in a row): {why}"));
                if failures >= FAILURES {
                    return Waited {
                        code: 1,
                        text: format!(
                            "unknown: {FAILURES} looks in a row failed, the last: {why}\nnext: \
                             say what failed, and ask"
                        ),
                        looks,
                    };
                }
            }
        }
        let elapsed = clock.now().saturating_sub(start);
        let pause = match timeout {
            Some(limit) if elapsed >= limit => {
                let still = held
                    .as_ref()
                    .map_or_else(|| format!("{check} not read"), FixClaim::line);
                return Waited {
                    code: EXIT_TIMEOUT,
                    text: format!(
                        "timeout: still waiting: {still}\nnext: run `shuyi-crew fix wait` again, \
                         or ask"
                    ),
                    looks,
                };
            }
            Some(limit) => interval.min(limit.saturating_sub(elapsed)),
            None => interval,
        };
        clock.sleep(pause);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn two_spellings_of_one_check_give_one_key() {
        let a = key("shuyi-crew::hook  the_plugin_ships\tthe_skill ").unwrap_or_default();
        let b = key(" shuyi-crew::hook the_plugin_ships the_skill").unwrap_or_default();
        assert_eq!(a, b);
        assert!(
            a.starts_with("shuyi-crew-hook-the_plugin_ships-the_ski"),
            "{a}"
        );
        let (readable, hash) = a.rsplit_once('-').unwrap_or_default();
        assert_eq!(readable.chars().count(), READABLE);
        assert_eq!(hash.len(), HASH_DIGITS);
        assert!(
            hash.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_ne!(
            a,
            key("shuyi-crew::hook the_plugin_ships the_skill2").unwrap_or_default()
        );
        // Case is kept in the hash: two names that differ only in case are
        // two checks.
        assert_ne!(
            a,
            key("SHUYI-crew::hook the_plugin_ships the_skill").unwrap_or_default()
        );
    }

    #[test]
    fn a_key_is_a_ref_component_whatever_the_name() {
        for name in ["..", "a..b.lock", "@{x}", "日本", "~^:?*[\\", "-x-"] {
            let k = key(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                k.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'),
                "{name}: {k}"
            );
            assert!(!k.starts_with('-'), "{name}: {k}");
        }
        assert!(key("日本").unwrap_or_default().starts_with("check-"));
        assert!(key("   ").is_err());
        assert!(key("a\u{7}b").is_err());
        assert_eq!(
            ref_name("x").unwrap_or_default(),
            format!("{PREFIX}{}", key("x").unwrap_or_default())
        );
    }

    fn claim() -> Claim {
        Claim {
            check: "suite::a_test".to_owned(),
            branch: "t0084-x".to_owned(),
            item: Some("0084".to_owned()),
            pr: Some(95),
            seen: "65ce5de0000000000000000000000000000000ab".to_owned(),
            why: "the copy differs".to_owned(),
            gave_up: false,
        }
    }

    #[test]
    fn a_claims_message_reads_back_as_it_was() {
        let c = claim();
        let message = c.message() + "Nonce: 0123456789abcdef\n";
        assert!(message.starts_with("Fix suite-a_test-"), "{message}");
        assert_eq!(Claim::read(&message), Some(c.clone()));
        let bare = Claim {
            item: None,
            pr: None,
            gave_up: true,
            ..c.clone()
        };
        assert_eq!(Claim::read(&bare.message()), Some(bare));
        // A newline in a value never makes another field.
        let sly = Claim {
            why: "x\nBranch: main".to_owned(),
            ..c
        };
        let read = Claim::read(&sly.message());
        assert_eq!(
            read.map(|r| (r.branch, r.why)),
            Some(("t0084-x".to_owned(), "x Branch: main".to_owned()))
        );
        assert_eq!(
            Claim::read("Fix k\n\nCheck: a\nBranch: b\n"),
            None,
            "no seen"
        );
    }

    fn facts(quiet: u64, pr: PrState) -> Facts {
        Facts {
            now: 1_000_000,
            renewed: 1_000_000 - quiet,
            pr,
            tip_landed: false,
            gave_up: false,
        }
    }

    #[test]
    fn a_claim_goes_stale_at_two_hours_without_a_push_or_a_pull_request() {
        let s = |f: &Facts| standing(f).0;
        assert_eq!(s(&facts(STALE_AFTER - 1, PrState::Missing)), Standing::Open);
        assert_eq!(s(&facts(STALE_AFTER, PrState::Missing)), Standing::Stale);
        assert!(
            standing(&facts(STALE_AFTER, PrState::Missing))
                .1
                .contains("2h 00m")
        );
        // An open pull request keeps it open however quiet.
        assert_eq!(s(&facts(STALE_AFTER * 10, PrState::Open)), Standing::Open);
        // One that can't be read too: whether one is open is unknown.
        assert_eq!(
            s(&facts(
                STALE_AFTER * 10,
                PrState::Unknown("offline".to_owned())
            )),
            Standing::Open
        );
        // Closed unmerged: stale at once.
        assert_eq!(s(&facts(0, PrState::Closed)), Standing::Stale);
        // Merged, or its branch on main: landed.
        assert_eq!(s(&facts(0, PrState::Merged)), Standing::Landed);
        let on_main = Facts {
            tip_landed: true,
            ..facts(0, PrState::Open)
        };
        assert_eq!(s(&on_main), Standing::Landed);
        // A give-up is stale whatever else.
        let gave_up = Facts {
            gave_up: true,
            ..facts(0, PrState::Open)
        };
        assert_eq!(
            standing(&gave_up),
            (Standing::Stale, "its owner gave up".to_owned())
        );
        // A renewal in the future (a clock skew) is no age.
        let skewed = Facts {
            renewed: 2_000_000,
            ..facts(0, PrState::Missing)
        };
        assert_eq!(s(&skewed), Standing::Open);
    }

    #[test]
    fn a_pr_answer_is_one_word_on_a_line() {
        assert_eq!(pr_word("MERGED\n"), Some(PrState::Merged));
        assert_eq!(
            pr_word("\nrunning 1 test\nclosed\nok\n"),
            Some(PrState::Closed)
        );
        assert_eq!(pr_word("none"), Some(PrState::Missing));
        assert_eq!(pr_word("Draft\n"), Some(PrState::Open));
        assert_eq!(pr_word("open now"), None);
    }

    #[test]
    fn the_courtesy_line_has_its_shape() {
        let line = courtesy(&claim(), "0084");
        assert_eq!(
            line,
            "[shuyi-fix] 0084 fixing suite::a_test on main since 65ce5de00000 (#95): your push \
             fails it until #95 lands; don't fix or suggest it; fix wait suite::a_test"
        );
    }

    struct Fake(Cell<Duration>);

    impl Clock for Fake {
        fn now(&self) -> Duration {
            self.0.get()
        }
        fn sleep(&self, span: Duration) {
            self.0.set(self.0.get() + span);
        }
    }

    fn held(standing: Standing) -> Seen {
        let c = claim();
        Seen::Held(FixClaim {
            key: key(&c.check).unwrap_or_default(),
            check: c.check,
            branch: c.branch,
            item: c.item,
            pr: c.pr,
            seen: c.seen,
            why: c.why,
            age_secs: 60,
            standing_why: standing.word().to_owned(),
            standing,
        })
    }

    fn waited(seen: Vec<Result<Seen, String>>, timeout: Option<u64>) -> Waited {
        let mut seen = seen.into_iter();
        let clock = Fake(Cell::new(Duration::ZERO));
        let mut warned = 0;
        wait(
            "suite::a_test",
            Duration::from_secs(MIN_INTERVAL),
            timeout.map(Duration::from_secs),
            &clock,
            &mut || seen.next().unwrap_or_else(|| Ok(held(Standing::Open))),
            &mut |_| warned += 1,
        )
    }

    #[test]
    fn the_wait_returns_on_release_landing_and_staleness_each_with_its_next_step() {
        let released = waited(vec![Ok(held(Standing::Open)), Ok(Seen::Nobody)], None);
        assert_eq!((released.code, released.looks), (0, 2));
        assert!(
            released.text.contains("released as landed"),
            "{}",
            released.text
        );
        assert!(
            released
                .text
                .ends_with("`gh pr ready` if your pull request waits as a draft")
        );

        let landed = waited(
            vec![Ok(held(Standing::Open)), Ok(held(Standing::Landed))],
            None,
        );
        assert_eq!(landed.code, 0);
        assert!(
            landed.text.contains("git merge origin/main"),
            "{}",
            landed.text
        );

        let stale = waited(vec![Ok(held(Standing::Stale))], None);
        assert_eq!(stale.code, EXIT_CLAIM_IT);
        assert!(stale.text.contains("next: claim it"), "{}", stale.text);

        // Nobody held it at the first look: there is nothing to wait on.
        let nobody = waited(vec![Ok(Seen::Nobody)], None);
        assert_eq!(nobody.code, EXIT_CLAIM_IT);
        assert!(nobody.text.starts_with("nobody:"), "{}", nobody.text);

        // A failure between two good looks starts the count again.
        let flaky = waited(
            vec![
                Err("x".to_owned()),
                Err("x".to_owned()),
                Ok(held(Standing::Open)),
                Err("x".to_owned()),
                Err("x".to_owned()),
                Err("offline".to_owned()),
            ],
            None,
        );
        assert_eq!((flaky.code, flaky.looks), (1, 6));
        assert!(flaky.text.contains("offline"), "{}", flaky.text);

        let timed = waited(vec![], Some(MIN_INTERVAL * 3));
        assert_eq!((timed.code, timed.looks), (EXIT_TIMEOUT, 4));
    }
}
