//! `shuyi-crew preview`: a sign-off item shown to the user as the change
//! itself, not as a list to check (ticket 0166, `docs/land.md`, *The
//! user's look*).
//!
//! Once the item's pull request is green and it is its turn, `land` shows
//! its branch with the main branch merged in: a change of Shuyi Studio is
//! copied into the folder the conductor's chat loads the mod from, which
//! the mod itself recorded ([`Args::Mod`]), and any other change is given
//! to the project's `land.preview`. The user's yes or no takes it down.
//!
//! One is up at a time. What is up is in `<store>/preview/state.json`,
//! written before anything outside the store changes, so whatever ends the
//! process, the next `plan`, watcher's pass or `land` takes it down
//! ([`settle`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use shuyi_crew::secret;

use crate::config::Config;
use crate::ready::{self, Ready};
use crate::run::{ProjectCommand, check_id};
use crate::store::{Event, Kind, LandHolder, LandLock, Store, Writer};
use crate::{course, detach, git, land, landed, patch, process, refs, refusal};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew preview <item>       show the user the change of a sign-off item
                                  whose pull request is green and whose turn
                                  it is: `land` does it itself
  shuyi-crew preview --restore    take down what is shown
  shuyi-crew preview --decline <item> --why <text>
                                  the user said no to it: take it down, and
                                  hold the item until its patch changes; the
                                  text is journaled: never a secret value or
                                  a file's contents
  shuyi-crew preview --mod <folder>
                                  Shuyi Studio's own call: the folder this
                                  chat loads it from, for a change of it
";

/// The folder of Shuyi Studio in the tree that holds its source.
const STUDIO: &str = "studio";

/// Its name in its manifest: what tells its folder from any other
/// `studio/` of a project.
const STUDIO_NAME: &str = "shuyi-studio";

/// The `why` of a `restored` after the user's yes: the item keeps its turn
/// until it merged.
const SIGNED: &str = "signed off";

/// The `why` of a preview whose command no longer serves its address.
const ENDED: &str = "its preview's command ended";

/// How long a preview's command runs at most, in seconds: three days, a
/// weekend the user is away. Past it, or once it ended by itself, the next
/// [`settle`] takes the preview down and says so.
const UP: u64 = 3 * 86_400;

/// How long a preview's command may take to print its address at most, in
/// seconds: it may install what it needs first, and `plan` waits for it.
const COMING_UP: u64 = 600;

/// How long a call waits for another that loads or takes down.
const TURN: Duration = Duration::from_secs(60);

/// Between two looks at what a preview's command printed.
const LOOK: Duration = Duration::from_millis(200);

/// What [`serve`] runs, in the environment of its process.
const SERVE: &str = "SHUYI_CREW_PREVIEW_SERVE";

/// A `preview` subcommand, its arguments checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// Show `item`.
    Show(String),
    /// Take down what is shown.
    Restore,
    /// The user said no to `item`.
    Decline { item: String, why: String },
    /// The folder the conductor's chat loads Shuyi Studio from.
    Mod(String),
}

impl Args {
    /// Refuses a credential in the user's words.
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Self::Decline { why, .. } => secret::refuse("`--why`", why),
            _ => Ok(()),
        }
    }
}

/// `words` as `preview`'s arguments, `None` when they are another
/// subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    Some(match words {
        ["preview", "--restore"] => Ok(Args::Restore),
        ["preview", "--decline", item, "--why", why] if !why.trim().is_empty() => check_id(item)
            .map(|()| Args::Decline {
                item: (*item).to_owned(),
                why: (*why).to_owned(),
            }),
        ["preview", "--mod", folder] => Ok(Args::Mod((*folder).to_owned())),
        ["preview", item] if !item.starts_with("--") => {
            check_id(item).map(|()| Args::Show((*item).to_owned()))
        }
        ["preview", ..] => Err(
            "`preview` takes an item, `--restore`, `--decline <item> --why <text>` or `--mod <folder>`"
                .to_owned(),
        ),
        _ => return None,
    })
}

/// Runs `args` in `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    match args {
        Args::Show(item) => {
            let events = store.events()?;
            let branch = course::open_branch(&events, item)
                .or_else(|| last(&events, item).map(|l| l.branch.to_owned()))
                .ok_or_else(|| format!("{item} has no open start: `land` it in its worktree"))?;
            let onto = land::onto(root, config)?;
            if !course::signs_off(root, &onto.config, item)? {
                return Err(refusal::text(&format!(
                    "{item} isn't one the user signs off, so there is nothing to show.\nland it: `shuyi-crew land {item} --ack R<n>`"
                )));
            }
            let what = What::of(root, &onto, item, &branch)?;
            match ready(root, &store, &onto, &what)? {
                Turn::Now => {}
                Turn::Not(why) => {
                    return Err(refusal::text(&format!(
                        "{item} isn't shown: {why}\nrun `shuyi-crew land {item} --ack R<n>` in its worktree: it shows it when it can"
                    )));
                }
            }
            let shown = show(root, &store, &onto, &what)?;
            if let Shown::Loaded(url) = &shown {
                println!("{}", loaded_line(item, url.as_deref()));
                if url.is_none()
                    && let Some(line) = crew_line(root, &onto, &what)?
                {
                    println!("{line}");
                }
                return Ok(ExitCode::SUCCESS);
            }
            Err(refusal::text(&held(item, &shown)))
        }
        Args::Restore => {
            let _turn = turn(&store, "")?;
            match State::read(&store)? {
                Some(state) => {
                    take_down(root, &store, &state, "taken down by hand")?;
                    println!("restored: {}'s change is no longer shown", state.item);
                }
                None => println!("nothing is shown"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Args::Decline { item, why } => decline(root, config, &store, item, why),
        Args::Mod(folder) => {
            let folder = Path::new(folder);
            if !folder.is_absolute() || !is_studio(folder) {
                return Err(format!("{} isn't Shuyi Studio's folder", folder.display()));
            }
            write_json(
                &store,
                "mod.json",
                &Mod {
                    folder: folder.to_owned(),
                },
            )?;
            for note in settle(root, config, &store) {
                eprintln!("shuyi-crew: {note}");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// `--decline`: the user's no, journaled with their reason; what was shown
/// is taken down and the next item's turn comes.
fn decline(
    root: &Path,
    config: &Config,
    store: &Store,
    item: &str,
    why: &str,
) -> Result<ExitCode, String> {
    crate::store::within_why(Some(why))?;
    {
        let _turn = turn(store, item)?;
        let events = store.events()?;
        let Some(seen) = last(&events, item) else {
            return Err(refusal::text(&format!(
                "{item} was never shown, so there is nothing to decline.\n`shuyi-crew land {item} --ack R<n>` shows it once its pull request is green"
            )));
        };
        note(
            root,
            store,
            Kind::Preview {
                item: item.to_owned(),
                item_branch: seen.branch.to_owned(),
                action: "declined".to_owned(),
                patch: seen.patch.to_owned(),
                url: None,
                why: Some(why.to_owned()),
            },
        )?;
        if let Some(state) = State::read(store)?.filter(|s| s.item == item) {
            take_down(root, store, &state, "the user said no")?;
        }
    }
    println!("declined: {item} is held until its patch changes: {why}");
    for note in settle(root, config, store) {
        eprintln!("shuyi-crew: {note}");
    }
    Ok(ExitCode::SUCCESS)
}

/// What an item lands onto: the main branch's commit, and its
/// `shuyi-crew.ron`, which says what runs.
pub struct Onto {
    /// The `shuyi-crew.ron` there.
    pub config: Config,
    /// The commit.
    pub commit: String,
}

/// The item to show, as its pull request has it.
struct What<'a> {
    item: &'a str,
    branch: &'a str,
    /// Its branch's commit on `origin`; `None` when it isn't there.
    tip: Option<String>,
    /// The patch's identity.
    patch: String,
}

impl<'a> What<'a> {
    fn of(root: &Path, onto: &Onto, item: &'a str, branch: &'a str) -> Result<Self, String> {
        let tip = refs::listed(root, &format!("refs/heads/{branch}"))?;
        let patch = match &tip {
            None => String::new(),
            Some(tip) => {
                if !git::run(root, &["cat-file", "-e", &format!("{tip}^{{commit}}")])?
                    .status
                    .success()
                {
                    git::fetch_branches(root, refs::REMOTE, &[branch.to_owned()])?;
                }
                patch::identity(root, &onto.commit, tip)?
            }
        };
        Ok(Self {
            item,
            branch,
            tip,
            patch,
        })
    }
}

/// Whether an item can be shown now.
enum Turn {
    Now,
    Not(String),
}

/// Whether `what` is green, and it is its turn by the land lock, where
/// items land one after the other.
fn ready(root: &Path, store: &Store, onto: &Onto, what: &What<'_>) -> Result<Turn, String> {
    if onto.config.land.pr_ready.is_none() {
        return Ok(Turn::Not(
            "the project names no `land.pr_ready` that says a pull request is green".to_owned(),
        ));
    }
    if what.tip.is_none() {
        return Ok(Turn::Not(format!(
            "`{}` isn't on {}",
            what.branch,
            refs::REMOTE
        )));
    }
    if !onto.config.land.side_by_side() && !land::holds(root, &onto.config, what.item, what.branch)?
    {
        return Ok(Turn::Not("it doesn't hold the land lock".to_owned()));
    }
    if let Some(why) = declined(&store.events()?, what.item, &what.patch) {
        return Ok(Turn::Not(format!("the user said no to it: {why}")));
    }
    Ok(match ready::now(root, &onto.config, what.branch) {
        // Behind the main branch, it was green, and is shown merged with it.
        Ready::Yes | Ready::Behind(_) => Turn::Now,
        // One in conflict is told as that ([`Shown::Conflict`]), whatever
        // the host calls it.
        Ready::Pending(_) | Ready::No(_)
            if ready::conflicts(root, &onto.config.land, what.branch) =>
        {
            Turn::Now
        }
        Ready::Pending(why) | Ready::No(why) => {
            Turn::Not(format!("its pull request isn't green: {why}"))
        }
    })
}

/// What `land` does with an item the user hasn't signed off.
pub enum Asked {
    /// Push it, as any item: its checks run on its pull request.
    Push,
    /// It is held for the user, exit 3: why.
    Held(String),
}

/// `land`'s question about an item the user hasn't signed off, `head` its
/// commit, in a project whose green pull requests can be told: it is
/// pushed until it is green, and shown then.
pub fn ask(
    root: &Path,
    store: &Store,
    onto: &Onto,
    item: &str,
    branch: &str,
    head: &str,
) -> Result<Asked, String> {
    let what = What {
        item,
        branch,
        tip: refs::listed(root, &format!("refs/heads/{branch}"))?,
        patch: patch::identity(root, &onto.commit, head)?,
    };
    if let Some(why) = declined(&store.events()?, item, &what.patch) {
        return Ok(Asked::Held(format!(
            "{item} is held: the user looked at it and said no: {why}\nchange it, commit, then land it again: it is shown anew"
        )));
    }
    if what.tip.as_deref() != Some(head) || matches!(ready(root, store, onto, &what)?, Turn::Not(_))
    {
        return Ok(Asked::Push);
    }
    let shown = show(root, store, onto, &what)?;
    let mut why = held(item, &shown);
    if matches!(shown, Shown::Loaded(None))
        && let Some(line) = crew_line(root, onto, &what)?
    {
        why = format!("{line}\n{why}");
    }
    Ok(Asked::Held(why))
}

/// What came of showing an item.
#[derive(Debug)]
enum Shown {
    /// It is there: at the address, or in the studio pane.
    Loaded(Option<String>),
    /// This other item is before it.
    Waiting(String),
    /// It conflicts with the main branch in these paths.
    Conflict(Vec<String>),
    /// It can't be shown: why.
    Nothing(String),
}

/// The one line that says where the change is.
fn loaded_line(item: &str, url: Option<&str>) -> String {
    match url {
        None => format!("{item} needs the user: its change is in the studio pane"),
        Some(url) => format!("{item} needs the user: its change is at {url}"),
    }
}

/// What a preview in the studio pane can't show yet (ticket 0262): only the
/// mod is loaded there, so a change of Shuyi Crew's own sources (`crew` in
/// `shuyi-crew.ron`) isn't in the program the chat calls.
fn crew_line(root: &Path, onto: &Onto, what: &What<'_>) -> Result<Option<String>, String> {
    let (Some(crew), Some(tip)) = (&onto.config.crew, what.tip.as_deref()) else {
        return Ok(None);
    };
    let fork = git::text(root, &["merge-base", &onto.commit, tip])?;
    let mut diff = vec!["diff", "--name-only", &fork, tip, "--"];
    diff.extend(crew.sources.iter().map(String::as_str));
    if crew.sources.is_empty() || git::text(root, &diff)?.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "{} changes Shuyi Crew too, and the preview loads the studio alone: the chat still calls \
         its own checkout's Shuyi Crew, so what needs the new one doesn't work there until the \
         branch is merged into that checkout and `{}` ran",
        what.item, crew.build
    )))
}

/// Why `item` is held once `land` tried to show it, what to do last.
fn held(item: &str, shown: &Shown) -> String {
    let yes = format!(
        "on the user's yes `shuyi-crew sign-off {item} --ack R<n>`, then land it again; on a no `shuyi-crew preview --decline {item} --why <text>`"
    );
    match shown {
        Shown::Loaded(url) => format!(
            "{item} is held for the user's sign-off. {}.\nsay \"Needs you: <its title>\" in one line, with no list to check; {yes}",
            loaded_line(item, url.as_deref())
        ),
        Shown::Waiting(other) => format!(
            "{item} is held for the user's sign-off: it is green, and {other} is shown before it.\nnothing to do: it is shown by itself once {other} merged or was declined"
        ),
        Shown::Conflict(paths) => format!(
            "{item} is held: it conflicts with the main branch in {}, so nothing is shown.\nmerge the main branch into it, then land it again",
            paths.join(", ")
        ),
        Shown::Nothing(why) => format!(
            "{item} is held for the user's sign-off, and can't be shown: {why}.\nthe user looks at its branch; {yes}"
        ),
    }
}

/// An item's last `preview` event.
struct Last<'a> {
    at: usize,
    action: &'a str,
    branch: &'a str,
    patch: &'a str,
    url: Option<&'a String>,
}

fn last<'a>(events: &'a [Event], item: &str) -> Option<Last<'a>> {
    events
        .iter()
        .enumerate()
        .rev()
        .find_map(|(at, e)| match &e.kind {
            Kind::Preview {
                item: i,
                item_branch,
                action,
                patch,
                url,
                ..
            } if i == item => Some(Last {
                at,
                action,
                branch: item_branch,
                patch,
                url: url.as_ref(),
            }),
            _ => None,
        })
}

/// Why the user said no to `item` at `patch`, if they did and haven't
/// signed it off since.
fn declined(events: &[Event], item: &str, patch: &str) -> Option<String> {
    events
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            Kind::SignOff { item: i, patch: p } if i == item && p == patch => Some(None),
            Kind::Preview {
                item: i,
                action,
                patch: p,
                why,
                ..
            } if i == item && p == patch && action == "declined" => {
                Some(Some(why.clone().unwrap_or_default()))
            }
            _ => None,
        })
        .flatten()
}

/// Whether the pull request of `item` ended in `events`: merged or closed.
fn ended(events: &[Event], item: &str) -> bool {
    events.iter().any(|e| match &e.kind {
        Kind::MergeDone { item: i, .. } | Kind::PullRequestClosed { item: i, .. } => i == item,
        Kind::Finish {
            item: i, outcome, ..
        } => i == item && outcome == "landed",
        _ => false,
    })
}

/// The item whose turn it is to be looked at: the last one loaded, until
/// it merged, its pull request closed, the user declined it, or it was
/// taken down for another reason than their yes.
fn busy(events: &[Event], store: &Store) -> Option<String> {
    let (at, item) = events
        .iter()
        .enumerate()
        .rev()
        .find_map(|(at, e)| match &e.kind {
            Kind::Preview { item, action, .. } if action == "loaded" => Some((at, item)),
            _ => None,
        })?;
    let since = &events[at..];
    let gave_up = since.iter().any(|e| {
        matches!(&e.kind, Kind::Preview { item: i, action, why, .. }
            if i == item
                && (action == "declined"
                    || action == "restored" && why.as_deref() != Some(SIGNED)))
    });
    (!gave_up && !ended(since, item) && !landed::is_in(store, events, item)).then(|| item.clone())
}

/// The items that wait for their turn, the first to wait first.
fn waiting(events: &[Event]) -> Vec<String> {
    let items: BTreeSet<&String> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Preview { item, action, .. } if action == "waiting" => Some(item),
            _ => None,
        })
        .collect();
    let mut waits: Vec<(usize, String)> = items
        .into_iter()
        .filter_map(|item| {
            let l = last(events, item)?;
            (l.action == "waiting" && !ended(&events[l.at..], item)).then(|| (l.at, item.clone()))
        })
        .collect();
    waits.sort();
    waits.into_iter().map(|(_, item)| item).collect()
}

/// Each item's preview as the pane draws it, read from the journal alone.
pub fn shown(events: &[Event]) -> BTreeMap<String, shuyi_crew_plan::Preview> {
    use shuyi_crew_plan::PreviewState as State;
    let items: BTreeSet<&String> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Preview { item, .. } => Some(item),
            _ => None,
        })
        .collect();
    items
        .into_iter()
        .filter_map(|item| {
            let l = last(events, item)?;
            let since = &events[l.at..];
            // Its worker took the main branch in, and pushed it.
            let pushed = || {
                since.iter().any(|e| {
                    matches!(&e.kind, Kind::LandStep { item: i, step, ok: true, .. }
                        if i == item && step == "push")
                })
            };
            let state = match l.action {
                "loaded" => State::Loaded,
                "waiting" => State::Waiting,
                "conflict" if !pushed() => State::Conflict,
                _ => return None,
            };
            (!ended(since, item)).then(|| {
                let url = l.url.cloned();
                (item.clone(), shuyi_crew_plan::Preview { state, url })
            })
        })
        .collect()
}

/// The folder the conductor's chat loads Shuyi Studio from, as the mod
/// recorded it.
#[derive(Debug, Serialize, Deserialize)]
struct Mod {
    folder: PathBuf,
}

/// What is shown, or was being loaded: enough to take it down.
#[derive(Debug, Serialize, Deserialize)]
struct State {
    item: String,
    branch: String,
    patch: String,
    url: Option<String>,
    /// A change of Shuyi Studio, copied into a chat's folder of it.
    studio: Option<Swap>,
}

/// The files of a mod folder a preview changed, by their paths in it.
#[derive(Debug, Serialize, Deserialize)]
struct Swap {
    folder: PathBuf,
    /// Those that were there, each kept in the store's `preview/main/`.
    saved: Vec<String>,
    /// Those that were not.
    added: Vec<String>,
}

impl State {
    fn read(store: &Store) -> Result<Option<Self>, String> {
        read_json(store, "state.json")
    }
}

fn folder(store: &Store) -> PathBuf {
    store.dir().join("preview")
}

fn read_json<T: serde::de::DeserializeOwned>(
    store: &Store,
    name: &str,
) -> Result<Option<T>, String> {
    let path = folder(store).join(name);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Writes `value` whole or not at all.
fn write_json(store: &Store, name: &str, value: &impl Serialize) -> Result<(), String> {
    let dir = folder(store);
    let (path, new) = (dir.join(name), dir.join(format!("{name}.new")));
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(&new, text))
        .and_then(|()| fs::rename(&new, &path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn note(root: &Path, store: &Store, kind: Kind) -> Result<(), String> {
    let _own = shuyi_crew::deadline::alone();
    store.lock()?.append(kind, &Writer::here(root)).map(|_| ())
}

fn holder(item: &str) -> LandHolder {
    LandHolder {
        item: item.to_owned(),
        branch: String::new(),
        attempt: None,
    }
}

/// The preview's lock, waited for while another call loads or takes down.
fn turn(store: &Store, item: &str) -> Result<LandLock, String> {
    let end = Instant::now() + TURN;
    loop {
        if let Some(lock) = store.try_preview(&holder(item))? {
            return Ok(lock);
        }
        if shuyi_crew::deadline::is_cut() {
            return Err(shuyi_crew::deadline::cut("the wait for the preview"));
        }
        if Instant::now() >= end {
            return Err(format!(
                "another call loads or takes down a preview for more than {}s: try again",
                TURN.as_secs()
            ));
        }
        std::thread::sleep(LOOK);
    }
}

/// Shows `what`, green and in its turn, unless another item is looked at:
/// what came of it, journaled.
fn show(root: &Path, store: &Store, onto: &Onto, what: &What<'_>) -> Result<Shown, String> {
    let _turn = turn(store, what.item)?;
    let events = store.events()?;
    let state = State::read(store)?;
    if let Some(state) = &state
        && state.item == what.item
        && state.patch == what.patch
        && over(&events, store, state).is_none()
    {
        return Ok(Shown::Loaded(state.url.clone()));
    }
    let first = busy(&events, store).filter(|i| i != what.item);
    // Where items land one after the other, the land lock says whose turn
    // it is, and it is this item's.
    if let Some(other) = first.filter(|_| onto.config.land.side_by_side()) {
        let known = last(&events, what.item)
            .is_some_and(|l| l.action == "waiting" && l.patch == what.patch);
        if !known {
            let why = format!("{other} is looked at first");
            journal(root, store, what, "waiting", None, Some(why))?;
        }
        return Ok(Shown::Waiting(other));
    }
    if let Some(state) = state {
        let why = if state.item != what.item {
            "its turn is over"
        } else if state.patch != what.patch {
            "its patch changed"
        } else {
            "it is shown anew"
        };
        take_down(root, store, &state, why)?;
    }
    let shown = match load(root, store, onto, what) {
        Ok(shown) => shown,
        Err(why) => {
            // Half loaded: put back, with no event, as none said it was up.
            if let Some(state) = State::read(store)? {
                put_back(root, store, &state)?;
            }
            return Err(format!("{} couldn't be shown: {why}", what.item));
        }
    };
    let (action, url, why) = match &shown {
        Shown::Loaded(url) => ("loaded", url.clone(), None),
        Shown::Conflict(paths) => (
            "conflict",
            None,
            Some(format!(
                "it conflicts with the main branch in {}",
                paths.join(", ")
            )),
        ),
        Shown::Nothing(why) => ("none", None, Some(why.clone())),
        Shown::Waiting(_) => return Ok(shown),
    };
    journal(root, store, what, action, url, why)?;
    Ok(shown)
}

fn journal(
    root: &Path,
    store: &Store,
    what: &What<'_>,
    action: &str,
    url: Option<String>,
    why: Option<String>,
) -> Result<(), String> {
    note(
        root,
        store,
        Kind::Preview {
            item: what.item.to_owned(),
            item_branch: what.branch.to_owned(),
            action: action.to_owned(),
            patch: what.patch.clone(),
            url,
            why,
        },
    )
}

/// Makes the tree and puts the change where the user looks.
fn load(root: &Path, store: &Store, onto: &Onto, what: &What<'_>) -> Result<Shown, String> {
    let tip = what.tip.as_deref().unwrap_or_default();
    let tree = folder(store).join("tree");
    drop_tree(root, &tree)?;
    if let Some(paths) = make_tree(root, &tree, tip, &onto.commit)? {
        drop_tree(root, &tree)?;
        return Ok(Shown::Conflict(paths));
    }
    let fork = git::text(root, &["merge-base", &onto.commit, tip])?;
    let changed = git::text(root, &["diff", "--name-only", &fork, tip, "--", STUDIO])?;
    let studio = !changed.trim().is_empty() && is_studio(&tree.join(STUDIO));
    let shown = if studio {
        let loaded = swap_in(root, store, onto, what, &tree)?;
        drop_tree(root, &tree)?;
        loaded
    } else if let Some(line) = &onto.config.land.preview {
        Shown::Loaded(Some(start(store, what, line, &tree)?))
    } else {
        drop_tree(root, &tree)?;
        Shown::Nothing(
            "it changes nothing of the studio pane, and the project names no `land.preview`"
                .to_owned(),
        )
    };
    Ok(shown)
}

/// Checks `tip` out in `tree`, a worktree of its own, with `main` merged
/// in: the paths they conflict in, if they do. No hook of the project runs.
fn make_tree(
    root: &Path,
    tree: &Path,
    tip: &str,
    main: &str,
) -> Result<Option<Vec<String>>, String> {
    let text = tree.to_string_lossy();
    let hooks = format!("core.hooksPath={text}.no-hooks");
    let add = git::run(
        root,
        &[
            "-c", &hooks, "worktree", "add", "--quiet", "--detach", &text, tip,
        ],
    )?;
    if !add.status.success() {
        return Err(format!("`git worktree add` failed: {}", git::reason(&add)));
    }
    let merge = git::run(
        tree,
        &[
            "-c",
            &hooks,
            "-c",
            "user.name=shuyi-crew",
            "-c",
            "user.email=shuyi-crew@localhost",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "--strategy=ort",
            "--no-ff",
            "--commit",
            "--no-edit",
            "-m",
            "shuyi-crew preview",
            main,
        ],
    )?;
    if merge.status.success() {
        return Ok(None);
    }
    let paths = git::text(tree, &["diff", "--name-only", "--diff-filter=U"])?;
    let paths: Vec<String> = paths.lines().map(str::to_owned).collect();
    if paths.is_empty() {
        return Err(format!("`git merge` failed: {}", git::reason(&merge)));
    }
    Ok(Some(paths))
}

/// Removes the preview's worktree, if there is one.
fn drop_tree(root: &Path, tree: &Path) -> Result<(), String> {
    if tree.exists() {
        let text = tree.to_string_lossy();
        // A process that just ended may hold a file a moment longer.
        for _ in 0..10 {
            let _ = git::run(root, &["worktree", "remove", "--force", "--force", &text]);
            let _ = fs::remove_dir_all(tree);
            if !tree.exists() {
                break;
            }
            std::thread::sleep(LOOK);
        }
        if tree.exists() {
            return Err(format!("{}: can't be removed", tree.display()));
        }
    }
    git::run(root, &["worktree", "prune"]).map(|_| ())
}

/// Whether `folder` is Shuyi Studio, by its manifest.
fn is_studio(folder: &Path) -> bool {
    fs::read(folder.join(".claude-plugin").join("plugin.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|m| m["name"] == STUDIO_NAME)
}

/// Copies the studio of `tree` over the one the conductor's chat has
/// loaded, which draws it at once: only the files that differ, what they
/// were kept in the store (never beside them: a second copy of the mod in
/// that folder would be loaded too).
fn swap_in(
    root: &Path,
    store: &Store,
    onto: &Onto,
    what: &What<'_>,
    tree: &Path,
) -> Result<Shown, String> {
    let recorded: Option<Mod> = read_json(store, "mod.json")?;
    let Some(to) = recorded.map(|m| m.folder).filter(|f| is_studio(f)) else {
        return Ok(Shown::Nothing(
            "no chat that conducts here runs a copy of Shuyi Studio that can be changed while it \
             runs"
                .to_owned(),
        ));
    };
    let from = tree.join(STUDIO);
    let strip = |out: String| -> BTreeSet<String> {
        out.split('\0')
            .filter_map(|p| p.strip_prefix(STUDIO)?.strip_prefix('/'))
            .map(str::to_owned)
            .collect()
    };
    let new = strip(git::text(tree, &["ls-files", "-z", "--", STUDIO])?);
    let old = strip(git::text(
        root,
        &["ls-tree", "-r", "-z", "--name-only", &onto.commit, STUDIO],
    )?);
    let is_file = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_file());
    let copies: Vec<&String> = new
        .iter()
        .filter(|p| is_file(&from.join(p)))
        .filter(|p| match (fs::read(from.join(p)), fs::read(to.join(p))) {
            (Ok(a), Ok(b)) => a != b,
            _ => true,
        })
        .collect();
    let removed: Vec<&String> = old
        .difference(&new)
        .filter(|p| to.join(p).exists())
        .collect();
    let kept = folder(store).join("main");
    let _ = fs::remove_dir_all(&kept);
    let (mut saved, mut added) = (Vec::new(), Vec::new());
    for path in copies.iter().chain(&removed) {
        if to.join(path).exists() {
            put(&to.join(path), &kept.join(path))?;
            saved.push((*path).clone());
        } else {
            added.push((*path).clone());
        }
    }
    write_json(
        store,
        "state.json",
        &State {
            item: what.item.to_owned(),
            branch: what.branch.to_owned(),
            patch: what.patch.clone(),
            url: None,
            studio: Some(Swap {
                folder: to.clone(),
                saved,
                added,
            }),
        },
    )?;
    for path in copies {
        put(&from.join(path), &to.join(path))?;
    }
    crash_point("loading");
    for path in removed {
        remove(&to.join(path))?;
    }
    Ok(Shown::Loaded(None))
}

/// Ends the process where `SHUYI_CREW_PREVIEW_KILL` names `point`: a debug
/// build's hook, for the tests of a crash.
fn crash_point(point: &str) {
    #[cfg(debug_assertions)]
    if std::env::var("SHUYI_CREW_PREVIEW_KILL").as_deref() == Ok(point) {
        std::process::exit(86);
    }
    #[cfg(not(debug_assertions))]
    let _ = point;
}

/// Copies the file `from` to `to`, whole or not at all.
fn put(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", to.display());
    let dir = to.parent().unwrap_or(to);
    fs::create_dir_all(dir).map_err(failed)?;
    let new = dir.join(".shuyi-crew.new");
    fs::copy(from, &new).map_err(failed)?;
    fs::rename(&new, to).map_err(|e| {
        let _ = fs::remove_file(&new);
        failed(e)
    })
}

fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// What a preview's process runs, and where it writes.
#[derive(Debug, Serialize, Deserialize)]
struct Serve {
    line: String,
    item: String,
    branch: String,
    tree: PathBuf,
    /// What the command prints.
    out: PathBuf,
    /// Its process, while it runs: `<pid> <start>`.
    server: PathBuf,
    /// Holds `token` until the preview is put back: with another or none,
    /// its command isn't to start.
    asked: PathBuf,
    token: String,
}

impl Serve {
    /// Whether the preview is still wanted.
    fn is_asked(&self) -> bool {
        fs::read_to_string(&self.asked).is_ok_and(|t| t == self.token)
    }

    /// Writes this process where [`put_back`] finds it. False where that one
    /// came first, and nothing is to start: it takes `asked` away under the
    /// same lock, before it looks for the process (ticket 0291).
    fn publish(&self) -> Result<bool, String> {
        let _one = asked_lock(&self.asked)?;
        if !self.is_asked() {
            return Ok(false);
        }
        let pid = std::process::id();
        let at = process::started(pid).ok_or("this process's start can't be read")?;
        // Whole at once: a reader never sees half of it.
        let new = self.server.with_extension("new");
        fs::write(&new, format!("{pid} {at}"))
            .and_then(|()| fs::rename(&new, &self.server))
            .map_err(|e| format!("{}: {e}", self.server.display()))?;
        Ok(true)
    }
}

/// Held while `asked` is taken away, or a process is written as it says.
fn asked_lock(asked: &Path) -> Result<fs::File, String> {
    let path = asked.with_extension("lock");
    let open = || {
        let file = fs::File::create(&path)?;
        file.lock()?;
        Ok(file)
    };
    open().map_err(|e: std::io::Error| format!("{}: {e}", path.display()))
}

/// Starts the project's `land.preview` in `tree`, in a process that
/// outlives this one, and waits for the address it prints.
fn start(store: &Store, what: &What<'_>, line: &str, tree: &Path) -> Result<String, String> {
    let dir = folder(store);
    let absolute =
        |p: PathBuf| std::path::absolute(&p).map_err(|e| format!("{}: {e}", p.display()));
    let serve = Serve {
        line: line.to_owned(),
        item: what.item.to_owned(),
        branch: what.branch.to_owned(),
        tree: absolute(tree.to_owned())?,
        out: absolute(dir.join("out.log"))?,
        server: absolute(dir.join("server"))?,
        asked: absolute(dir.join("asked"))?,
        token: format!(
            "{} {}",
            std::process::id(),
            std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0, |since| since.as_nanos())
        ),
    };
    fs::write(&serve.out, "").map_err(|e| format!("{}: {e}", serve.out.display()))?;
    remove(&serve.server)?;
    fs::write(&serve.asked, &serve.token).map_err(|e| format!("{}: {e}", serve.asked.display()))?;
    let state = |url: Option<String>| State {
        item: what.item.to_owned(),
        branch: what.branch.to_owned(),
        patch: what.patch.clone(),
        url,
        studio: None,
    };
    write_json(store, "state.json", &state(None))?;
    let text = serde_json::to_string(&serve).map_err(|e| e.to_string())?;
    detach::launch(&[(SERVE, &text)])?;
    let limits = shuyi_crew::deadline::get();
    let began = Instant::now();
    let mut ran = false;
    loop {
        // Before the output: what a command that ended printed is all there.
        let runs = serve.server.exists();
        ran |= runs;
        let out = fs::read_to_string(&serve.out).unwrap_or_default();
        if let Some(found) = out.lines().find_map(address) {
            let url = found?;
            write_json(store, "state.json", &state(Some(url.clone())))?;
            return Ok(url);
        }
        if shuyi_crew::deadline::is_cut() {
            return Err(shuyi_crew::deadline::cut("the wait for `land.preview`"));
        }
        let gone = ran && !runs || !ran && began.elapsed().as_secs() > limits.command;
        if gone || began.elapsed().as_secs() > limits.checks.min(COMING_UP) {
            let how = if gone { "ended" } else { "still runs" };
            return Err(format!(
                "`land.preview` (`{line}`) {how}, and printed no address; its output is in {}",
                dir.join("err.log").display()
            ));
        }
        std::thread::sleep(LOOK);
    }
}

/// Where an artifact of the user's own is.
const ARTIFACT: &str = "https://claude.ai/";

/// The address the line `line` of a preview's output gives, `None` for any
/// other line; an error for one that others could open.
fn address(line: &str) -> Option<Result<String, String>> {
    let line = line.trim();
    let (private, url) = line
        .strip_prefix("private ")
        .map_or((false, line), |rest| (true, rest.trim()));
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let is_port = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let local = ["localhost:", "127.0.0.1:", "[::1]:"]
        .iter()
        .any(|h| host.strip_prefix(h).is_some_and(is_port));
    let plain = !url.contains(|c: char| c.is_whitespace() || c.is_control());
    let artifact = private && url.starts_with(ARTIFACT);
    Some(if plain && (local || artifact) {
        Ok(url.to_owned())
    } else {
        Err(format!(
            "`land.preview` gave the address {url:?}, which others may open: only `http://localhost:<port>`, or `private https://claude.ai/...` for an artifact of the user's own, is shown"
        ))
    })
}

/// Whether this process was started to run a preview's command.
pub fn serves() -> bool {
    std::env::var_os(SERVE).is_some()
}

/// A preview's process: runs the project's command until it ends, or
/// [`put_back`] stops them both.
pub fn serve() -> ExitCode {
    let run = || -> Result<(), String> {
        let text = std::env::var(SERVE).map_err(|e| e.to_string())?;
        let serve: Serve = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let create = |p: &Path| fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()));
        let out = create(&serve.out)?;
        let err = create(&serve.out.with_file_name("err.log"))?;
        if !serve.publish()? {
            return Ok(());
        }
        let command = ProjectCommand::new(
            "land.preview",
            &serve.line,
            &[("{item}", &serve.item), ("{branch}", &serve.branch)],
        );
        // It serves until it is taken down, or for UP.
        let ended = shuyi_crew::deadline::status(
            command
                .shell()
                .current_dir(&serve.tree)
                .env_remove(SERVE)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err),
            UP,
            "`land.preview`",
        );
        remove(&serve.server)?;
        ended.map(|_| ())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// The process that runs a preview's command, while it lives: its id and
/// its start.
fn running(store: &Store) -> Option<(u32, u64)> {
    let text = fs::read_to_string(folder(store).join("server")).ok()?;
    let (pid, at) = text.split_once(' ')?;
    let (pid, at) = (pid.parse().ok()?, at.trim().parse().ok()?);
    process::alive(pid, at).then_some((pid, at))
}

/// Puts back what `state` changed and stops what it started. Run again
/// after a crash in it, it ends the same.
fn put_back(root: &Path, store: &Store, state: &State) -> Result<(), String> {
    let _own = shuyi_crew::deadline::alone();
    let dir = folder(store);
    if let Some(swap) = &state.studio {
        // The chat's folder may be gone with its chat.
        if swap.folder.exists() {
            for path in &swap.saved {
                put(&dir.join("main").join(path), &swap.folder.join(path))?;
            }
            for path in &swap.added {
                remove(&swap.folder.join(path))?;
            }
        }
    } else {
        let server = dir.join("server");
        // First: what hasn't started by now never does ([`Serve::publish`]).
        let asked = dir.join("asked");
        if asked.exists() {
            let _one = asked_lock(&asked)?;
            remove(&asked)?;
        }
        if let Some((pid, at)) = running(store)
            && !shuyi_crew::deadline::stop_tree(pid, at)
        {
            return Err(format!("the preview's process {pid} can't be stopped"));
        }
        remove(&server)?;
    }
    drop_tree(root, &dir.join("tree"))?;
    remove(&dir.join("state.json"))
}

/// Takes down what `state` says is shown, and journals it, `why`.
fn take_down(root: &Path, store: &Store, state: &State, why: &str) -> Result<(), String> {
    let _own = shuyi_crew::deadline::alone();
    put_back(root, store, state)?;
    note(
        root,
        store,
        Kind::Preview {
            item: state.item.clone(),
            item_branch: state.branch.clone(),
            action: "restored".to_owned(),
            patch: state.patch.clone(),
            url: None,
            why: Some(why.to_owned()),
        },
    )
}

/// The user's yes to `item`: what is shown of it is taken down, and it
/// keeps its turn until it merged.
pub fn signed(root: &Path, store: &Store, item: &str) -> Result<(), String> {
    if State::read(store)?.is_none_or(|s| s.item != item) {
        return Ok(());
    }
    let _turn = turn(store, item)?;
    match State::read(store)?.filter(|s| s.item == item) {
        Some(state) => take_down(root, store, &state, SIGNED),
        None => Ok(()),
    }
}

/// The patch of `item` the user looks at now, if it is shown.
pub fn seen(store: &Store, item: &str) -> Result<Option<String>, String> {
    Ok(State::read(store)?
        .filter(|s| s.item == item)
        .map(|s| s.patch))
}

/// Takes down a preview whose item's turn is over, or that a call which
/// ended before its time left half loaded, then shows the next item that
/// waits, where items land side by side. What there is to say; it never
/// fails its caller. With nothing shown and nobody waiting it only reads
/// the journal.
pub fn settle(root: &Path, config: &Config, store: &Store) -> Vec<String> {
    match settled(root, config, store) {
        Ok(notes) => notes,
        Err(why) => vec![format!("warning: the preview wasn't settled: {why}")],
    }
}

fn settled(root: &Path, config: &Config, store: &Store) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let mut events = store.events()?;
    if State::read(store)?.is_none() && waiting(&events).is_empty() {
        return Ok(notes);
    }
    {
        let Some(_turn) = store.try_preview(&holder(""))? else {
            // Another call is at it.
            return Ok(notes);
        };
        events = store.events()?;
        if let Some(state) = State::read(store)?
            && let Some(why) = over(&events, store, &state)
        {
            take_down(root, store, &state, why)?;
            if why == ENDED {
                // Said to the conductor: the user's link is dead.
                let kind = Kind::Preview {
                    item: state.item.clone(),
                    item_branch: state.branch.clone(),
                    action: "none".to_owned(),
                    patch: state.patch.clone(),
                    url: None,
                    why: Some(format!("{ENDED}; landing it again shows it anew")),
                };
                note(root, store, kind)?;
            }
            notes.push(format!("{}'s change is no longer shown: {why}", state.item));
            events = store.events()?;
        }
    }
    if !config.land.side_by_side() || busy(&events, store).is_some() {
        return Ok(notes);
    }
    for item in waiting(&events) {
        let Some(branch) = last(&events, &item).map(|l| l.branch.to_owned()) else {
            continue;
        };
        let onto = land::onto(root, config)?;
        let what = What::of(root, &onto, &item, &branch)?;
        // Not green any more: its worker's to fix, and looked at again.
        if matches!(ready(root, store, &onto, &what)?, Turn::Not(_)) {
            continue;
        }
        let shown = match show(root, store, &onto, &what) {
            Ok(shown) => shown,
            // Its watcher ends: the next one's pass shows it.
            Err(_) if shuyi_crew::deadline::is_cut() => break,
            Err(why) => {
                // Journaled, so that no later pass tries it over and over.
                journal(root, store, &what, "none", None, Some(why.clone()))?;
                Shown::Nothing(why)
            }
        };
        match &shown {
            Shown::Loaded(url) => {
                notes.push(loaded_line(&item, url.as_deref()));
                break;
            }
            Shown::Waiting(_) => break,
            _ => notes.push(held(&item, &shown)),
        }
    }
    Ok(notes)
}

/// Why what `state` says is shown is to be taken down, if it is.
fn over(events: &[Event], store: &Store, state: &State) -> Option<&'static str> {
    let l = last(events, &state.item);
    let Some(l) = l.filter(|l| l.action == "loaded" && l.patch == state.patch) else {
        return Some("it was left half done");
    };
    let is_signed = events[l.at..].iter().any(|e| {
        matches!(&e.kind, Kind::SignOff { item, patch }
            if *item == state.item && *patch == state.patch)
    });
    if is_signed {
        return Some(SIGNED);
    }
    if busy(events, store).as_deref() != Some(state.item.as_str()) {
        return Some("its turn is over");
    }
    // An artifact's command ends once it is built; a server's address is
    // dead without it.
    let served = state
        .url
        .as_deref()
        .is_some_and(|url| !url.starts_with(ARTIFACT));
    (served && running(store).is_none()).then_some(ENDED)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticket 0291: a preview put back before its process said where it is
    /// never starts its command, however late that process comes.
    #[test]
    fn a_preview_put_back_before_its_process_came_never_starts() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-asked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let of = |token: &str| Serve {
            line: String::new(),
            item: String::new(),
            branch: String::new(),
            tree: dir.clone(),
            out: dir.join("out.log"),
            server: dir.join("server"),
            asked: dir.join("asked"),
            token: token.to_owned(),
        };
        let (old, new) = (of("1"), of("2"));
        assert_eq!(old.publish(), Ok(false), "it was put back");
        assert!(!old.server.exists());
        // The next preview is none of the old process's.
        fs::write(&new.asked, &new.token).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(old.publish(), Ok(false));
        assert_eq!(new.publish(), Ok(true));
        assert!(new.server.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_an_address_of_the_users_own_is_shown() {
        for ok in [
            "http://localhost:8080",
            "http://127.0.0.1:3000/a?b=c",
            "  http://[::1]:5/  ",
            "private https://claude.ai/code/artifact/1",
        ] {
            let url = ok.trim().trim_start_matches("private ");
            assert_eq!(address(ok), Some(Ok(url.to_owned())), "{ok}");
        }
        for never in [
            "http://0.0.0.0:8080",
            "http://localhost",
            "http://localhost:80@example.com/",
            "http://localhost.example.com:80",
            "https://claude.ai/code/artifact/1",
            "private https://example.com/",
            "private https://claude.ai.example.com/",
            "public https://claude.ai/code/artifact/1",
        ] {
            let said = address(never);
            assert!(
                said.is_none()
                    || matches!(&said, Some(Err(why)) if why.contains("others may open")),
                "{never}: {said:?}"
            );
        }
        assert_eq!(address("listening"), None);
    }

    #[test]
    fn the_arguments_are_checked() {
        let show = |i: &str| Some(Ok(Args::Show(i.to_owned())));
        assert_eq!(parse(&["preview", "0001"]), show("0001"));
        assert_eq!(parse(&["preview", "--restore"]), Some(Ok(Args::Restore)));
        assert!(matches!(
            parse(&["preview", "--decline", "0001", "--why", "too dark"]),
            Some(Ok(Args::Decline { .. }))
        ));
        for bad in [
            &["preview"][..],
            &["preview", "--decline", "0001"],
            &["preview", "--decline", "0001", "--why", " "],
            &["preview", "0001", "--public"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
        assert_eq!(parse(&["plan"]), None);
    }
}
