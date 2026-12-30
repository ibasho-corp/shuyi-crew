//! Shuyi Crew's own ear on GitHub (ticket 0255): one `gh event listen` beside
//! each open pull request of the course, kept by the course's one watcher.
//!
//! A listener's line means only "look now", whatever it says: an event may
//! come twice, late or out of order, and one made while the stream is
//! detached never comes. So the state is read from the host after each
//! line, and each time a listener says that it attached: as it starts, after
//! its own reconnect and after every restart.
//!
//! What can't be heard is read every [`POLL`] instead, and [`Listen::news`]
//! says so, once for each reason ([`Why`]): the journal keeps what was said,
//! so the next watcher doesn't say it again.
//!
//! A listener ends with its watcher, however that ends ([`Kept`]), and by
//! itself after [`LASTS`]. The subscription GitHub keeps for it lives a day,
//! and an account may have only so many, which other sessions share: the ones
//! this clone's listeners made, and no other, are deleted once their pull
//! request has ended ([`Listen::tidy`]).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead as _, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use shuyi_crew::{deadline, process};

use crate::prose::short;
use crate::store::{Event, Kind, Store};
use crate::{github, others};

/// Between two reads of what isn't heard live.
const POLL: Duration = Duration::from_secs(15);

/// After which what failed is tried again.
const RETRY: Duration = Duration::from_secs(600);

/// [`RETRY`], or the seconds a test puts in its place.
fn retry() -> Duration {
    std::env::var("SHUYI_CREW_LISTEN_RETRY")
        .ok()
        .and_then(|secs| secs.parse().ok())
        .map_or(RETRY, Duration::from_secs)
}

/// The waits before a listener that failed is started again: the third of a
/// row is said, and from the fourth on it is [`RETRY`].
const AGAIN: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
];

/// The failures in a row after which a pull request is read instead.
const FAILURES: usize = 3;

/// How long a listener has been attached before its failures are forgotten.
const STEADY: Duration = Duration::from_secs(30);

/// How long one may take to attach.
const ATTACH: Duration = Duration::from_secs(60);

/// The most listeners at once: each holds 60 to 70 MB, and the account's
/// subscriptions are shared with other clones and sessions.
const MOST: usize = 32;

/// How long a listener listens before it ends by itself, in `gh`'s words.
const LASTS: &str = "30m";

/// `gh`'s exit code once that time is over.
const TIMED_OUT: i32 = 8;

/// `gh`'s exit code when it isn't signed in.
const SIGN_IN: i32 = 4;

/// How long a subscription lives, in seconds.
const A_DAY: u64 = 86_400;

/// The most subscriptions read; a list this long may be cut.
const LISTED: usize = 200;

/// The first `gh` that has `event listen`.
const LISTENS: Version = (2, 105, 0);

/// The first that hears a comment.
const COMMENTS: Version = (2, 108, 0);

type Version = (u32, u32, u32);

/// The events heard: merged, closed or a draft no more; a push; a conflict;
/// a check suite that ended. In one order, so `gh` finds the subscription
/// of the listener before.
const EVENTS: [&str; 4] = [
    "com.github.pull_request.state.changed.v1",
    "com.github.pull_request.head.changed.v1",
    "com.github.pull_request.merge_conflict.v1",
    "com.github.pull_request.check_suite.status.changed.v1",
];

/// Heard too where the project's own `land.pr_ready` may hang on them.
const REVIEW: &str = "com.github.pull_request.review.submitted.v1";
const COMMENT: &str = "com.github.pull_request.comment.created.v1";

/// An open pull request to listen for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// Its number.
    pub number: u64,
    /// Its URL.
    pub url: String,
    /// Its head's branch, as the host names it.
    pub branch: String,
}

/// Why a pull request is read every [`POLL`], and not heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// `gh` can't be started.
    NoGh,
    /// `gh` isn't signed in.
    SignedOut,
    /// `gh` has no `event listen`: its version, when known.
    Old(String),
    /// GitHub hasn't enabled the preview for the account.
    NotEnabled,
    /// The account has as many subscriptions as it may.
    Limit,
    /// This watcher has as many listeners as it keeps.
    TooMany,
    /// The stream failed again and again: how.
    Stream(String),
}

impl Why {
    /// Its word in the journal and in the record.
    pub const fn key(&self) -> &'static str {
        match self {
            Self::NoGh => "no-gh",
            Self::SignedOut => "signed-out",
            Self::Old(_) => "too-old",
            Self::NotEnabled => "not-enabled",
            Self::Limit => "limit",
            Self::TooMany => "too-many",
            Self::Stream(_) => "stream",
        }
    }

    /// Whether GitHub can't be asked at all, so only git is left.
    const fn by_git(&self) -> bool {
        matches!(self, Self::NoGh | Self::SignedOut)
    }

    /// Whether it holds for every pull request of the account.
    const fn for_all(&self) -> bool {
        matches!(
            self,
            Self::NoGh | Self::SignedOut | Self::Old(_) | Self::NotEnabled
        )
    }

    /// The one line said of it; `prs` names the pull requests, where it
    /// isn't every one.
    fn line(&self, prs: &str) -> String {
        const BY_GIT: &str = "`origin` is read with git every 15 s instead, which sees a merge \
                              commit, but no squash, close, conflict or check.";
        const NOT_LIVE: &str = "Pull requests aren't watched live";
        const READ: &str = "read every 15 s instead";
        match self {
            Self::NoGh => format!(
                "{NOT_LIVE}: `gh` can't be started here. {BY_GIT} Installing GitHub's `gh` \
                 brings it back."
            ),
            Self::SignedOut => format!(
                "{NOT_LIVE}: `gh` isn't signed in to github.com. {BY_GIT} `gh auth login` brings \
                 it back."
            ),
            Self::Old(version) => {
                let version = if version.is_empty() {
                    String::new()
                } else {
                    format!(" {version}")
                };
                format!(
                    "{NOT_LIVE}, but {READ}: this `gh`{version} is too old to listen. Updating \
                     `gh` to 2.105.0 or later brings it back."
                )
            }
            Self::NotEnabled => format!(
                "{NOT_LIVE}, but {READ}: GitHub hasn't enabled its live events for this account."
            ),
            Self::Limit => format!(
                "Not watched live, but {READ}: {prs}. This GitHub account has as many live \
                 subscriptions as it may."
            ),
            Self::TooMany => format!(
                "Not watched live, but {READ}: {prs}. One watcher listens to {MOST} pull \
                 requests at most."
            ),
            Self::Stream(how) => format!(
                "Not watched live, but {READ}: {prs}. GitHub's live stream failed {FAILURES} \
                 times in a row: {how}."
            ),
        }
    }
}

/// What a listener that ended said was wrong, by its exit `code` and its
/// `words` on standard error.
fn fault(code: Option<i32>, words: &str, version: &str) -> Why {
    let low = words.to_lowercase();
    let has = |word: &str| low.contains(word);
    if has("unknown command") || has("unknown flag") {
        return Why::Old(version.to_owned());
    }
    if has("subscription limit") || (has("http 422") && has("limit exceeded")) {
        return Why::Limit;
    }
    if code == Some(SIGN_IN) || has("gh auth login") || has("http 401") {
        return Why::SignedOut;
    }
    if has("not enabled") || (has("http 403") && !has("rate limit")) {
        return Why::NotEnabled;
    }
    let last = words.lines().map(str::trim).rfind(|l| !l.is_empty());
    let how = last.unwrap_or("it ended without a word");
    Why::Stream(short(how.trim_end_matches('.'), 150))
}

/// The version `gh --version` prints.
fn version_of(text: &str) -> Option<Version> {
    let word = text.trim().strip_prefix("gh version ")?;
    let word = word.split_whitespace().next()?;
    let mut parts = word.split(['.', '-']).map(|p| p.parse().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

// ---- One listener ----------------------------------------------------------

/// What `sh` runs in place of a listener where the system has no job: the
/// listener itself, and beside it a line that ends it once the watcher's end
/// of the pipe closes, however the watcher ended. A line on that pipe says
/// that the listener ended by itself, and its id may be another's by now.
#[cfg(not(windows))]
const LEASH: &str = "exec 3<&0 </dev/null\n\
                     (exec >/dev/null 2>&1; read -r _ <&3 || kill $$) &\n\
                     exec 3<&-\n\
                     exec \"$0\" \"$@\"\n";

/// A process that ends with this one, whatever ends this one, and with all
/// that it started: on Windows by a job of its own, which the system closes,
/// elsewhere by [`LEASH`].
#[derive(Debug)]
struct Kept {
    child: Child,
    #[cfg(windows)]
    job: Option<win32job::Job>,
    #[cfg(not(windows))]
    leash: Option<std::process::ChildStdin>,
}

impl Kept {
    /// Starts `gh` with `args` in `root`, its output piped to us.
    fn start(root: &Path, args: &[&str]) -> std::io::Result<Self> {
        let mut command = Self::command();
        command
            .args(args)
            .current_dir(root)
            .env("GH_PROMPT_DISABLED", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Self::spawn(command)
    }

    #[cfg(windows)]
    fn command() -> Command {
        let mut gh = process::command(others::gh_program());
        gh.stdin(Stdio::null());
        gh
    }

    #[cfg(windows)]
    fn spawn(mut command: Command) -> std::io::Result<Self> {
        use std::os::windows::io::AsRawHandle as _;
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&limits).ok();
        let child = command.spawn()?;
        let job = job.filter(|job| job.assign_process(child.as_raw_handle() as isize).is_ok());
        Ok(Self { child, job })
    }

    #[cfg(not(windows))]
    fn command() -> Command {
        let mut sh = process::command("sh");
        sh.args(["-c", LEASH]).arg(others::gh_program());
        sh.stdin(Stdio::piped());
        sh
    }

    #[cfg(not(windows))]
    fn spawn(mut command: Command) -> std::io::Result<Self> {
        let mut child = command.spawn()?;
        let leash = child.stdin.take();
        Ok(Self { child, leash })
    }

    /// How it ended, once it has.
    fn ended(&mut self) -> Option<ExitStatus> {
        let status = self.child.try_wait().ok()??;
        #[cfg(not(windows))]
        if let Some(mut leash) = self.leash.take() {
            use std::io::Write as _;
            let _ = leash.write_all(b"\n");
        }
        Some(status)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if self.ended().is_some() {
            return;
        }
        // What it started goes with its job, or with its leash.
        #[cfg(windows)]
        drop(self.job.take());
        #[cfg(not(windows))]
        drop(self.leash.take());
        let _ = self.child.kill();
        let _ = deadline::wait(&mut self.child, 10, "`gh event listen`");
    }
}

/// What a listener's pipes say, each with the number of the start it is of.
#[derive(Debug)]
enum Said {
    /// A line on its standard output: an event.
    Event(u64),
    /// A line on its standard error.
    Word(u64, String),
    /// One of the two ended.
    End(u64),
}

/// A listener at work.
#[derive(Debug)]
struct Running {
    process: Kept,
    /// Which start it is.
    start: u64,
    since: Instant,
    attached: Option<Instant>,
    /// What it said on standard error.
    words: String,
}

/// The most kept of a listener's words.
const WORDS: usize = 4000;

/// One pull request's listener, or what became of it.
#[derive(Debug)]
struct Ear {
    open: Open,
    running: Option<Running>,
    /// Its failures in a row.
    failed: usize,
    /// Whether it was refused for the limit, and is to be tried once more.
    refused: bool,
    /// When it is started again.
    next: Instant,
    /// Why it is read instead, once that is to be said.
    why: Option<Why>,
}

impl Ear {
    fn live(&self) -> bool {
        self.why.is_none() && self.running.as_ref().is_some_and(|r| r.attached.is_some())
    }
}

/// Reads `pipe` line by line on a thread of its own, which ends with it.
fn tell(
    pipe: Option<impl Read + Send + 'static>,
    to: mpsc::Sender<Said>,
    start: u64,
    said: fn(u64, String) -> Said,
) {
    let Some(pipe) = pipe else {
        return;
    };
    std::thread::spawn(move || {
        let mut lines = BufReader::new(pipe);
        let mut line = Vec::new();
        while lines.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&line).into_owned();
            if to.send(said(start, text)).is_err() {
                return;
            }
            line.clear();
        }
        let _ = to.send(Said::End(start));
    });
}

// ---- The subscriptions -----------------------------------------------------

/// A subscription a listener of this clone made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    id: String,
    /// The pull request's URL and its head's branch.
    url: String,
    branch: String,
    /// When it was seen first, in seconds since the epoch.
    at: u64,
}

/// One row of `gh event subscription list`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    resource_url: String,
    event_types: Vec<String>,
}

fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The account's subscriptions; an error where the list may be cut.
fn listed(root: &Path, secs: u64) -> Result<Vec<Row>, String> {
    let limit = LISTED.to_string();
    let args = [
        "event",
        "subscription",
        "list",
        "--limit",
        &limit,
        "--json",
        "id,resourceUrl,eventTypes",
    ];
    let text = others::gh(root, &args, secs, "`gh event subscription list`")?;
    let rows: Vec<Row> = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    if rows.len() >= LISTED {
        return Err("the list may be cut".to_owned());
    }
    Ok(rows)
}

// ---- All of them -----------------------------------------------------------

/// Listeners started together, whose subscriptions aren't noted yet.
#[derive(Debug, Clone)]
struct Pending {
    /// The account's subscriptions before they started: none of these is
    /// theirs. Each group keeps its own, as a later one's may hold an
    /// earlier listener's.
    before: BTreeSet<String>,
    /// Their pull requests, kept here as each may end first.
    of: BTreeMap<u64, Open>,
    /// How often noting them failed.
    failed: usize,
}

/// The failures after which a subscription is left to end by itself, a day
/// after it was made.
const UNNOTED: usize = 5;

/// How long a watcher that ends waits for the account's subscriptions, in
/// seconds: what it has to tell waits as long.
const LAST_LOOK: u64 = 10;

/// What was heard since last asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heard {
    /// Look now.
    pub look: bool,
    /// An event came, whatever it says: the verdicts too.
    pub event: bool,
}

/// A line to say once, and to journal: live watching stopped, or is back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub live: bool,
    /// [`Why::key`], of a stop.
    pub why: Option<String>,
    /// The pull requests, `#<n>`; none for every one.
    pub prs: Vec<String>,
    pub line: String,
}

/// The listeners of one watcher.
#[derive(Debug)]
pub struct Listen {
    to: mpsc::Sender<Said>,
    from: mpsc::Receiver<Said>,
    /// By number, so the oldest pull request is started first.
    ears: BTreeMap<u64, Ear>,
    /// Why nothing can be listened to, and until when that isn't tried.
    off: Option<(Why, Instant)>,
    /// `gh`'s version as it prints it, once it was asked.
    version: Option<String>,
    heard: Heard,
    starts: u64,
    /// When what isn't heard was last read.
    read: Instant,
    /// When `gh auth status` was last asked.
    asked: Option<Instant>,
    /// The listeners whose subscriptions aren't known yet.
    pending: Vec<Pending>,
    /// A listener was refused for the limit: the subscriptions of ended
    /// pull requests go before it is tried once more.
    full: bool,
    types: Vec<&'static str>,
}

impl Default for Listen {
    fn default() -> Self {
        let (to, from) = mpsc::channel();
        Self {
            to,
            from,
            ears: BTreeMap::new(),
            off: None,
            version: None,
            heard: Heard::default(),
            starts: 0,
            read: Instant::now(),
            asked: None,
            pending: Vec::new(),
            full: false,
            types: Vec::new(),
        }
    }
}

impl Listen {
    /// Nothing is left to listen for: nothing is due of itself either, and
    /// `gh` is asked anew once something is. Without this, a retry that came
    /// due would be one for ever.
    pub fn rest(&mut self) {
        self.off = None;
        self.version = None;
        self.full = false;
        self.heard.look = false;
    }

    /// Whether GitHub can't be asked, so a merge is looked for with git.
    pub fn by_git(&self) -> bool {
        self.off.as_ref().is_some_and(|(why, _)| why.by_git())
    }

    /// Asks `gh` for its version, where that isn't known or what was wrong
    /// is to be tried again; without a `gh` that starts and is signed in,
    /// nothing else is asked of it.
    pub fn probe(&mut self, root: &Path) {
        let was = match &self.off {
            Some((_, until)) if Instant::now() < *until => return,
            Some((why, _)) => Some(why.clone()),
            None if self.version.is_some() => return,
            None => None,
        };
        self.off = None;
        self.read = Instant::now();
        let secs = deadline::get().command;
        let text = match others::gh(root, &["--version"], secs, "`gh --version`") {
            Ok(text) => text,
            Err(e) if e.contains("didn't start") => return self.stop(Why::NoGh),
            // It is there: what it can do, a listener tells.
            Err(_) => String::new(),
        };
        let version = version_of(&text);
        self.version = Some(version.map_or_else(String::new, |(a, b, c)| format!("{a}.{b}.{c}")));
        if was == Some(Why::SignedOut)
            && let Some(why) = self.no_sign_in(root)
        {
            return self.stop(why);
        }
        if version.is_some_and(|v| v < LISTENS) {
            let version = self.version.clone().unwrap_or_default();
            return self.stop(Why::Old(version));
        }
        // Each one that failed is tried again with it.
        for ear in self.ears.values_mut() {
            ear.next = Instant::now();
        }
    }

    /// Nothing can be listened to for now: `why`.
    fn stop(&mut self, why: Why) {
        self.heard.look = true;
        self.off = Some((why, Instant::now() + retry()));
    }

    /// Why `gh` isn't signed in, if it isn't.
    fn no_sign_in(&mut self, root: &Path) -> Option<Why> {
        self.asked = Some(Instant::now());
        let args = ["auth", "status", "--hostname", github::HOST];
        let secs = deadline::get().network_git;
        match others::gh(root, &args, secs, "`gh auth status`") {
            Ok(_) => None,
            Err(e) if e.contains("didn't start") => Some(Why::NoGh),
            Err(_) => Some(Why::SignedOut),
        }
    }

    /// GitHub couldn't be read: finds out whether that is for want of a
    /// `gh`, or of a sign-in.
    pub fn unread(&mut self, root: &Path) {
        if self.off.is_some() || self.asked.is_some_and(|at| at.elapsed() < POLL * 4) {
            return;
        }
        if let Some(why) = self.no_sign_in(root) {
            self.stop(why);
        }
    }

    /// Keeps a listener beside each of `open` and none beside any other:
    /// starts what is new or due again, the oldest first. `verdicts` says
    /// that a review or a comment may change what is said of one. With
    /// `hurry`, as something waits to be told, GitHub is asked nothing here
    /// and no listener starts: false, as that is still to be done.
    pub fn tend(
        &mut self,
        root: &Path,
        store: &Store,
        open: Vec<Open>,
        verdicts: bool,
        hurry: bool,
    ) -> bool {
        self.settle();
        let now = Instant::now();
        self.ears
            .retain(|n, _| open.iter().any(|open| open.number == *n));
        for open in open {
            self.ears.entry(open.number).or_insert(Ear {
                open,
                running: None,
                failed: 0,
                refused: false,
                next: now,
                why: None,
            });
        }
        if hurry {
            return false;
        }
        self.own(root, store, deadline::get().network_git);
        if self.off.is_some() || self.ears.is_empty() {
            return true;
        }
        if self.full {
            self.full = false;
            let end = Instant::now() + Duration::from_secs(deadline::get().network_git);
            self.tidy(root, store, end);
        }
        self.types(verdicts);
        let due = self.pick(now);
        self.before(root, store, &due);
        for number in due {
            self.start(root, number);
        }
        true
    }

    /// The pull requests a listener is due for, the oldest first, as far as
    /// there is room: the others are read.
    fn pick(&mut self, now: Instant) -> Vec<u64> {
        let mut free = MOST.saturating_sub(self.at_work());
        let mut due = Vec::new();
        for (number, ear) in &mut self.ears {
            if ear.running.is_some() || ear.next > now {
                continue;
            }
            if free == 0 {
                ear.why = Some(Why::TooMany);
                continue;
            }
            free -= 1;
            due.push(*number);
        }
        due
    }

    fn at_work(&self) -> usize {
        self.ears.values().filter(|e| e.running.is_some()).count()
    }

    /// The types to listen for, in their one order.
    fn types(&mut self, verdicts: bool) {
        self.types = EVENTS.to_vec();
        if verdicts {
            self.types.push(REVIEW);
            let version = self.version.as_deref().unwrap_or_default();
            let known = version_of(&format!("gh version {version}"));
            if known.is_none_or(|v| v >= COMMENTS) {
                self.types.push(COMMENT);
            }
        }
    }

    fn start(&mut self, root: &Path, number: u64) {
        let Some(ear) = self.ears.get_mut(&number) else {
            return;
        };
        let types = self.types.join(",");
        let args = [
            "event",
            "listen",
            "--resource",
            &ear.open.url,
            "--event",
            &types,
            "--follow",
            "--timeout",
            LASTS,
        ];
        self.starts += 1;
        let start = self.starts;
        match Kept::start(root, &args) {
            Ok(mut process) => {
                let (out, err) = (process.child.stdout.take(), process.child.stderr.take());
                tell(out, self.to.clone(), start, |start, _| Said::Event(start));
                tell(err, self.to.clone(), start, Said::Word);
                ear.running = Some(Running {
                    process,
                    start,
                    since: Instant::now(),
                    attached: None,
                    words: String::new(),
                });
            }
            Err(e) => self.failed(number, Why::Stream(short(&e.to_string(), 150))),
        }
    }

    /// The listener of `number` ended, or never began, for `why`.
    fn failed(&mut self, number: u64, why: Why) {
        let now = Instant::now();
        if why.for_all() {
            self.stop(why);
            if let Some(ear) = self.ears.get_mut(&number) {
                ear.next = now + retry();
            }
            return;
        }
        let Some(ear) = self.ears.get_mut(&number) else {
            return;
        };
        if why == Why::Limit {
            // The first refusal has the ended ones deleted, and it is tried
            // once more; the second one is said.
            ear.refused = !ear.refused;
            if ear.refused {
                self.full = true;
                ear.next = now;
            } else {
                ear.next = now + retry();
                ear.why = Some(why);
                self.heard.look = true;
            }
            return;
        }
        let again = AGAIN.get(ear.failed).copied();
        ear.next = now + again.map_or_else(retry, |span| span.min(retry()));
        ear.failed += 1;
        if ear.failed >= FAILURES {
            // It is to be said, and read from now on.
            self.heard.look |= ear.why.is_none();
            ear.why = Some(why);
        }
    }

    /// Takes in what one of the pipes said.
    fn take(&mut self, said: Said) {
        let (Said::Event(start) | Said::Word(start, _) | Said::End(start)) = &said;
        let start = *start;
        let Some(running) = self
            .ears
            .values_mut()
            .filter_map(|e| e.running.as_mut())
            .find(|r| r.start == start)
        else {
            return;
        };
        match said {
            Said::Event(_) => {
                self.heard = Heard {
                    look: true,
                    event: true,
                };
            }
            Said::Word(_, word) => {
                if word.to_lowercase().contains("listening for events") {
                    running.attached = Some(Instant::now());
                    self.heard.look = true;
                }
                if running.words.len() < WORDS {
                    running.words.push_str(&word);
                }
            }
            // Both pipes end with it, so the second finds it ended.
            Said::End(_) => {}
        }
    }

    /// Finds the listeners that ended or never attached, and those that do
    /// well again.
    fn settle(&mut self) {
        let mut ended = Vec::new();
        let mut attached = false;
        for (number, ear) in &mut self.ears {
            let Some(running) = &mut ear.running else {
                continue;
            };
            if let Some(status) = running.process.ended() {
                ended.push((*number, Some(status)));
            } else if let Some(at) = running.attached {
                attached = true;
                ear.refused = false;
                let steady = at.elapsed() >= STEADY.min(retry());
                if steady {
                    ear.failed = 0;
                }
                if steady || !matches!(ear.why, Some(Why::Stream(_))) {
                    // That it is live again is to be said.
                    self.heard.look |= ear.why.take().is_some();
                }
            } else if running.since.elapsed() >= ATTACH {
                ended.push((*number, None));
            }
        }
        if attached && self.off.as_ref().is_some_and(|(why, _)| !why.by_git()) {
            self.off = None;
        }
        for (number, status) in ended {
            // What it said last may still be in the pipe's thread.
            if status.is_some() {
                self.last_words();
            }
            let Some(ear) = self.ears.get_mut(&number) else {
                continue;
            };
            let Some(running) = ear.running.take() else {
                continue;
            };
            if running.attached.is_some_and(|at| at.elapsed() >= STEADY) {
                ear.failed = 0;
            }
            match status.map(|s| s.code()) {
                Some(Some(TIMED_OUT)) => ear.next = Instant::now(),
                Some(code) => {
                    let version = self.version.clone().unwrap_or_default();
                    self.failed(number, fault(code, &running.words, &version));
                }
                None => self.failed(number, Why::Stream("it never attached".to_owned())),
            }
        }
    }

    /// Takes what comes within a moment.
    fn last_words(&mut self) {
        while let Ok(said) = self.from.recv_timeout(Duration::from_millis(100)) {
            self.take(said);
        }
    }

    /// Waits for a listener's word, for `span` at most.
    pub fn wait(&mut self, span: Duration) {
        if let Ok(said) = self.from.recv_timeout(span) {
            self.take(said);
        }
    }

    /// What was heard since last asked, or is due now: a listener to start
    /// again, and what isn't heard to be read.
    pub fn heard(&mut self) -> Heard {
        while let Ok(said) = self.from.try_recv() {
            self.take(said);
        }
        self.settle();
        let mut heard = std::mem::take(&mut self.heard);
        let now = Instant::now();
        let due = match &self.off {
            Some((_, until)) => *until <= now,
            None => {
                self.full
                    || self
                        .ears
                        .values()
                        .any(|e| e.running.is_none() && e.next <= now && !self.is_kept_out(e))
            }
        };
        if due || (self.reads() && self.read.elapsed() >= POLL) {
            heard.look = true;
        }
        if heard.look {
            self.read = now;
        }
        heard
    }

    /// Whether `ear` has no listener for want of room.
    fn is_kept_out(&self, ear: &Ear) -> bool {
        ear.why == Some(Why::TooMany) && self.at_work() >= MOST
    }

    /// Whether anything is read every [`POLL`].
    pub fn reads(&self) -> bool {
        self.by_git() || self.ears.values().any(|e| !e.live())
    }

    /// When [`Self::heard`] next has something of itself, if ever.
    pub fn due(&self) -> Option<Instant> {
        let poll = self.reads().then(|| self.read + POLL);
        let next = match &self.off {
            Some((_, until)) => Some(*until),
            None => self
                .ears
                .values()
                .filter(|e| e.running.is_none() && !self.is_kept_out(e))
                .map(|e| e.next)
                .min(),
        };
        poll.into_iter().chain(next).min()
    }

    /// How the open pull request `number` is watched now: `live`, or
    /// `polled` and why, once there is a reason.
    pub fn how(&self, number: u64) -> (&'static str, Option<&'static str>) {
        let ear = self.ears.get(&number);
        if ear.is_some_and(Ear::live) {
            return ("live", None);
        }
        let why = ear.and_then(|e| e.why.as_ref());
        let why = why.or(self.off.as_ref().map(|(why, _)| why));
        ("polled", Some(why.map_or("starting", Why::key)))
    }

    /// The key of what keeps every pull request from being heard, if
    /// something does.
    pub fn off(&self) -> Option<&'static str> {
        self.off.as_ref().map(|(why, _)| why.key())
    }

    /// What is to be said, by what the journal's `events` last said: each
    /// reason once, and once that it is over.
    pub fn news(&self, events: &[Event]) -> Vec<News> {
        let said = said(events);
        let mut news = Vec::new();
        if let Some((why, _)) = &self.off
            && !said.contains(&(why.key().to_owned(), String::new()))
        {
            news.push(News {
                live: false,
                why: Some(why.key().to_owned()),
                prs: Vec::new(),
                line: why.line(""),
            });
        }
        // One line for all that one reason keeps out.
        let mut out: BTreeMap<&str, (&Why, Vec<String>)> = BTreeMap::new();
        for (number, ear) in &self.ears {
            let pr = format!("#{number}");
            if let Some(why) = &ear.why
                && !said.contains(&(why.key().to_owned(), pr.clone()))
            {
                let (_, prs) = out.entry(why.key()).or_insert((why, Vec::new()));
                prs.push(pr);
            }
        }
        for (key, (why, prs)) in out {
            news.push(News {
                live: false,
                why: Some(key.to_owned()),
                line: why.line(&prs.join(", ")),
                prs,
            });
        }
        let heard: Vec<String> = self
            .ears
            .iter()
            .filter(|(_, ear)| ear.live())
            .map(|(number, _)| format!("#{number}"))
            .collect();
        if heard.is_empty() {
            return news;
        }
        let back = |prs: Vec<String>, line: String| News {
            live: true,
            why: None,
            prs,
            line,
        };
        if self.off.is_none() && said.iter().any(|(_, pr)| pr.is_empty()) {
            let line = "Pull requests are watched live again.".to_owned();
            news.push(back(Vec::new(), line));
        }
        let mut again = heard;
        again.retain(|pr| said.iter().any(|(_, was)| was == pr));
        if !again.is_empty() {
            let line = format!("Watched live again: {}.", again.join(", "));
            news.push(back(again, line));
        }
        news
    }

    // ---- The subscriptions ----

    /// Reads the account's subscriptions before the listeners of `due` start,
    /// for those whose own isn't known: one that is there already was made by
    /// another.
    fn before(&mut self, root: &Path, store: &Store, due: &[u64]) {
        let kept = store.subscriptions();
        let new: BTreeMap<u64, Open> = due
            .iter()
            .filter(|n| !self.pending.iter().any(|p| p.of.contains_key(n)))
            .filter_map(|n| Some((*n, self.ears.get(n)?.open.clone())))
            .filter(|(_, open)| !kept.iter().any(|s| s.url == open.url && !s.over()))
            .collect();
        if new.is_empty() {
            return;
        }
        // Unread, none of them is ever taken for one of ours.
        if let Ok(rows) = listed(root, deadline::get().network_git) {
            self.pending.push(Pending {
                before: rows.into_iter().map(|r| r.id).collect(),
                of: new,
                failed: 0,
            });
        }
    }

    /// Notes what isn't yet as its watcher ends, of every listener: the next
    /// watcher would take a subscription left unnoted for another's.
    pub fn finish(&mut self, root: &Path, store: &Store) {
        // One still attaching ends first, so it makes none after the look.
        for n in self.pending.iter().flat_map(|p| p.of.keys()) {
            if let Some(ear) = self.ears.get_mut(n)
                && ear.running.as_ref().is_some_and(|r| r.attached.is_none())
            {
                ear.running = None;
            }
        }
        // One that just failed may well again.
        let failed = self.pending.iter().any(|p| p.failed > 0);
        let secs = if failed { LAST_LOOK / 3 } else { LAST_LOOK };
        self.note(root, store, secs, |_, _| true);
    }

    /// Notes the subscriptions the listeners that attached since made, once
    /// each of those started together has; and at once that of one whose
    /// pull request ended, whatever the others wait for: unnoted, it would
    /// never be deleted. The account's list is waited for `secs` at most.
    fn own(&mut self, root: &Path, store: &Store, secs: u64) {
        let waits: BTreeSet<u64> = self
            .ears
            .iter()
            .filter(|(_, e)| e.running.as_ref().is_some_and(|r| r.attached.is_none()))
            .map(|(n, _)| *n)
            .collect();
        let here: BTreeSet<u64> = self.ears.keys().copied().collect();
        self.note(root, store, secs, |all, n| {
            !here.contains(&n) || !all.of.keys().any(|n| waits.contains(n))
        });
    }

    /// Notes the subscriptions of the pending listeners `ready` says: those
    /// of their pull request and of these very types that weren't there
    /// before. What couldn't be read or kept is tried again at the next pass.
    fn note(
        &mut self,
        root: &Path,
        store: &Store,
        secs: u64,
        ready: impl Fn(&Pending, u64) -> bool,
    ) {
        let (mut now, mut later) = (Vec::new(), Vec::new());
        for mut group in std::mem::take(&mut self.pending) {
            let ripe: BTreeSet<u64> = (group.of.keys().copied())
                .filter(|n| ready(&group, *n))
                .collect();
            let (ripe, wait): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut group.of)
                .into_iter()
                .partition(|(n, _)| ripe.contains(n));
            for (of, to) in [(ripe, &mut now), (wait, &mut later)] {
                if !of.is_empty() {
                    to.push(Pending {
                        of,
                        ..group.clone()
                    });
                }
            }
        }
        self.pending = later;
        if now.is_empty() {
            return;
        }
        if self.noted(root, store, secs, &now).is_err() {
            for group in &mut now {
                group.failed += 1;
            }
            now.retain(|group| group.failed < UNNOTED);
            self.pending.append(&mut now);
        }
    }

    fn noted(
        &self,
        root: &Path,
        store: &Store,
        secs: u64,
        groups: &[Pending],
    ) -> Result<(), String> {
        let rows = listed(root, secs)?;
        let types: BTreeSet<&str> = self.types.iter().copied().collect();
        let mut kept = store.subscriptions();
        kept.retain(|s| !s.over());
        for (group, open) in groups
            .iter()
            .flat_map(|g| g.of.values().map(move |o| (g, o)))
        {
            let own = rows.iter().find(|row| {
                let its: BTreeSet<&str> = row.event_types.iter().map(String::as_str).collect();
                row.resource_url.eq_ignore_ascii_case(&open.url)
                    && its == types
                    && !group.before.contains(&row.id)
            });
            if let Some(own) = own {
                kept.retain(|s| s.url != open.url);
                kept.push(Subscription {
                    id: own.id.clone(),
                    url: open.url.clone(),
                    branch: open.branch.clone(),
                    at: epoch(),
                });
            }
        }
        store.keep_subscriptions(&kept)
    }

    /// Deletes the subscriptions this clone's listeners made whose pull
    /// request has ended, by GitHub's word now. A listener refused for the
    /// limit is tried again once one went.
    /// What isn't done by `end` is left for the next time.
    pub fn tidy(&mut self, root: &Path, store: &Store, end: Instant) {
        let left = end.saturating_duration_since(Instant::now()).as_secs();
        self.own(root, store, left.max(1));
        let kept = store.subscriptions();
        let gone = |s: &&Subscription| !self.ears.values().any(|e| e.open.url == s.url);
        let maybe: Vec<&Subscription> = kept.iter().filter(gone).collect();
        let Some(repo) = github::repo(root).filter(|_| !maybe.is_empty()) else {
            return;
        };
        let branches: Vec<&str> = maybe.iter().map(|s| s.branch.as_str()).collect();
        let read = github::read(root, &repo, &branches, end);
        let ended = |s: &Subscription| {
            read.get(&s.branch)
                .and_then(|prs| prs.as_ref().ok())
                .and_then(|prs| prs.iter().find(|pr| pr.url == s.url))
                .is_some_and(|pr| pr.state != github::State::Open)
        };
        let mut gone = BTreeSet::new();
        for own in maybe {
            if own.over() {
                gone.insert(own.id.clone());
            } else if ended(own) {
                let left = end.saturating_duration_since(Instant::now()).as_secs();
                if left == 0 {
                    break;
                }
                let args = ["event", "subscription", "delete", &own.id];
                let secs = left.min(deadline::get().network_git);
                match others::gh(root, &args, secs, "`gh event subscription delete`") {
                    Ok(_) => {
                        gone.insert(own.id.clone());
                    }
                    Err(e) if e.contains("not found") => {
                        gone.insert(own.id.clone());
                    }
                    // Tried again when the next one ends.
                    Err(_) => {}
                }
            }
        }
        if gone.is_empty() {
            return;
        }
        let left: Vec<Subscription> = kept
            .iter()
            .filter(|s| !gone.contains(&s.id))
            .cloned()
            .collect();
        let _ = store.keep_subscriptions(&left);
        for ear in self.ears.values_mut() {
            if ear.why == Some(Why::Limit) {
                ear.next = Instant::now();
            }
        }
    }
}

impl Subscription {
    /// Whether GitHub has let it go by itself.
    fn over(&self) -> bool {
        epoch().saturating_sub(self.at) >= A_DAY
    }
}

/// What the journal's `watching` events leave said and not taken back: each
/// reason's word, with a pull request or, for every one, nothing.
fn said(events: &[Event]) -> BTreeSet<(String, String)> {
    let mut said = BTreeSet::new();
    for e in events {
        let Kind::Watching { live, why, prs, .. } = &e.kind else {
            continue;
        };
        let all = vec![String::new()];
        let named = if prs.is_empty() { &all } else { prs };
        if *live {
            said.retain(|(_, pr)| !named.contains(pr));
        } else if let Some(why) = why {
            said.extend(named.iter().map(|pr| (why.clone(), pr.clone())));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `gh`'s own words, as 2.108.0 has them and GitHub's documents.
    #[test]
    fn a_listeners_end_says_what_was_wrong() {
        for (code, words, key) in [
            (
                1,
                "unknown command \"event\" for \"gh\"\n\nDid you mean this?\n",
                "too-old",
            ),
            (
                4,
                "To get started with GitHub CLI, please run:  gh auth login\n",
                "signed-out",
            ),
            (1, "gh: Bad credentials (HTTP 401)", "signed-out"),
            (
                1,
                "could not subscribe: Event subscriptions are not enabled for this account: \
                 HTTP 403",
                "not-enabled",
            ),
            (1, "HTTP 422: Subscription limit exceeded", "limit"),
            (1, "HTTP 403: API rate limit exceeded for user", "stream"),
            (1, "the pull request was not found: HTTP 404", "stream"),
            (1, "", "stream"),
        ] {
            assert_eq!(fault(Some(code), words, "2.1.0").key(), key, "{words}");
        }
    }

    /// A retry that came due with nothing left to listen for would have the
    /// watcher look again and again without a wait (ticket 0255).
    #[test]
    fn with_nothing_to_listen_for_nothing_is_due() {
        let mut listen = Listen::default();
        listen.stop(Why::NoGh);
        listen.off = Some((Why::NoGh, Instant::now()));
        listen.full = true;
        assert!(listen.heard().look);
        listen.rest();
        assert!(!listen.heard().look);
        assert_eq!(listen.due(), None);
    }

    /// Nothing is started here: each one would hold a process.
    #[test]
    fn past_the_most_listeners_the_last_opened_are_read_and_named() {
        let mut listen = Listen::default();
        let now = Instant::now();
        for number in 1..=34 {
            let open = Open {
                number,
                url: format!("https://github.com/o/r/pull/{number}"),
                branch: format!("t{number}"),
            };
            let ear = Ear {
                open,
                running: None,
                failed: 0,
                refused: false,
                next: now,
                why: None,
            };
            listen.ears.insert(number, ear);
        }
        let due = listen.pick(now);
        assert_eq!(due, (1..=32).collect::<Vec<u64>>());
        let news = listen.news(&[]);
        assert_eq!(news.len(), 1, "{news:?}");
        assert_eq!(news[0].prs, ["#33", "#34"]);
        assert!(news[0].line.contains("#33, #34"), "{news:?}");
        assert_eq!(listen.how(34), ("polled", Some("too-many")));
        assert!(listen.reads());
    }

    #[test]
    fn a_version_is_read_from_the_first_line() {
        let text = "gh version 2.108.0 (2026-12-16)\nhttps://github.com/cli/cli\n";
        assert_eq!(version_of(text), Some((2, 108, 0)));
        assert_eq!(version_of("gh version 2.99.1-pre.2 (x)"), Some((2, 99, 1)));
        assert_eq!(version_of("[]"), None);
        assert!((2, 99, 1) < LISTENS && LISTENS < COMMENTS);
    }

    #[test]
    fn a_line_said_is_said_again_only_once_it_was_taken_back() {
        let event = |live: bool, why: Option<&str>, prs: &[&str]| Event {
            v: 1,
            id: "E1".to_owned(),
            at: 0,
            branch: None,
            head: None,
            kind: Kind::Watching {
                live,
                why: why.map(str::to_owned),
                prs: prs.iter().map(|p| (*p).to_owned()).collect(),
                line: String::new(),
            },
        };
        let mut listen = Listen::default();
        listen.stop(Why::NotEnabled);
        let lines = |listen: &Listen, events: &[Event]| listen.news(events).len();
        assert_eq!(lines(&listen, &[]), 1);
        let off = event(false, Some("not-enabled"), &[]);
        assert_eq!(lines(&listen, std::slice::from_ref(&off)), 0);
        assert_eq!(lines(&listen, &[off.clone(), event(true, None, &[])]), 1);
        // One pull request's is another's no word.
        assert_eq!(lines(&listen, &[off, event(true, None, &["#7"])]), 0);
    }
}
