//! `shuyi-crew fix` (ticket 0084): one owner per failing check, a claim
//! every later session finds (`shuyi_crew::fix`). `claim` takes it,
//! `who` says who holds it, `release` ends it, `wait` returns when its fix
//! lands or nobody fixes it any more. `announce` prints the claims too
//! ([`claims`]).
//!
//! A pull request's state is read by the project's `land.pr_state` when
//! its `shuyi-crew.ron` names one, else by `gh` when `origin` is on
//! GitHub; a clone with no remote has none. Each claim and release is
//! journaled once its ref is written, as a `fix` event the live runs read
//! (ticket 0168): the lock is taken for that append alone, so no network
//! call runs under it.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use shuyi_crew::fix::{
    self, Claim, Facts, FixClaim, FixWhoV1, NotWritten, PrState, Refs, Seen, Standing,
};
use shuyi_crew::{deadline, git, refs, secret};

use crate::config::Config;
use crate::merged::{CameIn, came_in};
use crate::refusal;
use crate::run::ProjectCommand;
use crate::store::{self, Kind, Store, Writer, open_starts};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew fix claim <check> --seen <sha> --why <text> [--pr <n>]
                                  own the fix of a check that fails on main,
                                  named as CI prints it: a ref every later
                                  session finds. Refused (3) when another
                                  session holds it (wait for it instead), or
                                  when this branch's pull request merged (claim
                                  from a new branch). Run again to renew; a
                                  stale claim is taken over. Its words name
                                  what is broken, never a secret value or a
                                  file's contents
  shuyi-crew fix who [<check>] [--json]
                                  who fixes a check (or `nobody`), or every
                                  claim: its owner, pull request, the main
                                  commit it was seen on, its age, and whether
                                  it is open, stale or landed. Before you
                                  write, suggest or ask for a fix
  shuyi-crew fix release <check> (--landed <sha> | --gave-up)
                                  the owner's end: --landed deletes the claim
                                  once <sha> is on main; --gave-up leaves it
                                  stale, for the next claim to take
  shuyi-crew fix wait <check> [--interval <secs>] [--timeout <secs>]
                                  run in the background: exits 0 when the fix
                                  landed (merge main), 5 when nobody fixes it
                                  any more (claim it), 4 at --timeout, and
                                  prints the next step
";

/// `fix`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// `fix claim`.
    Claim {
        /// The check.
        check: String,
        /// `--seen`: the `main` commit it failed on.
        seen: String,
        /// `--why`.
        why: String,
        /// `--pr`.
        pr: Option<u32>,
    },
    /// `fix who`.
    Who {
        /// The check, or every claim.
        check: Option<String>,
        /// `--json`.
        json: bool,
    },
    /// `fix release`.
    Release {
        /// The check.
        check: String,
        /// `--landed <sha>`, or `None` for `--gave-up`.
        landed: Option<String>,
    },
    /// `fix wait`.
    Wait {
        /// The check.
        check: String,
        /// `--interval`, in seconds.
        interval: u64,
        /// `--timeout`, in seconds.
        timeout: Option<u64>,
    },
}

impl Args {
    /// Refuses a credential in its free text: the check's name and
    /// `--why`, which a ref's commit carries to every clone (ticket 0028).
    pub fn no_credential(&self) -> Result<(), String> {
        let check = match self {
            Self::Claim { check, why, .. } => {
                secret::refuse("--why", why)?;
                check
            }
            Self::Who { check: None, .. } => return Ok(()),
            Self::Who {
                check: Some(check), ..
            }
            | Self::Release { check, .. }
            | Self::Wait { check, .. } => check,
        };
        secret::refuse("<check>", check)
    }
}

/// `words` as `fix`'s arguments: `None` when they are another
/// subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["fix", rest @ ..] = words else {
        return None;
    };
    Some(parse_rest(rest))
}

/// The shape of `fix`'s arguments, for bad usage.
const SHAPE: &str = "`fix` takes `claim <check> --seen <sha> --why <text> [--pr <n>]`, `who \
                     [<check>] [--json]`, `release <check> (--landed <sha> | --gave-up)` or \
                     `wait <check> [--interval <secs>] [--timeout <secs>]`";

/// The flags of one `fix` verb, as given.
#[derive(Default)]
struct Flags {
    seen: Option<String>,
    why: Option<String>,
    pr: Option<u32>,
    json: bool,
    landed: Option<String>,
    gave_up: bool,
    interval: Option<u64>,
    timeout: Option<u64>,
}

/// `flags`, those `verb` takes.
fn flags_of(verb: &str, flags: &[&str]) -> Result<Flags, String> {
    let mut read = Flags::default();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let mut value = || {
            flags
                .next()
                .map(|v| (*v).to_owned())
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        let seconds = |v: String| {
            v.parse::<u64>()
                .map_err(|_| format!("`{flag}` takes a number of seconds, not `{v}`"))
        };
        match (verb, *flag) {
            ("claim", "--seen") => read.seen = Some(value()?),
            ("claim", "--why") => read.why = Some(value()?),
            ("claim", "--pr") => {
                let v = value()?;
                read.pr = Some(
                    v.trim_start_matches('#')
                        .parse::<u32>()
                        .map_err(|_| format!("`--pr` takes a pull request's number, not `{v}`"))?,
                );
            }
            ("who", "--json") => read.json = true,
            ("release", "--landed") => read.landed = Some(value()?),
            ("release", "--gave-up") => read.gave_up = true,
            ("wait", "--interval") => read.interval = Some(seconds(value()?)?),
            ("wait", "--timeout") => read.timeout = Some(seconds(value()?)?),
            (_, other) => return Err(format!("`fix {verb}` doesn't take `{other}`: {SHAPE}")),
        }
    }
    Ok(read)
}

fn parse_rest(rest: &[&str]) -> Result<Args, String> {
    let (verb, rest) = rest.split_first().ok_or_else(|| SHAPE.to_owned())?;
    let (check, flags) = match rest.split_first() {
        Some((check, flags)) if !check.starts_with('-') => (Some((*check).to_owned()), flags),
        _ => (None, rest),
    };
    if let Some(check) = &check {
        fix::key(check)?;
    }
    let flags = flags_of(verb, flags)?;
    if *verb == "who" {
        return Ok(Args::Who {
            check,
            json: flags.json,
        });
    }
    if !matches!(*verb, "claim" | "release" | "wait") {
        return Err(SHAPE.to_owned());
    }
    let check = check.ok_or_else(|| format!("`fix {verb}` needs a check: {SHAPE}"))?;
    match *verb {
        "claim" => {
            let (Some(seen), Some(why)) = (flags.seen, flags.why) else {
                return Err(
                    "`fix claim` needs `--seen <the main commit it fails on>` and `--why <text>`"
                        .to_owned(),
                );
            };
            if why.trim().is_empty() {
                return Err("`--why` says why: what fails, in a few words".to_owned());
            }
            Ok(Args::Claim {
                check,
                seen,
                why,
                pr: flags.pr,
            })
        }
        "release" => match (flags.landed, flags.gave_up) {
            (Some(sha), false) => Ok(Args::Release {
                check,
                landed: Some(sha),
            }),
            (None, true) => Ok(Args::Release {
                check,
                landed: None,
            }),
            _ => Err("`fix release` takes one of `--landed <sha>` or `--gave-up`".to_owned()),
        },
        _ => {
            let interval = flags.interval.unwrap_or(fix::DEFAULT_INTERVAL);
            if interval < fix::MIN_INTERVAL {
                return Err(format!(
                    "--interval {interval} is below {} s: one look every {} s at most",
                    fix::MIN_INTERVAL,
                    fix::MIN_INTERVAL
                ));
            }
            Ok(Args::Wait {
                check,
                interval,
                timeout: flags.timeout,
            })
        }
    }
}

/// Runs `fix` in `root`, its project's `config`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let ctx = Ctx::new(root, config)?;
    match args {
        Args::Claim {
            check,
            seen,
            why,
            pr,
        } => ctx.claim(check, seen, why, *pr),
        Args::Who { check, json } => ctx.who(check.as_deref(), *json),
        Args::Release { check, landed } => ctx.release(check, landed.as_deref()),
        Args::Wait {
            check,
            interval,
            timeout,
        } => ctx.wait(check, *interval, *timeout),
    }
}

/// The open claims of the clone at `root`, for `announce`: each with where
/// it stands. Fetches `main` first.
pub fn claims(root: &Path, config: &Config) -> Result<Vec<FixClaim>, String> {
    let ctx = Ctx::new(root, config)?;
    ctx.fetch_main()?;
    ctx.all()
}

/// Of the `fix` events `claims`, the ids of those whose claim still stands,
/// as `fix who` reads it: the check's ref is that owner's, neither stale nor
/// landed (ticket 0168). Fetches `main` once.
pub fn standing(
    root: &Path,
    config: &Config,
    claims: &[&store::Event],
) -> Result<BTreeSet<String>, String> {
    let ctx = Ctx::new(root, config)?;
    ctx.fetch_main()?;
    let mut stand = BTreeSet::new();
    for event in claims {
        let Kind::Fix { check, owner, .. } = &event.kind else {
            continue;
        };
        let Some(commit) = ctx.refs.get(&fix::ref_name(check)?)? else {
            continue;
        };
        if ctx.view(&commit).is_some_and(|(claim, shown)| {
            claim.branch == *owner && matches!(shown.standing, Standing::Open)
        }) {
            stand.insert(event.id.clone());
        }
    }
    Ok(stand)
}

/// What every `fix` call reads with.
struct Ctx<'a> {
    root: &'a Path,
    refs: Refs,
    main: String,
    pr_state: Option<String>,
}

impl<'a> Ctx<'a> {
    fn new(root: &'a Path, config: &Config) -> Result<Self, String> {
        Ok(Self {
            root,
            refs: Refs::new(root)?,
            main: config.land.main.clone(),
            pr_state: config.land.pr_state.clone(),
        })
    }

    /// `main` as this clone reads it: `origin`'s, or the local branch with
    /// no remote.
    fn main_rev(&self) -> String {
        if self.refs.remote {
            format!("refs/remotes/{}/{}", refs::REMOTE, self.main)
        } else {
            format!("refs/heads/{}", self.main)
        }
    }

    fn main_name(&self) -> String {
        if self.refs.remote {
            format!("{}/{}", refs::REMOTE, self.main)
        } else {
            self.main.clone()
        }
    }

    fn fetch_main(&self) -> Result<(), String> {
        if self.refs.remote {
            git::fetch_main(self.root, refs::REMOTE, &self.main)?;
        }
        Ok(())
    }

    /// The full id of the commit `rev`, when this clone has it.
    fn commit(&self, rev: &str) -> Option<String> {
        git::text(
            self.root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{rev}^{{commit}}"),
            ],
        )
        .ok()
        .filter(|s| !s.is_empty())
    }

    /// Whether `a` is an ancestor of `b` (or is `b`); false when either
    /// can't be read.
    fn is_ancestor(&self, a: &str, b: &str) -> bool {
        git::run(self.root, &["merge-base", "--is-ancestor", a, b])
            .is_ok_and(|out| out.status.success())
    }

    /// The tip of the owner's branch `branch` and its commit's time: from
    /// `origin` (fetched), or the local branch with no remote.
    fn tip(&self, branch: &str) -> Option<(String, u64)> {
        let name = format!("refs/heads/{branch}");
        let sha = if self.refs.remote {
            let sha = refs::listed(self.root, &name).ok()??;
            refs::fetch_commits(self.root, &[name]).ok()?;
            sha
        } else {
            self.commit(&name)?
        };
        let time = git::text(self.root, &["log", "-1", "--format=%ct", &sha])
            .ok()?
            .parse()
            .ok()?;
        Some((sha, time))
    }

    /// Where the pull request of `branch` stands, one that merged before
    /// `since` left out: `tip` is the branch's tip, and `from` the commit its
    /// run started at, when known.
    fn pr_since(&self, branch: &str, since: u64, tip: Option<&str>, from: Option<&str>) -> PrState {
        match self.pr(branch, Some(since)) {
            // `gh`'s answer is dated already.
            PrState::Merged if self.pr_state.is_some() && self.merged_before(since, tip, from) => {
                PrState::Missing
            }
            state => state,
        }
    }

    /// Where the pull request of `branch` stands. `gh` leaves out one that
    /// merged before `since`; `land.pr_state` gives no time.
    fn pr(&self, branch: &str, since: Option<u64>) -> PrState {
        if let Some(line) = &self.pr_state {
            if !plain_branch(branch) {
                return PrState::Unknown(format!(
                    "`{branch}` isn't a plain branch name, so `land.pr_state` isn't run"
                ));
            }
            let command = ProjectCommand::new("land.pr_state", line, &[("{branch}", branch)]);
            return match command.output(self.root) {
                Ok(out) => fix::pr_word(&out).unwrap_or_else(|| {
                    PrState::Unknown(format!(
                        "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                        command.name(),
                        out.trim()
                    ))
                }),
                Err(e) => PrState::Unknown(e),
            };
        }
        if !self.refs.remote {
            return PrState::Missing;
        }
        let on_github = git::text(self.root, &["remote", "get-url", refs::REMOTE])
            .is_ok_and(|url| url.contains("github.com"));
        if !on_github {
            return PrState::Unknown(
                "no `land.pr_state` in shuyi-crew.ron, and origin isn't on GitHub".to_owned(),
            );
        }
        gh_pr(self.root, branch, since)
    }

    /// The claim `name` points at, `commit`, as `who` shows it: `None` when
    /// its commit holds no claim.
    fn view(&self, commit: &str) -> Option<(Claim, FixClaim)> {
        let (claim, claimed) = self.refs.read(commit)?;
        let tip = self.tip(&claim.branch);
        let renewed = tip.as_ref().map_or(claimed, |(_, t)| claimed.max(*t));
        let main = self.main_rev();
        // A branch whose pull request merged took no claim, so a merge from
        // before the claim is an earlier one's (ticket 0215).
        let tip_landed = tip.as_ref().is_some_and(|(sha, _)| {
            self.is_ancestor(sha, &main)
                && !self.is_ancestor(sha, &claim.seen)
                && !came_in(self.root, sha, &main).before(claimed)
        });
        let sha = tip.as_ref().map(|(sha, _)| sha.as_str());
        let from = self.start(&claim.branch).and_then(|start| start.head);
        let now = now();
        let (standing, standing_why) = fix::standing(&Facts {
            now,
            renewed,
            pr: self.pr_since(&claim.branch, claimed, sha, from.as_deref()),
            tip_landed,
            gave_up: claim.gave_up,
        });
        let shown = FixClaim {
            key: fix::key(&claim.check).unwrap_or_default(),
            check: claim.check.clone(),
            branch: claim.branch.clone(),
            item: claim.item.clone(),
            pr: claim.pr,
            seen: claim.seen.clone(),
            why: claim.why.clone(),
            age_secs: now.saturating_sub(renewed),
            standing,
            standing_why,
        };
        Some((claim, shown))
    }

    /// Every claim, each with where it stands; one whose commit holds no
    /// claim is left out with a warning.
    fn all(&self) -> Result<Vec<FixClaim>, String> {
        let mut shown = Vec::new();
        for (name, commit) in self.refs.list()? {
            match self.view(&commit) {
                Some((_, claim)) => shown.push(claim),
                None => eprintln!(
                    "shuyi-crew: warning: {name} points at {commit}, which holds no claim"
                ),
            }
        }
        shown.sort_by(|a, b| a.check.cmp(&b.check));
        Ok(shown)
    }

    /// The journal's open start on `branch`, read only.
    fn start(&self, branch: &str) -> Option<store::Event> {
        let dir = git::common_dir(self.root).ok()?.join(store::DIR);
        if !dir.is_dir() {
            return None;
        }
        let events = Store::at(dir).ok()?.events().ok()?;
        open_starts(&events)
            .into_iter()
            .find(|start| start.branch.as_deref() == Some(branch))
            .cloned()
    }

    /// Whether the merge that `land.pr_state` says of a branch is one from
    /// before `since` (ticket 0215): a merge brought its tip `tip`, or, with
    /// work past it, the commit `from` its run started at or the last it
    /// shares with `main`, into `main` before then.
    fn merged_before(&self, since: u64, tip: Option<&str>, from: Option<&str>) -> bool {
        let main = self.main_rev();
        match tip.map(|tip| came_in(self.root, tip, &main)) {
            Some(came @ CameIn::Merged(_)) => return came.before(since),
            Some(CameIn::OwnLine | CameIn::Not) | None => {}
        }
        let shared = tip.and_then(|tip| git::text(self.root, &["merge-base", tip, &main]).ok());
        [from, shared.as_deref()]
            .into_iter()
            .flatten()
            .any(|commit| came_in(self.root, commit, &main).before(since))
    }

    /// Journals that `owner` took `check` or let it go (`state`), for the
    /// runs' inboxes (ticket 0168). Its ref is written by now and is the
    /// truth, so a journal that can't be written is a warning.
    fn tell(&self, check: &str, owner: &str, state: &str) {
        let write = || -> Result<(), String> {
            let kind = Kind::Fix {
                key: fix::key(check)?,
                check: check.to_owned(),
                owner: owner.to_owned(),
                state: state.to_owned(),
            };
            let store = Store::open(self.root)?;
            store.lock()?.append(kind, &Writer::here(self.root))?;
            Ok(())
        };
        if let Err(e) = write() {
            eprintln!("shuyi-crew: warning: the other runs aren't told of {check}: {e}");
        }
    }

    fn claim(
        &self,
        check: &str,
        seen: &str,
        why: &str,
        pr: Option<u32>,
    ) -> Result<ExitCode, String> {
        let check = fix::normalised(check);
        let name = fix::ref_name(&check)?;
        let branch = git::branch(self.root)?;
        self.fetch_main()?;
        let seen = self.commit(seen).ok_or_else(|| {
            format!(
                "`--seen {seen}`: no such commit here; name the {} commit the check fails on",
                self.main_name()
            )
        })?;
        // A ticket worked on the branch that first carried it: that one's
        // merge, before the run started, isn't its own (ticket 0215).
        let start = self.start(&branch);
        let state = match &start {
            Some(start) => {
                let tip = self.commit(&format!("refs/heads/{branch}"));
                self.pr_since(&branch, start.at, tip.as_deref(), start.head.as_deref())
            }
            None => self.pr(&branch, None),
        };
        match state {
            PrState::Merged => {
                return Err(refusal::text(&format!(
                    "{branch}'s pull request merged: a landed branch takes no new work\n\
                     claim it from a new branch: its own ticket, from {}",
                    self.main_name()
                )));
            }
            PrState::Unknown(why) => eprintln!(
                "shuyi-crew: warning: whether {branch}'s pull request merged can't be read \
                 ({why}); a landed branch takes no new work"
            ),
            _ => {}
        }
        let mine = Claim {
            check: check.clone(),
            branch: branch.clone(),
            item: start.as_ref().and_then(store::start_item).cloned(),
            pr,
            seen,
            why: why.to_owned(),
            gave_up: false,
        };
        let commit = self.refs.commit(&mine)?;
        let Some(old) = self.refs.get(&name)? else {
            return match self.refs.create(&name, &commit) {
                Ok(()) => {
                    println!("claimed {check} for {}: {name}", mine.owner());
                    self.tell(&check, &branch, "claimed");
                    println!("{}", after_claim(&mine));
                    Ok(ExitCode::SUCCESS)
                }
                Err(NotWritten::Lost) => Err(self.taken(&check, &name)),
                Err(NotWritten::Refused(why)) => Err(format!("{name} was not created: {why}")),
            };
        };
        let (verb, from) = match self.view(&old) {
            Some((theirs, _)) if theirs.branch == branch => ("renewed", None),
            Some((theirs, shown)) => match shown.standing {
                Standing::Open => return Err(self.taken(&check, &name)),
                Standing::Stale | Standing::Landed => (
                    "took over",
                    Some(format!(
                        "{} ({}: {})",
                        theirs.owner(),
                        shown.standing.word(),
                        shown.standing_why
                    )),
                ),
            },
            None => ("took over", Some(format!("{old}, which holds no claim"))),
        };
        match self.refs.replace(&name, &old, &commit) {
            Ok(()) => {
                match from {
                    Some(from) => {
                        println!("{verb} {check} from {from} for {}: {name}", mine.owner());
                    }
                    None => println!("{verb} {check} for {}: {name}", mine.owner()),
                }
                self.tell(&check, &branch, "claimed");
                println!("{}", after_claim(&mine));
                Ok(ExitCode::SUCCESS)
            }
            Err(NotWritten::Lost) => Err(self.taken(&check, &name)),
            Err(NotWritten::Refused(why)) => Err(why),
        }
    }

    /// The refusal of a claim another session holds: its owner, read now.
    fn taken(&self, check: &str, name: &str) -> String {
        let holder = self
            .refs
            .get(name)
            .ok()
            .flatten()
            .and_then(|commit| self.view(&commit));
        let (owner, waits) = match &holder {
            Some((claim, shown)) => (
                format!(
                    "{} fixes it since {}, seen on {} ({})",
                    claim.owner(),
                    fix::age(shown.age_secs),
                    fix::short(&claim.seen),
                    shown.standing_why
                ),
                claim
                    .pr
                    .map_or_else(|| "its pull request".to_owned(), |n| format!("#{n}")),
            ),
            None => (
                "another session holds it".to_owned(),
                "its pull request".to_owned(),
            ),
        };
        refusal::text(&format!(
            "{check} is taken: {owner}\nwait for it: `shuyi-crew fix wait {check:?}` in the \
             background, your pull request a draft with `Waits on: {waits} (fixes: {check})`"
        ))
    }

    fn who(&self, check: Option<&str>, json: bool) -> Result<ExitCode, String> {
        self.fetch_main()?;
        let check = check.map(fix::normalised);
        let mut claims = self.all()?;
        if let Some(check) = &check {
            let key = fix::key(check)?;
            claims.retain(|c| c.key == key);
        }
        if json {
            let answer = FixWhoV1 {
                schema: fix::SCHEMA.to_owned(),
                check: check.clone(),
                claims,
            };
            let text = serde_json::to_string_pretty(&answer).map_err(|e| e.to_string())?;
            println!("{text}");
        } else if claims.is_empty() {
            match &check {
                Some(check) => println!("nobody: no session claims {check}"),
                None => println!("nobody: no claims"),
            }
        } else {
            for claim in &claims {
                println!("{}", claim.line());
            }
        }
        Ok(ExitCode::SUCCESS)
    }

    fn release(&self, check: &str, landed: Option<&str>) -> Result<ExitCode, String> {
        let check = fix::normalised(check);
        let name = fix::ref_name(&check)?;
        let branch = git::branch(self.root)?;
        let Some(old) = self.refs.get(&name)? else {
            return Err(refusal::text(&format!(
                "no session claims {check}\nnothing to release"
            )));
        };
        let Some((claim, _)) = self.refs.read(&old) else {
            return Err(format!("{name} points at {old}, which holds no claim"));
        };
        if claim.branch != branch {
            return Err(refusal::text(&format!(
                "{check} is {}'s claim, not this branch's ({branch})\nonly its owner releases \
                 it; a stale one is taken over by `shuyi-crew fix claim`",
                claim.owner()
            )));
        }
        let Some(sha) = landed else {
            let given_up = Claim {
                gave_up: true,
                ..claim
            };
            let commit = self.refs.commit(&given_up)?;
            return match self.refs.replace(&name, &old, &commit) {
                Ok(()) => {
                    println!(
                        "gave up {check}: `fix who` and `fix wait` say it is stale, and the \
                         next `fix claim` takes it"
                    );
                    self.tell(&check, &branch, "gave-up");
                    Ok(ExitCode::SUCCESS)
                }
                Err(NotWritten::Lost) => Err(self.taken(&check, &name)),
                Err(NotWritten::Refused(why)) => Err(why),
            };
        };
        self.fetch_main()?;
        let main = self.main_rev();
        let landed = self
            .commit(sha)
            .filter(|commit| self.is_ancestor(commit, &main));
        let Some(landed) = landed else {
            return Err(refusal::text(&format!(
                "{sha} is not on {}\nrelease once the fix lands: `shuyi-crew fix release {check:?} \
                 --landed <its merge commit>`",
                self.main_name()
            )));
        };
        match self.refs.delete(&name, &old) {
            Ok(()) => {
                println!(
                    "released {check}: landed {}; `fix wait` returns 0 for its waiters",
                    fix::short(&landed)
                );
                self.tell(&check, &branch, "released");
                Ok(ExitCode::SUCCESS)
            }
            Err(NotWritten::Lost) => Err(self.taken(&check, &name)),
            Err(NotWritten::Refused(why)) => Err(why),
        }
    }

    fn wait(&self, check: &str, interval: u64, timeout: Option<u64>) -> Result<ExitCode, String> {
        let check = fix::normalised(check);
        let name = fix::ref_name(&check)?;
        let clock = fix::RealClock::default();
        let mut look = || -> Result<Seen, String> {
            self.fetch_main()?;
            match self.refs.get(&name)? {
                None => Ok(Seen::Nobody),
                Some(commit) => self
                    .view(&commit)
                    .map(|(_, shown)| Seen::Held(shown))
                    .ok_or_else(|| format!("{name} points at {commit}, which holds no claim")),
            }
        };
        let waited = fix::wait(
            &check,
            Duration::from_secs(interval),
            timeout.map(Duration::from_secs),
            &clock,
            &mut look,
            &mut |why| eprintln!("shuyi-crew: warning: {why}"),
        );
        println!("{}", waited.text);
        Ok(ExitCode::from(waited.code))
    }
}

/// What a claim's owner does next.
fn after_claim(mine: &Claim) -> String {
    let item = mine.item.as_deref().unwrap_or("<your item>");
    format!(
        "next: answer each [shuyi-intent] while it is open, `{}`; once the fix lands, \
         `shuyi-crew fix release {:?} --landed <its merge commit>`",
        fix::courtesy(mine, item),
        mine.check
    )
}

/// The time now, in seconds since the epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether `branch` is a plain branch name a shell reads as one word: not
/// empty, not starting with `-`, not all digits, and only letters, digits,
/// `.`, `_`, `-` and `/`.
pub(crate) fn plain_branch(branch: &str) -> bool {
    !branch.is_empty()
        && !branch.starts_with('-')
        && !branch.chars().all(|c| c.is_ascii_digit())
        && branch
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

/// The pull requests of `branch` on GitHub, by `gh`, those that merged
/// before `since` left out: merged when one merged, open when one is, closed when all closed, missing when none.
fn gh_pr(root: &Path, branch: &str, since: Option<u64>) -> PrState {
    let name = "`gh pr list`";
    let mut command = Command::new("gh");
    command
        .args([
            "pr",
            "list",
            "--head",
            branch,
            "--state",
            "all",
            "--limit",
            "50",
            "--json",
            "state,mergedAt",
        ])
        .current_dir(root)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null());
    let out = match deadline::output(&mut command, deadline::get().network_git, name) {
        Ok(out) => out,
        Err(e) => return PrState::Unknown(e),
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().map(str::trim).find(|l| !l.is_empty());
        return PrState::Unknown(format!(
            "{name} failed: {}",
            line.unwrap_or("no reason given")
        ));
    }
    gh_states(&String::from_utf8_lossy(&out.stdout), since)
        .unwrap_or_else(|e| PrState::Unknown(format!("{name} {e}")))
}

/// `gh pr list --json state,mergedAt`'s answer read, those that merged
/// before `since` left out.
fn gh_states(text: &str, since: Option<u64>) -> Result<PrState, String> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("answered no JSON: {e}"))?;
    let states: Vec<String> = value
        .as_array()
        .ok_or("answered no list")?
        .iter()
        .filter(|pr| {
            let merged = pr.get("mergedAt").and_then(crate::merged::seconds);
            merged.zip(since).is_none_or(|(at, since)| at >= since)
        })
        .filter_map(|pr| pr.get("state").and_then(serde_json::Value::as_str))
        .map(str::to_ascii_uppercase)
        .collect();
    Ok(if states.iter().any(|s| s == "MERGED") {
        PrState::Merged
    } else if states.iter().any(|s| s == "OPEN") {
        PrState::Open
    } else if states.is_empty() {
        PrState::Missing
    } else {
        PrState::Closed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| Err("not fix's".to_owned()))
    }

    #[test]
    fn each_form_parses_and_a_bad_one_says_the_shape() {
        assert_eq!(
            parsed(&[
                "fix", "claim", "a::b", "--seen", "abc", "--why", "w", "--pr", "#9"
            ]),
            Ok(Args::Claim {
                check: "a::b".to_owned(),
                seen: "abc".to_owned(),
                why: "w".to_owned(),
                pr: Some(9),
            })
        );
        assert_eq!(
            parsed(&["fix", "who", "--json"]),
            Ok(Args::Who {
                check: None,
                json: true
            })
        );
        assert!(matches!(
            parsed(&["fix", "release", "a", "--landed", "s"]),
            Ok(Args::Release {
                landed: Some(_),
                ..
            })
        ));
        assert!(matches!(
            parsed(&["fix", "release", "a", "--gave-up"]),
            Ok(Args::Release { landed: None, .. })
        ));
        assert!(parsed(&["fix", "release", "a"]).is_err());
        assert!(parsed(&["fix", "release", "a", "--gave-up", "--landed", "s"]).is_err());
        assert!(
            parsed(&["fix", "claim", "a", "--seen", "s"]).is_err(),
            "no --why"
        );
        assert!(parsed(&["fix", "wait", "a", "--interval", "5"]).is_err());
        assert!(
            parsed(&["fix", "wait", "--timeout", "5"]).is_err(),
            "no check"
        );
        assert!(parsed(&["fix", "who", "a", "--landed", "s"]).is_err());
        assert!(parsed(&["fix", "fly"]).is_err());
        assert!(parse(&["fixes"]).is_none());
    }

    #[test]
    fn a_credential_in_the_why_or_the_check_is_refused() {
        let token = format!("{}{}", "gh", "p_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let claim = |check: &str, why: &str| Args::Claim {
            check: check.to_owned(),
            seen: "s".to_owned(),
            why: why.to_owned(),
            pr: None,
        };
        assert!(claim("a", &token).no_credential().is_err());
        assert!(claim(&token, "w").no_credential().is_err());
        assert!(claim("a", "w").no_credential().is_ok());
    }

    #[test]
    fn gh_states_read_merged_first_then_open() {
        let s = |t: &str| gh_states(t, None).unwrap_or_else(PrState::Unknown);
        assert_eq!(
            s(r#"[{"state":"CLOSED"},{"state":"MERGED"}]"#),
            PrState::Merged
        );
        assert_eq!(s(r#"[{"state":"CLOSED"},{"state":"OPEN"}]"#), PrState::Open);
        assert_eq!(s(r#"[{"state":"CLOSED"}]"#), PrState::Closed);
        assert_eq!(s("[]"), PrState::Missing);
        assert!(matches!(s("nope"), PrState::Unknown(_)));
        // Ticket 0215: a merge before the run started isn't its own.
        let since = |t: &str| gh_states(t, Some(1_798_084_213)).unwrap_or_else(PrState::Unknown);
        let old = r#"{"state":"MERGED","mergedAt":"2026-12-24T03:50:12Z"}"#;
        let own = r#"{"state":"MERGED","mergedAt":"2026-12-24T03:50:13Z"}"#;
        assert_eq!(since(&format!("[{old}]")), PrState::Missing);
        assert_eq!(
            since(&format!(r#"[{old},{{"state":"OPEN","mergedAt":null}}]"#)),
            PrState::Open
        );
        assert_eq!(since(&format!("[{old},{own}]")), PrState::Merged);
        assert_eq!(s(&format!("[{old}]")), PrState::Merged);
        assert!(plain_branch("t0084-a/b.c_d"));
        assert!(!plain_branch("-x") && !plain_branch("123") && !plain_branch("a b"));
    }
}
