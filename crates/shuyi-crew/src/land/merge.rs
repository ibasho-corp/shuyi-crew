//! `land`'s merge of the pull request it pushed (ticket 0131,
//! `docs/land.md`, *Merging a green pull request*), only where the target's
//! `shuyi-crew.ron` names `land.merge`.
//!
//! `land` decides, in the call that merges: the item is a run's, waits for no
//! sign-off, isn't paused and doesn't change `shuyi-crew.ron`, its pull request is
//! open and no draft (`land.pr_state`, or GitHub's own word), and it can be merged now
//! (`land.pr_ready`). Then it runs the project's command, once, and looks
//! at what came of it. Nothing is left for the host to merge later.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use shuyi_crew_plan::Lock;

use super::{
    Brought, Held, LAND_REF, Lander, PR_STATE_TIME, STOPPED, TAIL, Took, branch_name, brought,
    capture, changes_config, exited, fetch_main, free_landed, is_ancestor, pr_answer, pr_said,
    sleep,
};
use crate::config::{self, Config};
use crate::pull::Reader;
use crate::ready::{self, Ready};
use crate::run::ProjectCommand;
use crate::store::{Kind, Store, Writer, open_starts, paused, start_item};
use crate::{course, git, refs, refusal};

/// How many times the pull request is looked at after a merge command that
/// ended well: a host may show its merge a moment later.
const LOOKS: u32 = 3;

/// Between two of those looks.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// Why the pull request isn't merged by this call.
enum Hold {
    /// It waits for a person, or a fix: the landing ended well.
    Waits(String),
    /// Its merge is the user's: the landing ended well (ticket 0304).
    Users(String),
    /// Its checks have not ended: `land` runs again then (exit 3).
    Pending(String),
    /// Its checks depend on what merged since: `land` run again takes the
    /// base in, and they run again (exit 3, ticket 0212).
    Behind(String),
    /// Another landing merges: the refusal's text, its `land-queued`
    /// written (exit 3).
    Queued(String),
}

/// How the merge command ended.
enum Merged {
    Done,
    /// It isn't merged: why, and the command's output.
    Refused(String, String),
    /// The command ran, and whether it merged can't be read: why, and its
    /// output.
    Unknown(String, String),
}

/// Settles an earlier merge of `item` that `land` ran and couldn't see the
/// end of, was cut off in, or read as refused too early: where the pull request of `branch`
/// is merged now, with the branch at `head`, the commit last pushed for it,
/// its `merge-done` is written and nothing is landed again. Whether it was.
pub(super) fn settled(
    root: &Path,
    config: &Config,
    store: &Store,
    item: &str,
    branch: &str,
    head: &str,
) -> Result<bool, String> {
    if config.land.merge.is_none() {
        return Ok(false);
    }
    let mut open = false;
    let mut pushed = None;
    for event in &store.events()? {
        match &event.kind {
            Kind::LandStep {
                item: i,
                step,
                ok: true,
                commit,
                ..
            } if i == item && step == "push" => {
                // No merge event after it: `land` was cut off in its merge.
                pushed.clone_from(commit);
                open = true;
            }
            Kind::MergeRefused {
                item: i,
                item_branch,
                ..
            }
            | Kind::MergeUnknown {
                item: i,
                item_branch,
                ..
            } if i == item && item_branch == branch => open = true,
            Kind::MergeDone {
                item: i,
                item_branch,
                ..
            }
            | Kind::MergeHeld {
                item: i,
                item_branch,
                ..
            } if i == item && item_branch == branch => open = false,
            _ => {}
        }
    }
    if !open || pushed.as_deref() != Some(head) || !branch_name(branch) {
        return Ok(false);
    }
    let limit = Instant::now() + PR_STATE_TIME;
    // One that can't be read settles nothing: the landing goes on, and its
    // own look says why.
    // A merge that isn't shown to have `head` may be an earlier push's.
    let merged = pr_said(root, config, branch, limit).is_ok_and(|out| {
        let (word, at) = pr_answer(&out);
        word == "merged" && not_shown(root, config, head, at.as_deref()).is_none()
    });
    if merged {
        done(root, config, store, item, branch, head);
    }
    Ok(merged)
}

/// Why a pull request said merged, at the commit `at` when the host names
/// it, isn't shown to have merged `head` (ticket 0252): `None` when `at` has
/// it, or, with no `at`, when `main` does, its commit or its tree.
fn not_shown(root: &Path, config: &Config, head: &str, at: Option<&str>) -> Option<Merged> {
    let output = String::new();
    let Some(at) = at else {
        let main = format!("{}/{}", refs::REMOTE, config.land.main);
        let shown =
            fetch_main(root, &config.land.main).is_ok() && commit_on(root, &main, head).is_some();
        return (!shown).then(|| {
            let why = format!(
                "its pull request is merged, but {} names no merged commit and `{main}` doesn't show {head}",
                Reader::of(root, config).name()
            );
            Merged::Unknown(why, output)
        });
    };
    let brought = brought(root, head, at);
    let why = format!(
        "its pull request is merged, but {}",
        brought.kept(at, head)?
    );
    Some(match brought {
        Brought::Unread(_) => Merged::Unknown(why, output),
        _ => Merged::Refused(why, output),
    })
}

/// After the merge of `item`'s pull request, `head` its commit: its event,
/// and, where items land one after the other, the land lock let go of by
/// the rule of any merge. The item is on `main`: nothing here fails.
fn done(root: &Path, config: &Config, store: &Store, item: &str, branch: &str, head: &str) {
    let main = &config.land.main;
    let commit = fetch_main(root, main)
        .ok()
        .and_then(|()| commit_on(root, &format!("{}/{main}", refs::REMOTE), head));
    let at = commit
        .as_deref()
        .map_or_else(String::new, |c| format!(" at {c}"));
    println!("merged {item} ({branch}) into {main}{at}");
    let written = store.lock().and_then(|lock| {
        lock.append(
            Kind::MergeDone {
                item: item.to_owned(),
                item_branch: branch.to_owned(),
                commit,
            },
            &Writer::here(root),
        )
    });
    if let Err(why) = written {
        eprintln!("shuyi-crew: warning: {item} is merged, but the journal didn't record it: {why}");
    }
    match free_landed(root, config, store, &BTreeSet::from([branch.to_owned()])) {
        Ok(Some(said)) => eprintln!("shuyi-crew: {said}"),
        Ok(None) => {}
        Err(why) => eprintln!(
            "shuyi-crew: warning: {item}'s land lock wasn't let go of; the next `land` does it: {why}"
        ),
    }
    // The runs that wait on it hear it now, a merge found late too (ticket
    // 3752).
    crate::landed::sweep(root, config);
}

/// The commit of `main` (a remote branch) that brought in `head`: the first
/// since with its tree (a squash, a rebase or a merge), or `head` itself.
/// `None` when git shows none.
fn commit_on(root: &Path, main: &str, head: &str) -> Option<String> {
    let tree = git::text(root, &["rev-parse", &format!("{head}^{{tree}}")]).ok()?;
    let range = format!("{head}..{main}");
    let log = git::text(
        root,
        &[
            "log",
            "--first-parent",
            "--reverse",
            "--format=%H %T",
            &range,
        ],
    )
    .ok()?;
    log.lines()
        .filter_map(|l| l.trim().split_once(' '))
        .find(|(_, t)| *t == tree)
        .map(|(commit, _)| commit.to_owned())
        .or_else(|| is_ancestor(root, head, main).then(|| head.to_owned()))
}

impl Lander<'_> {
    /// Merges the pull request of the branch this landing pushed, where the
    /// project has `land` do it: how the landing ends. An error is a merge
    /// that failed (exit 1), or a refusal to run again later (exit 3).
    pub(super) fn merge_pull_request(
        &mut self,
        every: Duration,
        wait: Option<Duration>,
    ) -> Result<ExitCode, String> {
        let Some(line) = self.config.land.merge.clone() else {
            return Ok(ExitCode::SUCCESS);
        };
        let item = self.item;
        let held = match self.hold(every, wait) {
            Ok(held) => held,
            Err(why) => {
                // Not known to be free to merge, so it isn't: said, and the
                // landing fails, since a rerun may well merge it.
                self.merge_held(&why);
                self.unlock("merge held");
                return Err(format!("{item} is pushed, but not merged: {why}"));
            }
        };
        match held {
            Some(Hold::Queued(text)) => return Err(refusal::text(&text)),
            Some(Hold::Users(why)) => {
                self.merge_held_for(&why, true);
                self.unlock("merge held");
                println!("{item} isn't merged by `land`: {why}");
                return Ok(ExitCode::SUCCESS);
            }
            Some(Hold::Waits(why)) => {
                self.merge_held(&why);
                self.unlock("merge held");
                println!("{item} isn't merged by `land`: {why}");
                return Ok(ExitCode::SUCCESS);
            }
            Some(Hold::Pending(why)) => {
                self.merge_held(&why);
                self.unlock("merge held");
                return Err(refusal::text(&format!(
                    "{item} is pushed, and not merged yet: {why}\nrun `shuyi-crew land {item}` again when its pull request's checks have ended"
                )));
            }
            Some(Hold::Behind(why)) => {
                self.merge_held(&why);
                self.unlock("merge held");
                return Err(refusal::text(&format!(
                    "{item} is pushed, and not merged: {why}\nrun `shuyi-crew land {item}` again: it takes the base in, and its checks run again"
                )));
            }
            None => {}
        }
        match self.merge_now(&line) {
            Merged::Done => {
                let at = self.at.as_deref().unwrap_or_default();
                done(self.root, &self.config, self.store, item, &self.branch, at);
                self.unlock("merged");
                Ok(ExitCode::SUCCESS)
            }
            Merged::Refused(why, output) => {
                self.recorded(self.note(Kind::MergeRefused {
                    item: item.to_owned(),
                    item_branch: self.branch.clone(),
                    why: why.clone(),
                }));
                self.unlock("merge refused");
                Err(ended_badly(
                    &format!("{item} is pushed, but its merge failed: {why}"),
                    &output,
                    "its pull request is left as it is: fix what failed and land it again, or the user merges it",
                ))
            }
            Merged::Unknown(why, output) => {
                self.recorded(self.note(Kind::MergeUnknown {
                    item: item.to_owned(),
                    item_branch: self.branch.clone(),
                    why: why.clone(),
                }));
                self.unlock("merge unknown");
                Err(ended_badly(
                    &format!("{item} is pushed, and whether it merged isn't known: {why}"),
                    &output,
                    &format!(
                        "run `shuyi-crew land {item}` again: it reads the pull request's state first, and merges only what isn't merged"
                    ),
                ))
            }
        }
    }

    /// What keeps the pull request from being merged now, `None` when
    /// nothing does: the land lock is held then, side by side too (ticket
    /// 0211), so two landings never merge at once.
    fn hold(&mut self, every: Duration, wait: Option<Duration>) -> Result<Option<Hold>, String> {
        let waits = |why: String| Ok(Some(Hold::Waits(why)));
        if !self.is_a_runs()? {
            return Ok(Some(Hold::Users(format!(
                "no run of Shuyi Crew's started {} on `{}`: the user merges it",
                self.item, self.branch
            ))));
        }
        if self.signs_off()? {
            return waits(
                "the user signs off its result first: once its checks are green, `land` run \
                 again shows it to them"
                    .to_owned(),
            );
        }
        if let Some(why) = self.is_paused()? {
            return waits(why);
        }
        let head = self.at.clone().unwrap_or_default();
        // From where it left `main`: it may be as pushed, on an older one
        // (ticket 0212).
        let fork = self.known.merge_base(self.root, &self.onto, &head)?;
        if changes_config(self.root, &fork, &head)? {
            return Ok(Some(Hold::Users(format!(
                "it changes `{}`, which says what every landing runs: the user merges it",
                config::FILE
            ))));
        }
        if !branch_name(&self.branch) {
            return waits(format!(
                "`{}` isn't a plain branch name, so the project's commands aren't asked about it",
                self.branch
            ));
        }
        if let Some(why) = self.not_open() {
            return waits(why);
        }
        if self.held.is_none() {
            match self.take(Lock::Ref, every, wait) {
                Ok(Took::Taken) => {
                    // The wait may have been long: a draft, or an item
                    // paused, since then is never merged.
                    if let Some(why) = self.not_open() {
                        return waits(why);
                    }
                    if let Some(why) = self.is_paused()? {
                        return waits(why);
                    }
                }
                Ok(Took::Queued(text)) => return Ok(Some(Hold::Queued(text))),
                Err(failure) => return Err(failure.why),
            }
        }
        // What is found ready is what this landing pushed and judged. A
        // commit pushed after this look isn't merged: the command is given
        // the one judged.
        let on_origin = refs::listed(self.root, &format!("refs/heads/{}", self.branch))?;
        if on_origin.as_deref() != Some(head.as_str()) {
            return waits(format!(
                "`{}` on {} isn't at the commit this landing pushed any more: land it again",
                self.branch,
                refs::REMOTE
            ));
        }
        // Last, so that feedback given meanwhile is seen up to the merge
        // (ticket 0132).
        match ready::now(self.root, &self.config, &self.branch) {
            Ready::Yes => {}
            Ready::Pending(why) => return Ok(Some(Hold::Pending(why))),
            Ready::Behind(why) => return Ok(Some(Hold::Behind(why))),
            Ready::No(why) => return waits(why),
        }
        if STOPPED.load(Ordering::SeqCst) {
            return Err("stopped".to_owned());
        }
        Ok(None)
    }

    /// Why the pull request isn't one to merge, by its state now: `None`
    /// for an open one that is no draft.
    fn not_open(&self) -> Option<String> {
        let word = match self.pr_now() {
            Ok((word, _)) => word,
            Err(why) => return Some(format!("its pull request's state can't be read: {why}")),
        };
        Some(match word.as_str() {
            "open" => return None,
            "draft" => "its pull request is a draft: it waits for what its `Waits on:` line \
                        names, or for the user"
                .to_owned(),
            "merged" => "its pull request is merged already".to_owned(),
            "closed" => "its pull request is closed".to_owned(),
            _ => format!(
                "it has no open pull request ({} printed `{word}`): open one, then land it again",
                Reader::of(self.root, &self.config).name()
            ),
        })
    }

    /// Whether the journal has a start of the item on this branch: only a
    /// run of Shuyi Crew's is merged by it.
    fn is_a_runs(&self) -> Result<bool, String> {
        Ok(self.store.events()?.iter().any(|e| {
            start_item(e).is_some_and(|i| i == self.item)
                && e.branch.as_deref() == Some(self.branch.as_str())
        }))
    }

    /// Why the item isn't merged while the user has its open run paused
    /// (ticket 0130).
    fn is_paused(&self) -> Result<Option<String>, String> {
        let events = self.store.events()?;
        let is = open_starts(&events)
            .into_iter()
            .any(|s| start_item(s).is_some_and(|i| i == self.item) && paused(&events, s).is_some());
        Ok(is.then(|| {
            format!(
                "it is paused: resume it (`shuyi-crew journal resume {}`), then land it again",
                self.item
            )
        }))
    }

    /// Whether the target's listing marks the item for the user's sign-off,
    /// and what was pushed isn't signed off (ticket 0166).
    fn signs_off(&self) -> Result<bool, String> {
        let head = self.at.as_deref().unwrap_or_default();
        let patch = crate::patch::identity(self.root, &self.onto, head)?;
        if course::signed_off(&self.store.events()?, self.item) == Some(patch) {
            return Ok(false);
        }
        course::signs_off(self.root, &self.config, self.item)
    }

    /// What the project's [`Reader`] says of the branch ([`pr_answer`]).
    fn pr_now(&self) -> Result<(String, Option<String>), String> {
        let limit = Instant::now() + PR_STATE_TIME;
        pr_said(self.root, &self.config, &self.branch, limit).map(|out| pr_answer(&out))
    }

    /// Runs the project's merge command, once, and says whether the pull
    /// request is merged, by its state and never by the command's exit
    /// alone: one that ended well with it still open only left a merge for
    /// later, which is no merge, and one that failed may have merged it.
    fn merge_now(&self, line: &str) -> Merged {
        let head = self.at.as_deref().unwrap_or_default();
        let command = ProjectCommand::new(
            "land.merge",
            line,
            &[
                ("{branch}", self.branch.as_str()),
                ("{item}", self.item),
                // What was judged: the command merges nothing else.
                ("{head}", head),
            ],
        );
        let log = self.logs.join("merge.log");
        if let Err(e) = fs::write(&log, "") {
            return Merged::Refused(format!("{}: {e}", log.display()), String::new());
        }
        eprintln!("shuyi-crew: merge: {}", command.line);
        let (how, output) = match capture(self.root, &command, None, Some(&log), None) {
            Ok(ran) => {
                let output = String::from_utf8_lossy(&ran.all).into_owned();
                let failed = format!("{} {}", command.name(), exited(ran.status));
                ((!ran.status.success()).then_some(failed), output)
            }
            Err(why) => (Some(why), String::new()),
        };
        let mut said = self.pr_now();
        for _ in 1..LOOKS {
            if matches!(&said, Ok((word, _)) if word == "merged") || sleep(LOOK_AGAIN).is_err() {
                break;
            }
            said = self.pr_now();
        }
        // A merge of an earlier push isn't this one's (ticket 0252). A
        // command that ended well, given the commit to merge, did merge it
        // where the host names none.
        if let Ok((word, at)) = &said
            && word == "merged"
            && (at.is_some() || how.is_some())
            && let Some(not) = not_shown(self.root, &self.config, head, at.as_deref())
        {
            return match not {
                Merged::Unknown(why, _) => Merged::Unknown(why, output),
                Merged::Refused(why, _) => Merged::Refused(why, output),
                Merged::Done => Merged::Done,
            };
        }
        let said = said.map(|(word, _)| word);
        match (said.as_deref(), how) {
            (Ok("merged"), None) => Merged::Done,
            (Ok("merged"), Some(why)) => {
                eprintln!("shuyi-crew: {why}, but the pull request is merged");
                Merged::Done
            }
            (Ok("open" | "draft" | "closed"), Some(why)) => Merged::Refused(why, output),
            (Ok(word @ ("open" | "draft" | "closed")), None) => Merged::Refused(
                format!("the merge command returned without merging: its pull request is `{word}`"),
                output,
            ),
            (said, how) => {
                let how = how.unwrap_or_else(|| "the merge command ended well".to_owned());
                let state = match said {
                    Ok(word) => {
                        let reader = Reader::of(self.root, &self.config);
                        format!("{} printed `{word}`", reader.name())
                    }
                    Err(why) => why.to_owned(),
                };
                Merged::Unknown(
                    format!("{how}, and its state can't be read: {state}"),
                    output,
                )
            }
        }
    }

    fn merge_held(&self, why: &str) {
        self.merge_held_for(why, false);
    }

    /// [`Self::merge_held`]; `user`, whether the merge is the user's.
    fn merge_held_for(&self, why: &str, user: bool) {
        self.recorded(self.note(Kind::MergeHeld {
            item: self.item.to_owned(),
            item_branch: self.branch.clone(),
            why: why.to_owned(),
            user,
        }));
    }

    /// Lets go of the lock the merge took side by side (`why`). Where items
    /// land one after the other, the pushed lock stays until the pull
    /// request merges or closes.
    fn unlock(&mut self, why: &str) {
        if !self.config.land.side_by_side() {
            return;
        }
        let Some(Held::Ref(commit)) = self.held.take() else {
            return;
        };
        if let Err(e) = refs::delete(self.root, LAND_REF, &commit) {
            self.kept(why);
            eprintln!(
                "shuyi-crew: warning: the land lock of {} wasn't let go of; the next `land` on this machine does it: {e}",
                self.item
            );
            return;
        }
        self.recorded(if why == "merged" {
            self.lock_event(self.item, Lock::Ref, "release", why)
        } else {
            self.released(self.item, &self.branch, Some(&self.attempt), why)
        });
    }
}

/// The error of a merge that didn't end merged: `what`, the command's last
/// lines, and what is `left` to do.
fn ended_badly(what: &str, output: &str, left: &str) -> String {
    let mut out = what.to_owned();
    let lines: Vec<&str> = output.lines().collect();
    if !lines.is_empty() {
        let last = &lines[lines.len().saturating_sub(TAIL)..];
        out.push_str("\n--- its output, the last lines ---\n");
        out.push_str(&last.join("\n"));
        out.push_str("\n---");
    }
    out.push('\n');
    out.push_str(left);
    out
}
