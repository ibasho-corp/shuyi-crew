//! Shuyi Crew's planner: from the work items, their footprints and the
//! runs in flight, which items may start together, and in what order.
//!
//! It is pure, as Shuyi Engine's ADR-0187 §2 asks of the planner: no I/O,
//! no clock, no floats, no `HashMap` iteration in an output, and the same
//! plan byte for byte from the same inputs. The program (`shuyi-crew`)
//! reads the files and runs the commands; this crate only decides.
//!
//! Each part of that is checked, by the compiler where it can be:
//!
//! - `#![no_std]`: `std::fs`, `std::net`, `std::process`, `std::env` and
//!   `std::time` don't exist here, and CI builds the crate for a target
//!   without `std`, so no dependency can bring them back;
//! - `clippy::float_arithmetic` is denied below, for arithmetic on a
//!   float whose type is inferred;
//! - `f32` and `f64` are `disallowed-types` in this crate's `clippy.toml`,
//!   for a float written as a type;
//! - the test `tests/no_floats.rs` fails on a float literal or an `f32` or
//!   `f64` token anywhere in `src/`, for a float that is neither.
//!
//! # What it does (ticket 3701)
//!
//! - [`plan`] takes a [`Graph`] (the open items, the resources, the done
//!   items), the [`Running`] items and the [`Params`] (the cap, the holds,
//!   the weights, the open blocking questions, the verdicts a project's own
//!   `conflicts` command gave), and returns a [`Plan`]: the items to run,
//!   those to run as speculative, every other open item with one [`Why`],
//!   and the edges it saw.
//! - [`pair`] is the conflict score of Shuyi Engine's ticket 3568, copied
//!   unchanged (its module docs say from where): `1000 − Π(1000 − p)` in
//!   whole permille, an `Exclusive` resource or a high-lift word holding a
//!   pair apart unscored.
//! - [`check`] reports what is wrong with a graph: cycles, unknown ids,
//!   dangling resources and `assumes`.
//!
//! # Landing (ticket 3704)
//!
//! - [`land_steps`] is the list of steps `shuyi-crew land` takes for an
//!   item: the lock, the rebase, the project's commands, the push or the
//!   merge; [`releases_on_failure`] says whether a failed step lets go of
//!   the lock, and [`verdict`] is the stale-lock rule.
//!
//! # Status and the charter (ticket 3705)
//!
//! - [`status()`] builds `shuyi-crew status`'s answer from what the program
//!   read, [`fit`] keeps it to a byte budget in a fixed cut order, and
//!   [`status_text`] renders it; no clock, so two calls on the same state
//!   are the same bytes.
//! - [`ack()`] says whether a state-changing call's `--ack R<n>` is
//!   accepted, or the [`Refusal`] and its cause.
//!
//! # Context packs (ticket 3706)
//!
//! - [`pack()`] lays out `shuyi-crew context`'s pack of one item from the
//!   sections the program gathered, in a fixed section order, cuts it to
//!   a byte budget in a fixed cut order (the outlines, the docs, the
//!   journal, then the decisions), and closes it with the goal, the
//!   acceptance and the standing rules restated, the cuts and their refs,
//!   and the read id; a fixed part over the budget is a warning, never a
//!   refusal. [`pack_digest`] and [`read_since`] are its `--since`.
//!
//! # A course (ticket 3732)
//!
//! - [`unfold`] is a goal's course: its items and every open item they
//!   wait on, transitively, in waves; a cycle is refused.
//! - [`plan`] takes the course ([`Params::course`]) first, holds a parked
//!   item ([`Item::parked`]) with [`Code::Parked`], what needs the user
//!   ([`Item::human`]) with [`Code::HandsOff`] only when the user's
//!   [`Attention`] is hands-off (attended, it runs and its worker asks in
//!   its own session, ticket 0089), an item past its retry bound with
//!   [`Code::Failed`], and, on a course that doesn't fill, an item off it
//!   with [`Code::OffCourse`]. A follow-up past the generations the course
//!   takes ([`Course::generations`], ticket 0055) it holds with
//!   [`Code::FollowUpDepth`].
//!
//! # The pane (ticket 0045)
//!
//! - [`pane()`] builds `shuyi-crew status --pane --json`'s snapshot from
//!   what the store says: each run's [`run_state`], the conductor's groups
//!   and lines in force ([`merge`]) and each group's [`counts`]; [`window`]
//!   is where a stretch of work's landed items start.
//! - [`plain::check`](check_plain) refuses a string a user reads that holds
//!   an item id, a branch, a path or a hold code.
//!
//! A resource id that starts `path:` names a file (`path:a/b.rs`), a folder
//! (`path:a/b/`) or a glob (`path:a/*/c.rs`) the item writes, scored as
//! 3568 scores paths; any other id names a declared [`Resource`].

#![no_std]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

mod ack;
mod check;
mod course;
mod glob;
mod land;
mod model;
mod order;
mod pack;
mod pane;
pub mod plain;
mod plan;
mod score;
mod status;

pub use ack::{ACK_REFUSED, Accepted, Fact, Refusal, ack, read_number};
pub use check::{Problem, check};
pub use course::{NoCourse, Open, Unfolded, unfold};
pub use glob::matches as glob_matches;
pub use land::{
    Command, Freed, Land, Lock, LockHeld, LockVerdict, PrState, Step, Target, busy, land_steps,
    releases_on_failure, verdict,
};
pub use model::{
    Attention, Code, Course, DecisionId, Discovered, Edge, EdgeKind, Failed, Given, Graph, Held,
    Human, Item, ItemId, Lift, LiftWord, Mode, OutOfRange, PATH, Params, PathWeight, Permille,
    Plan, ProblemId, QuestionId, Resource, ResourceId, ResourceWeight, Running, Weights, Why, Word,
};
pub use order::{Over, Passed, PassedOver, Place, Priority};
pub use pack::{
    Cut, JOURNAL_EVENTS, PACK_BUDGET, Pack, PackInput, Part, ReadId, SHORT, Section, Shown,
    item_text, pack, pack_digest, read_since, short,
};
pub use pane::{
    Change, Group, GroupCount, Grouping, LastPlan, LineFor, Mark, MergePr, NextMark, Pane,
    PaneInput, PaneItem, PaneRun, Preview, PreviewState, Reorder, Reviews, Row, RunState, Signals,
    Tally, Thread, UnwatchedPr, counts, merge, pane, run_state, tally, window,
};
pub use plain::check as check_plain;
pub use plan::{WHY_BYTES, no_footprint, plan};
pub use score::{
    CI, FOLDER, Hold, MARKDOWN, OTHER_FILE, RS, Verdict, holds_of, lift_words_in_use,
    overlap as paths_overlap, pair, score,
};
pub use status::{
    BUDGET, CapLine, Charter, CheckIn, CheckRow, CourseLine, FollowUpKind, FollowUpRow, GroupLine,
    HeldRow, InboxLine, ItemLine, Limits, MemoryLine, NextLine, OwedRow, PrRow, ProblemIn,
    ProblemRow, RegroupKind, RegroupRow, RunningIn, RunningRow, Status, StatusInput, ThreadRow,
    WakeRow, Wave, WaveRow, code_word, fit, regroup, status, text as status_text,
};
