//! Landing an item (ticket 3704): the steps `shuyi-crew land` takes, in
//! order, and who may take the land lock. The program runs each step;
//! this module only says which, so every case is a unit test.
//!
//! One lander at a time holds the land lock, from before the rebase until
//! the item is on `main`, so the next item rebases on a `main` that has
//! it (Shuyi Engine's ADR-0187 §1). A project whose host runs its checks
//! ([`Land::host_checks`], ticket 0211) takes no lock: a landing only
//! pushes the item's own branch, so any number run side by side.
//! Otherwise:
//!
//! - a project that lands by pull request (Shuyi Engine) holds the shared
//!   ref `refs/shuyi-crew/land` on `origin`, so landers in two clones
//!   exclude each other. Its lander pushes the item's branch and stops;
//!   the lock is held until the pull request merges or closes;
//! - a project that lands on its local `main` (a game) holds `land.lock`
//!   in the store, a file the system locks, and lets go once the item is
//!   merged.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

/// How a project lands an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Target {
    /// It merges the item into its local `main`, with or without a remote.
    #[default]
    LocalMain,
    /// It pushes the item's branch for its pull request; the pull
    /// request's merge puts it on `origin`'s `main`.
    PullRequest,
}

/// What a project says of landing: where to, and which of `land`'s
/// commands its `shuyi-crew.ron` names ([`Command::Renumber`],
/// [`Command::Regenerate`], [`Command::Bless`], [`Command::Checks`]; the
/// order they are given in doesn't matter).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Land {
    /// Where an item lands.
    pub target: Target,
    /// The project's host runs its checks on each pull request, so items
    /// land side by side (ticket 0211). Only by pull request: a landing on
    /// a local `main` ignores it.
    pub host_checks: bool,
    /// The commands named.
    pub named: Vec<Command>,
}

/// The land lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lock {
    /// `refs/shuyi-crew/land` on `origin`, taken by compare-and-swap.
    Ref,
    /// `land.lock` in the store, locked by the system.
    File,
}

impl Lock {
    /// The lock of a project landing on `target`.
    pub const fn of(target: Target) -> Self {
        match target {
            Target::PullRequest => Self::Ref,
            Target::LocalMain => Self::File,
        }
    }
}

/// One of the project's commands a landing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// `land.renumber`: renumbers what `main` took without a reservation.
    Renumber,
    /// `land.regenerate`: rewrites what the project generates.
    Regenerate,
    /// `land.bless`: re-blesses the mechanical goldens and re-runs each
    /// semantic set's check.
    Bless,
    /// `land.checks`: the item's checks.
    Checks,
    /// `commands.checks`, when `land.checks` isn't named.
    ProjectChecks,
}

impl Command {
    /// Its name in the journal and in messages.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Renumber => "renumber",
            Self::Regenerate => "regenerate",
            Self::Bless => "bless",
            Self::Checks | Self::ProjectChecks => "checks",
        }
    }

    /// Whether what it writes is committed on the item's branch: the
    /// checks only check.
    pub const fn commits(self) -> bool {
        matches!(self, Self::Renumber | Self::Regenerate | Self::Bless)
    }
}

/// One step of a landing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// Take the land lock for `item`; while another lander holds it, the
    /// landing is queued ([`busy`]): it returns at once.
    Take {
        /// The lock.
        lock: Lock,
        /// The item landing.
        item: String,
    },
    /// Rebase the item's branch on `onto`, fetched from `origin` first
    /// when `fetch`.
    Rebase {
        /// The branch rebased on: `origin/main` or `main`.
        onto: String,
        /// Whether `onto` is fetched first.
        fetch: bool,
    },
    /// Run one of the project's commands, its exit code read and its
    /// output kept; a failure fails the landing.
    Run(Command),
    /// Run the guard of reserved ids alone: a landing with no checks of its
    /// own, which would run it first.
    Ids,
    /// Push the item's branch alone, no lock held: its host runs the
    /// checks, beside the other items'.
    PushBranch,
    /// Push the item's branch for its pull request. The lock is held past
    /// it, until the pull request merges or closes.
    Push,
    /// Merge the item into the local branch `into`.
    Merge {
        /// The branch: `main`.
        into: String,
    },
    /// Let go of the lock.
    Release(Lock),
}

/// The steps landing `item` takes, `main` the project's main branch, in
/// order:
///
/// 1. take the lock: [`Lock::of`] the target;
/// 2. rebase on `origin/<main>`, fetched (a pull request), or on the local
///    `<main>` (a local `main`, with or without a remote);
/// 3. each command named, in order: `renumber`, `regenerate`, `bless`,
///    then `land.checks`, or `commands.checks` when it isn't named;
/// 4. push for the pull request, the lock kept; or merge into `<main>` and
///    let go of it.
///
/// With [`Land::host_checks`], by pull request, there is no lock and
/// `commands.checks` never run: the host runs them. `land.checks` run when
/// named, the guard of reserved ids alone when not, then the branch alone
/// is pushed.
pub fn land_steps(item: &str, main: &str, land: &Land) -> Vec<Step> {
    let lock = Lock::of(land.target);
    let side_by_side = land.host_checks && land.target == Target::PullRequest;
    let mut steps = Vec::new();
    if !side_by_side {
        steps.push(Step::Take {
            lock,
            item: item.into(),
        });
    }
    steps.push(match land.target {
        Target::PullRequest => Step::Rebase {
            onto: alloc::format!("origin/{main}"),
            fetch: true,
        },
        Target::LocalMain => Step::Rebase {
            onto: main.into(),
            fetch: false,
        },
    });
    let named = |c| land.named.contains(&c);
    for command in [Command::Renumber, Command::Regenerate, Command::Bless] {
        if named(command) {
            steps.push(Step::Run(command));
        }
    }
    steps.push(if named(Command::Checks) {
        Step::Run(Command::Checks)
    } else if side_by_side {
        Step::Ids
    } else {
        Step::Run(Command::ProjectChecks)
    });
    match land.target {
        Target::PullRequest if side_by_side => steps.push(Step::PushBranch),
        Target::PullRequest => steps.push(Step::Push),
        Target::LocalMain => {
            steps.push(Step::Merge { into: main.into() });
            steps.push(Step::Release(lock));
        }
    }
    steps
}

/// Whether a landing whose step `failed` (an index into `steps`) failed,
/// or was stopped there, lets go of the lock at once. It does until its
/// push has begun: after it, nothing lets go but the pull request's merge
/// or close ([`verdict`]), so a late merge never bypasses the queue. A
/// push that fails is let go of only as the lock was before it: the push
/// writes the branch and the lock's pushed record in one atomic update,
/// and the release is a compare-and-swap on the record before it, so a
/// push that reached `origin` after all keeps its lock. A
/// landing that took over its own pushed lock ([`LockVerdict::Adopt`]) is
/// past a push already: it keeps the lock too.
pub fn releases_on_failure(steps: &[Step], failed: usize, adopted: bool) -> bool {
    !adopted
        && !steps
            .iter()
            .take(failed)
            .any(|s| matches!(s, Step::Push | Step::PushBranch | Step::Merge { .. }))
}

/// What a lander sees of a land ref another landing holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockHeld {
    /// Taken, its push not begun.
    Taken {
        /// Its lander runs on this machine.
        here: bool,
        /// Its lander's process is alive; only known `here`.
        alive: bool,
    },
    /// Its branch pushed for its pull request.
    Pushed {
        /// `origin`'s `main` has the pushed commit, its tree or a later
        /// push's, or the pull request merged at a commit that has it.
        merged: bool,
        /// `origin` no longer has the branch, and it isn't merged.
        closed: bool,
        /// What the project's `land.pr_state` says of its pull request.
        pr: PrState,
        /// Another landing of its item is taking it over: its lander is
        /// alive, or on another machine, where it can't be seen.
        adopting: bool,
    },
}

/// What the project's `land.pr_state` command says of a pushed lock's
/// pull request (ticket 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrState {
    /// The project names no `land.pr_state`, or it printed `none`:
    /// `origin` alone is read.
    Unnamed,
    /// It printed `open`.
    Open,
    /// It printed `merged`.
    Merged,
    /// It printed `closed`.
    Closed,
    /// It failed, or printed something else.
    Unread,
}

/// Why a lock is let go of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Freed {
    /// Its pull request merged.
    Merged,
    /// Its pull request closed: its branch is gone from `origin`.
    Closed,
    /// Its lander, on this machine, is gone before its push.
    HolderGone,
}

impl Freed {
    /// The word the journal says it with.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Merged => "merged",
            Self::Closed => "closed",
            Self::HolderGone => "holder-gone",
        }
    }
}

/// What a lander does about a held land ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockVerdict {
    /// Wait: its holder still lands. A lander given `--wait` looks again;
    /// any other is [`LockVerdict::Queued`] ([`busy`]).
    Wait,
    /// Queued (ticket 0031): return at once, exit 3, the lock left to its
    /// holder. A lock is held through a pull request's CI and review,
    /// hours, longer than any harness lets a call run: a lander that
    /// blocked on it would be killed and run again, a poll loop.
    Queued,
    /// Let go of it (a compare-and-swap on its commit), then take it.
    Free(Freed),
    /// Take it over: it is this item's, on this branch, pushed, and its
    /// pull request still open, so the item lands again (a fix after a red
    /// check) before any other.
    Adopt,
}

/// The stale-lock rule: what a lander does about a land ref `held`, which
/// is its own item's on its own branch when `mine`.
///
/// - Pushed: while a landing of its item takes it over, everyone waits.
///   Otherwise, merged or closed, anyone frees it; else only its own item
///   takes it over, one landing at a time (a compare-and-swap writes who
///   is taking it over first), and every other lander waits. Nothing else
///   frees it, not a crash and not `land --break`, which only clears an
///   adopter that is gone.
///
///   Merged or closed is `origin`'s word ([`PrState::Unnamed`]: the
///   pushed commit, or its tree, on `main`; the branch gone), or the
///   project's `land.pr_state`'s when it names one: `closed` frees it;
///   `merged` frees it only when what merged has the push too (else the
///   pull request merged an earlier push); `open` frees it never, even with
///   its branch gone. An answer it doesn't read keeps it: everyone
///   waits, its own item too.
/// - Taken: only a lander on its holder's machine can tell its holder is
///   gone, and frees it then. Across machines, a lander waits; a person
///   who knows the holder crashed frees it with `land --break`.
pub fn verdict(held: LockHeld, mine: bool) -> LockVerdict {
    match held {
        // A landing taking it over is still running: nothing frees it,
        // not even the merge of the push before, until it ends (or
        // `land --break` clears an adopter that is gone).
        LockHeld::Pushed { adopting: true, .. }
        | LockHeld::Pushed {
            pr: PrState::Unread,
            ..
        } => LockVerdict::Wait,
        LockHeld::Pushed {
            merged: true,
            pr: PrState::Unnamed | PrState::Merged | PrState::Closed,
            ..
        } => LockVerdict::Free(Freed::Merged),
        LockHeld::Pushed {
            closed: true,
            pr: PrState::Unnamed,
            ..
        }
        | LockHeld::Pushed {
            pr: PrState::Closed,
            ..
        } => LockVerdict::Free(Freed::Closed),
        LockHeld::Pushed { .. } if mine => LockVerdict::Adopt,
        LockHeld::Taken {
            here: true,
            alive: false,
        } => LockVerdict::Free(Freed::HolderGone),
        LockHeld::Pushed { .. } | LockHeld::Taken { .. } => LockVerdict::Wait,
    }
}

/// What a lander does once the lock is held and [`verdict`] says to
/// [`LockVerdict::Wait`] (or another lander holds `land.lock`, which is
/// always a wait): it looks again only while `wait_left`, a `--wait` given
/// and its deadline not past; otherwise it is [`LockVerdict::Queued`]. Any
/// other verdict stands.
pub const fn busy(verdict: LockVerdict, wait_left: bool) -> LockVerdict {
    match verdict {
        LockVerdict::Wait if !wait_left => LockVerdict::Queued,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn land(target: Target, named: &[Command]) -> Land {
        Land {
            target,
            host_checks: false,
            named: named.to_vec(),
        }
    }

    fn take(lock: Lock) -> Step {
        Step::Take {
            lock,
            item: "0001".into(),
        }
    }

    #[test]
    fn a_game_naming_nothing_rebases_checks_merges_and_lets_go() {
        let steps = land_steps("0001", "main", &Land::default());
        assert_eq!(
            steps,
            vec![
                take(Lock::File),
                Step::Rebase {
                    onto: "main".into(),
                    fetch: false
                },
                Step::Run(Command::ProjectChecks),
                Step::Merge {
                    into: "main".into()
                },
                Step::Release(Lock::File),
            ]
        );
    }

    #[test]
    fn every_command_named_runs_in_order_before_the_merge() {
        // Given in any order, they run in the land order.
        let land = land(
            Target::LocalMain,
            &[
                Command::Checks,
                Command::Bless,
                Command::Regenerate,
                Command::Renumber,
            ],
        );
        let steps = land_steps("0001", "trunk", &land);
        assert_eq!(
            steps[1..6],
            [
                Step::Rebase {
                    onto: "trunk".into(),
                    fetch: false
                },
                Step::Run(Command::Renumber),
                Step::Run(Command::Regenerate),
                Step::Run(Command::Bless),
                Step::Run(Command::Checks),
            ]
        );
        assert_eq!(
            steps[6],
            Step::Merge {
                into: "trunk".into()
            }
        );
    }

    #[test]
    fn each_command_alone_runs_alone() {
        for command in [Command::Renumber, Command::Regenerate, Command::Bless] {
            let steps = land_steps("x", "main", &land(Target::LocalMain, &[command]));
            let runs: Vec<&Step> = steps.iter().filter(|s| matches!(s, Step::Run(_))).collect();
            assert_eq!(
                runs,
                [&Step::Run(command), &Step::Run(Command::ProjectChecks)]
            );
        }
    }

    #[test]
    fn a_pull_request_fetches_rebases_on_origin_pushes_and_keeps_the_lock() {
        let land = land(Target::PullRequest, &[Command::Bless, Command::Renumber]);
        let steps = land_steps("0001", "main", &land);
        assert_eq!(
            steps,
            vec![
                take(Lock::Ref),
                Step::Rebase {
                    onto: "origin/main".into(),
                    fetch: true
                },
                Step::Run(Command::Renumber),
                Step::Run(Command::Bless),
                Step::Run(Command::ProjectChecks),
                Step::Push,
            ]
        );
        assert!(!steps.iter().any(|s| matches!(s, Step::Release(_))));
    }

    /// Ticket 0211: no step takes, holds or lets go of the lock.
    #[test]
    fn where_the_host_runs_the_checks_a_landing_takes_no_lock() {
        let steps = |target, named: &[Command]| {
            let land = Land {
                host_checks: true,
                ..land(target, named)
            };
            land_steps("0001", "main", &land)
        };
        let rebase = Step::Rebase {
            onto: "origin/main".into(),
            fetch: true,
        };
        assert_eq!(
            steps(Target::PullRequest, &[]),
            [rebase.clone(), Step::Ids, Step::PushBranch]
        );
        assert_eq!(
            steps(Target::PullRequest, &[Command::Checks, Command::Bless]),
            [
                rebase,
                Step::Run(Command::Bless),
                Step::Run(Command::Checks),
                Step::PushBranch
            ]
        );
        // A local `main` has no host: as without it.
        assert_eq!(
            steps(Target::LocalMain, &[]),
            land_steps("0001", "main", &Land::default())
        );
    }

    #[test]
    fn a_failure_lets_go_before_the_push_and_never_after() {
        let all = [
            Command::Renumber,
            Command::Regenerate,
            Command::Bless,
            Command::Checks,
        ];
        let steps = land_steps("0001", "main", &land(Target::PullRequest, &all));
        let push = steps
            .iter()
            .position(|s| *s == Step::Push)
            .unwrap_or_else(|| panic!("no push"));
        for failed in 0..=push {
            assert!(releases_on_failure(&steps, failed, false), "{failed}");
            // Its own pushed lock, taken over: an earlier push holds it.
            assert!(!releases_on_failure(&steps, failed, true), "{failed}");
        }
        // A stop after the push (the program ends there) keeps it.
        assert!(!releases_on_failure(&steps, push + 1, false));

        let game = land_steps("0001", "main", &Land::default());
        let merge = game
            .iter()
            .position(|s| matches!(s, Step::Merge { .. }))
            .unwrap_or_else(|| panic!("no merge"));
        for failed in 0..=merge {
            assert!(releases_on_failure(&game, failed, false), "{failed}");
        }
    }

    #[test]
    fn a_pushed_lock_is_freed_only_by_its_merge_or_close() {
        let pushed = |merged, closed, adopting| LockHeld::Pushed {
            merged,
            closed,
            pr: PrState::Unnamed,
            adopting,
        };
        for mine in [false, true] {
            assert_eq!(
                verdict(pushed(true, false, false), mine),
                LockVerdict::Free(Freed::Merged)
            );
            assert_eq!(
                verdict(pushed(false, true, false), mine),
                LockVerdict::Free(Freed::Closed)
            );
            // A landing taking it over still runs: merged or closed, it waits.
            for (merged, closed) in [(true, false), (false, true), (false, false)] {
                assert_eq!(
                    verdict(pushed(merged, closed, true), mine),
                    LockVerdict::Wait
                );
            }
        }
        assert_eq!(
            verdict(pushed(false, false, false), false),
            LockVerdict::Wait
        );
        assert_eq!(
            verdict(pushed(false, false, false), true),
            LockVerdict::Adopt
        );
        // Another landing of the same item is taking it over: one at a time.
        assert_eq!(verdict(pushed(false, false, true), true), LockVerdict::Wait);
    }

    #[test]
    fn the_projects_pr_state_says_merged_or_closed_when_named() {
        let pushed = |merged, closed, pr| LockHeld::Pushed {
            merged,
            closed,
            pr,
            adopting: false,
        };
        for mine in [false, true] {
            let kept = if mine {
                LockVerdict::Adopt
            } else {
                LockVerdict::Wait
            };
            for (merged, closed) in [(false, false), (false, true), (true, false)] {
                // Closed: freed, its branch kept or not.
                let freed = if merged { Freed::Merged } else { Freed::Closed };
                assert_eq!(
                    verdict(pushed(merged, closed, PrState::Closed), mine),
                    LockVerdict::Free(freed)
                );
                // Open: kept, even with its branch gone or main having it.
                assert_eq!(verdict(pushed(merged, closed, PrState::Open), mine), kept);
                // Unread: kept, and its own item waits too.
                assert_eq!(
                    verdict(pushed(merged, closed, PrState::Unread), mine),
                    LockVerdict::Wait
                );
            }
            // Merged: freed only when main has the push.
            assert_eq!(
                verdict(pushed(true, false, PrState::Merged), mine),
                LockVerdict::Free(Freed::Merged)
            );
            for closed in [false, true] {
                assert_eq!(verdict(pushed(false, closed, PrState::Merged), mine), kept);
            }
            // A landing taking it over still runs: whatever the answer.
            for pr in [PrState::Open, PrState::Merged, PrState::Closed] {
                let adopting = LockHeld::Pushed {
                    merged: true,
                    closed: false,
                    pr,
                    adopting: true,
                };
                assert_eq!(verdict(adopting, mine), LockVerdict::Wait);
            }
        }
    }

    #[test]
    fn a_taken_lock_is_freed_only_when_its_holder_here_is_gone() {
        for mine in [false, true] {
            let taken = |here, alive| verdict(LockHeld::Taken { here, alive }, mine);
            assert_eq!(taken(true, false), LockVerdict::Free(Freed::HolderGone));
            assert_eq!(taken(true, true), LockVerdict::Wait);
            // Another machine's holder can't be seen: wait.
            assert_eq!(taken(false, false), LockVerdict::Wait);
            assert_eq!(taken(false, true), LockVerdict::Wait);
        }
    }

    #[test]
    fn a_wait_is_queued_unless_a_wait_is_left() {
        assert_eq!(busy(LockVerdict::Wait, false), LockVerdict::Queued);
        assert_eq!(busy(LockVerdict::Wait, true), LockVerdict::Wait);
        // What isn't a wait stands, a wait left or not.
        for wait_left in [false, true] {
            for v in [
                LockVerdict::Adopt,
                LockVerdict::Free(Freed::Closed),
                LockVerdict::Queued,
            ] {
                assert_eq!(busy(v, wait_left), v);
            }
        }
        // A held lock nobody may free queues a lander without `--wait`.
        let held = LockHeld::Taken {
            here: false,
            alive: true,
        };
        assert_eq!(busy(verdict(held, true), false), LockVerdict::Queued);
    }

    #[test]
    fn the_names_are_the_journals() {
        assert_eq!(Command::ProjectChecks.name(), "checks");
        assert!(Command::Bless.commits());
        assert!(!Command::Checks.commits());
        assert_eq!(Freed::HolderGone.word(), "holder-gone");
        assert_eq!(Lock::of(Target::PullRequest), Lock::Ref);
    }
}
