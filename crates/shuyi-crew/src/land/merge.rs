//! `land`'s merge of the pull request it pushed (ticket 0131,
//! `docs/land.md`, *Merging a green pull request*), only where the target's
//! `shuyi-crew.ron` names `land.merge`.
//!
//! `land` decides, in the call that merges: the item is a run's, no
//! sign-off item and no change to `shuyi-crew.ron`, its pull request is
//! open and no draft (`land.pr_state`), and it can be merged now
//! (`land.pr_ready`). Then it runs the project's command, once, and looks
//! at what came of it. Nothing is left for the host to merge later.

use std::collections::BTreeSet;
use std::fs;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use shuyi_crew::answers::HumanV1;
use shuyi_crew_plan::Lock;

use super::{
    Held, LAND_REF, Lander, PR_STATE_TIME, STOPPED, TAIL, Took, branch_name, capture,
    changes_config, exited, fetch_main, free_landed, pr_said, sleep,
};
use crate::ready::{self, Ready};
use crate::run::ProjectCommand;
use crate::store::{Kind, start_item};
use crate::{config, course, git, refs, refusal};

/// How many times the pull request is looked at after a merge command that
/// ended well: a host may show its merge a moment later.
const LOOKS: u32 = 3;

/// Between two of those looks.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// Why the pull request isn't merged by this call.
enum Hold {
    /// It waits for a person, or a fix: the landing ended well.
    Waits(String),
    /// Its checks have not ended: `land` runs again then (exit 3).
    Pending(String),
    /// Another landing merges: the refusal's text, its `land-queued`
    /// written (exit 3).
    Queued(String),
}

/// How the merge command ended.
enum Merged {
    Done,
    /// Why not, and the command's output, when it is of use.
    Refused(String, Option<String>),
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
            None => {}
        }
        match self.merge_now(&line) {
            Merged::Done => {
                self.merge_done();
                Ok(ExitCode::SUCCESS)
            }
            Merged::Refused(why, output) => {
                self.recorded(self.note(Kind::MergeRefused {
                    item: item.to_owned(),
                    item_branch: self.branch.clone(),
                    why: why.clone(),
                }));
                self.unlock("merge refused");
                Err(self.refused_text(&why, output.as_deref()))
            }
        }
    }

    /// What keeps the pull request from being merged now, `None` when
    /// nothing does: the land lock is held then, side by side too (ticket
    /// 0211), so two landings never merge at once.
    fn hold(&mut self, every: Duration, wait: Option<Duration>) -> Result<Option<Hold>, String> {
        let waits = |why: String| Ok(Some(Hold::Waits(why)));
        if !self.is_a_runs()? {
            return waits(format!(
                "no run of Shuyi Crew's started {} on `{}`: the user merges it",
                self.item, self.branch
            ));
        }
        if self.signs_off()? {
            return waits(
                "the user signs off its result, so the user merges its pull request".to_owned(),
            );
        }
        let head = self.at.clone().unwrap_or_default();
        if changes_config(self.root, &self.onto, &head)? {
            return waits(format!(
                "it changes `{}`, which says what every landing runs: the user merges it",
                config::FILE
            ));
        }
        if !branch_name(&self.branch) {
            return waits(format!(
                "`{}` isn't a plain branch name, so the project's commands aren't asked about it",
                self.branch
            ));
        }
        match self.pr_word_now() {
            Ok(word) => match word.as_str() {
                "open" => {}
                "draft" => {
                    return waits(
                        "its pull request is a draft: it waits for what its `Waits on:` line names, or for the user".to_owned(),
                    );
                }
                "merged" => return waits("its pull request is merged already".to_owned()),
                "closed" => return waits("its pull request is closed".to_owned()),
                _ => {
                    return waits(format!(
                        "it has no open pull request (`land.pr_state` printed `{word}`): open one, then land it again"
                    ));
                }
            },
            Err(why) => return waits(format!("its pull request's state can't be read: {why}")),
        }
        if self.held.is_none() {
            match self.take(Lock::Ref, every, wait) {
                Ok(Took::Taken) => {}
                Ok(Took::Queued(text)) => return Ok(Some(Hold::Queued(text))),
                Err(failure) => return Err(failure.why),
            }
        }
        match ready::now(self.root, &self.config, &self.branch) {
            Ready::Yes => {}
            Ready::Pending(why) => return Ok(Some(Hold::Pending(why))),
            Ready::No(why) => return waits(why),
        }
        // What was found ready is what this landing pushed and judged,
        // never a commit pushed meanwhile.
        let on_origin = refs::listed(self.root, &format!("refs/heads/{}", self.branch))?;
        if on_origin.as_deref() != Some(head.as_str()) {
            return waits(format!(
                "`{}` on {} isn't at the commit this landing pushed any more: land it again",
                self.branch,
                refs::REMOTE
            ));
        }
        if STOPPED.load(Ordering::SeqCst) {
            return Err("stopped".to_owned());
        }
        Ok(None)
    }

    /// Whether the journal has a start of the item on this branch: only a
    /// run of Shuyi Crew's is merged by it.
    fn is_a_runs(&self) -> Result<bool, String> {
        Ok(self.store.events()?.iter().any(|e| {
            start_item(e).is_some_and(|i| i == self.item)
                && e.branch.as_deref() == Some(self.branch.as_str())
        }))
    }

    /// Whether the target's listing marks the item for the user's sign-off.
    fn signs_off(&self) -> Result<bool, String> {
        Ok(course::listing(self.root, &self.config)?.is_some_and(|l| {
            l.items
                .iter()
                .any(|i| i.id == self.item && i.human == Some(HumanV1::SignOff))
        }))
    }

    /// The word `land.pr_state` says of the branch, in lower case.
    fn pr_word_now(&self) -> Result<String, String> {
        let line = self.config.land.pr_state.as_deref().unwrap_or_default();
        let limit = Instant::now() + PR_STATE_TIME;
        pr_said(self.root, line, &self.branch, limit).map(|out| out.trim().to_ascii_lowercase())
    }

    /// Runs the project's merge command, once, and says whether the pull
    /// request is merged. One that ended well with it still open only left
    /// a merge for later, which is no merge.
    fn merge_now(&self, line: &str) -> Merged {
        let command = ProjectCommand::new(
            "land.merge",
            line,
            &[("{branch}", self.branch.as_str()), ("{item}", self.item)],
        );
        let log = self.logs.join("merge.log");
        if let Err(e) = fs::write(&log, "") {
            return Merged::Refused(format!("{}: {e}", log.display()), None);
        }
        eprintln!("shuyi-crew: merge: {}", command.line);
        let ran = match capture(self.root, &command, None, Some(&log), None) {
            Ok(ran) => ran,
            Err(why) => return Merged::Refused(why, None),
        };
        let output = String::from_utf8_lossy(&ran.all).into_owned();
        if !ran.status.success() {
            let why = format!("{} {}", command.name(), exited(ran.status));
            return Merged::Refused(why, Some(output));
        }
        let mut said = self.pr_word_now();
        for _ in 1..LOOKS {
            if said.as_deref() == Ok("merged") || sleep(LOOK_AGAIN).is_err() {
                break;
            }
            said = self.pr_word_now();
        }
        let why = match said.as_deref() {
            Ok("merged") => return Merged::Done,
            Ok(word) => {
                format!("the merge command returned without merging: its pull request is `{word}`")
            }
            Err(why) => {
                format!("the merge command ended well, but whether it merged can't be read: {why}")
            }
        };
        Merged::Refused(why, Some(output))
    }

    /// After the merge: its event, and the land lock let go of by the rule
    /// of any merge. The item is on `main`: nothing here fails the landing.
    fn merge_done(&mut self) {
        let main = self.config.land.main.clone();
        let commit = match fetch_main(self.root, &main) {
            Ok(()) => self.commit_on(&format!("{}/{main}", refs::REMOTE)),
            Err(_) => None,
        };
        println!(
            "merged {} ({}) into {main}{}",
            self.item,
            self.branch,
            commit
                .as_deref()
                .map_or_else(String::new, |c| format!(" at {c}"))
        );
        self.recorded(self.note(Kind::MergeDone {
            item: self.item.to_owned(),
            item_branch: self.branch.clone(),
            commit,
        }));
        if self.config.land.side_by_side() {
            self.unlock("merged");
            return;
        }
        let branches = BTreeSet::from([self.branch.clone()]);
        match free_landed(self.root, &self.config, self.store, &branches) {
            Ok(Some(said)) => eprintln!("shuyi-crew: {said}"),
            Ok(None) => {}
            Err(why) => eprintln!(
                "shuyi-crew: warning: {}'s land lock wasn't let go of; the next `land` does it: {why}",
                self.item
            ),
        }
    }

    /// The commit of `main` (a remote branch) that brought in what this
    /// landing pushed: the first since the commit it was brought up to with
    /// its tree. `None` when git shows none.
    fn commit_on(&self, main: &str) -> Option<String> {
        let head = self.at.as_deref()?;
        let tree = git::text(self.root, &["rev-parse", &format!("{head}^{{tree}}")]).ok()?;
        let range = format!("{}..{main}", self.onto);
        let log = git::text(
            self.root,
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
    }

    fn merge_held(&self, why: &str) {
        self.recorded(self.note(Kind::MergeHeld {
            item: self.item.to_owned(),
            item_branch: self.branch.clone(),
            why: why.to_owned(),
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

    /// The error of a merge that was refused: `why`, the command's last
    /// lines, and what is left.
    fn refused_text(&self, why: &str, output: Option<&str>) -> String {
        let mut out = format!("{} is pushed, but its merge failed: {why}", self.item);
        let lines: Vec<&str> = output.unwrap_or_default().lines().collect();
        if !lines.is_empty() {
            let last = &lines[lines.len().saturating_sub(TAIL)..];
            out.push_str("\n--- its output, the last lines ---\n");
            out.push_str(&last.join("\n"));
            out.push_str("\n---");
        }
        out.push_str(
            "\nits pull request is left as it is: fix what failed and land it again, or the user merges it",
        );
        out
    }
}
