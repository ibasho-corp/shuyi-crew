//! The planner's types, as Shuyi Engine's ADR-0187 §2 lists them.
//!
//! Each type that can grow is `#[non_exhaustive]` with a constructor and
//! `with_<field>` setters (ADR-0039, ADR-0151); a plain value (an id,
//! [`Permille`], [`Lift`]) stays exhaustive and says why.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::order::{PassedOver, Place};
use crate::score::Verdict;

/// An id type: a newtype over its text.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        ///
        /// A plain value (ADR-0039's kind 1): its text is its whole
        /// meaning, so it stays exhaustive.
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// The id whose text is `text`.
            pub fn new(text: impl Into<String>) -> Self {
                Self(text.into())
            }

            /// Its text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(text: &str) -> Self {
                Self::new(text)
            }
        }

        impl From<String> for $name {
            fn from(text: String) -> Self {
                Self(text)
            }
        }
    };
}

id!(
    /// A work item: a ticket of the engine, of a game, or of Shuyi Crew.
    ItemId
);
id!(
    /// A resource (ADR-0187 §3): `registry:contract-version`,
    /// `index:adr`, or `path:<file, folder or glob>`.
    ResourceId
);
id!(
    /// A word an item says, as the loader found it (a lift word is weighed
    /// by [`crate::pair`]).
    Word
);
id!(
    /// A decision an item builds on (`D-0042`), firm or provisional.
    DecisionId
);
id!(
    /// A question (`Q-0007`).
    QuestionId
);
id!(
    /// A problem a run reported, its journal event (`E12`, ticket 3708).
    ProblemId
);

/// The prefix of a resource id that names a path, folder or glob rather
/// than a declared [`Resource`].
pub const PATH: &str = "path:";

/// A probability in whole permille, `0..=1000`.
///
/// A plain value (ADR-0039's kind 1): the number is its whole meaning. Its
/// field is private so that it never holds more than 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Permille(u16);

impl Permille {
    /// Never.
    pub const ZERO: Self = Self(0);
    /// Always.
    pub const MAX: Self = Self(1000);

    /// `value` permille, or `None` over 1000.
    pub const fn new(value: u16) -> Option<Self> {
        if value <= 1000 {
            Some(Self(value))
        } else {
            None
        }
    }

    /// `value` permille, 1000 when it is more.
    pub const fn saturating(value: u16) -> Self {
        if value <= 1000 {
            Self(value)
        } else {
            Self(1000)
        }
    }

    /// The number of permille.
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A number of permille over 1000, refused by [`Permille`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange(pub u16);

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} permille is more than 1000", self.0)
    }
}

impl TryFrom<u16> for Permille {
    type Error = OutOfRange;

    fn try_from(value: u16) -> Result<Self, OutOfRange> {
        Self::new(value).ok_or(OutOfRange(value))
    }
}

impl From<Permille> for u16 {
    fn from(p: Permille) -> u16 {
        p.0
    }
}

impl fmt::Display for Permille {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A lift: a rate in permille of the base rate, unbounded above (`4800` is
/// 4.8 times the base rate, [`Params::hold_lift`]'s default `3000` three
/// times).
///
/// A plain value (ADR-0039's kind 1): the number is its whole meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Lift(pub u32);

impl Lift {
    /// The base rate itself.
    pub const BASE: Self = Self(1000);

    /// `permille` of the base rate.
    pub const fn new(permille: u32) -> Self {
        Self(permille)
    }

    /// The number of permille of the base rate.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// How two items both changing a resource fare (ADR-0187 §3).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Mode {
    /// Never two running items at once.
    Exclusive,
    /// Both may add; the merge is mechanical, and the score counts it as 0.
    Append,
    /// The text may merge cleanly and the result still be wrong: scored
    /// with its rate, and checked again when it lands.
    Semantic(Permille),
    /// A text merge with a prior conflict rate.
    Ordinary(Permille),
}

/// A thing two items can both change.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Resource {
    /// Its id, with its prefix.
    pub id: ResourceId,
    /// Its merge kind.
    pub mode: Mode,
    /// The words whose naming means an item touches it; a lift word that is
    /// also a resource's word is weighed once, as the resource
    /// ([`crate::lift_words_in_use`]).
    #[serde(default)]
    pub words: Vec<Word>,
    /// The globs over a project's files that are its files: a file both
    /// items name that one of these matches counts as the resource, once.
    #[serde(default)]
    pub globs: Vec<String>,
}

impl Resource {
    /// Resource `id` of merge kind `mode`, with no words and no globs.
    pub fn new(id: impl Into<ResourceId>, mode: Mode) -> Self {
        Self {
            id: id.into(),
            mode,
            words: Vec::new(),
            globs: Vec::new(),
        }
    }

    /// With these words.
    #[must_use]
    pub fn with_words(mut self, words: Vec<Word>) -> Self {
        self.words = words;
        self
    }

    /// With these globs.
    #[must_use]
    pub fn with_globs(mut self, globs: Vec<String>) -> Self {
        self.globs = globs;
        self
    }
}

/// One work item and what it touches.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Item {
    /// Its id.
    pub id: ItemId,
    /// The items it waits for: each a hard edge, met when the blocker is in
    /// [`Graph::done`].
    #[serde(default)]
    pub blocked_by: Vec<ItemId>,
    /// What it writes: declared resources, and `path:` entries (a file
    /// `path:a/b.rs`, a folder `path:a/b/` or a glob `path:a/*/c.rs`).
    #[serde(default)]
    pub resources: Vec<ResourceId>,
    /// The words it says.
    #[serde(default)]
    pub words: Vec<Word>,
    /// Its rank: lower runs first.
    #[serde(default)]
    pub rank: u16,
    /// The decisions it builds on.
    #[serde(default)]
    pub assumes: Vec<DecisionId>,
    /// The blockers that are doubted (engine 3570): each stays a hard edge,
    /// marked.
    #[serde(default)]
    pub doubted: Vec<ItemId>,
    /// The agents it runs with, counted against [`Params::cap`]: 1 for an
    /// item whose ticket has no `agents:` key.
    #[serde(default = "one")]
    pub agents: u32,
    /// What it needs of the user (ticket 3732), as the project says.
    /// Attended, it runs as any item, and its worker asks the user in its
    /// own session (ticket 0089); hands-off, a [`Human::Decision`] or
    /// [`Human::Setup`] is held before its work starts, a
    /// [`Human::SignOff`] once it is worked, before it lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human: Option<Human>,
    /// Parked (ticket 3732): starting it is the user's call, so it is held
    /// with [`Code::Parked`] until they unpark it, and never started.
    #[serde(default, skip_serializing_if = "is_false")]
    pub parked: bool,
}

/// Whether `b` is false: a field left out of the JSON when it is.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(b: &bool) -> bool {
    !*b
}

/// What an item needs of the user (ticket 3732), read from the project
/// (an engine ticket's `nick_input`, a game's open `AskBlocking` question
/// or floor class).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Human {
    /// A design decision only the user makes: held before its work starts.
    Decision,
    /// A setup step only the user takes (an account, a device, a key):
    /// held before its work starts.
    Setup,
    /// The user looks at the result before it lands: worked like any
    /// item, then held before it lands.
    SignOff,
}

/// An item's agents when its ticket doesn't say.
const fn one() -> u32 {
    1
}

impl Item {
    /// Item `id`: no blocker, no resource, no word, rank 0, one agent.
    pub fn new(id: impl Into<ItemId>) -> Self {
        Self {
            id: id.into(),
            blocked_by: Vec::new(),
            resources: Vec::new(),
            words: Vec::new(),
            rank: 0,
            assumes: Vec::new(),
            doubted: Vec::new(),
            agents: 1,
            human: None,
            parked: false,
        }
    }

    /// Needing this of the user.
    #[must_use]
    pub fn with_human(mut self, human: Option<Human>) -> Self {
        self.human = human;
        self
    }

    /// Parked, or not.
    #[must_use]
    pub fn with_parked(mut self, parked: bool) -> Self {
        self.parked = parked;
        self
    }

    /// Blocked by these.
    #[must_use]
    pub fn with_blocked_by(mut self, blocked_by: Vec<ItemId>) -> Self {
        self.blocked_by = blocked_by;
        self
    }

    /// Writing these.
    #[must_use]
    pub fn with_resources(mut self, resources: Vec<ResourceId>) -> Self {
        self.resources = resources;
        self
    }

    /// Saying these.
    #[must_use]
    pub fn with_words(mut self, words: Vec<Word>) -> Self {
        self.words = words;
        self
    }

    /// At this rank.
    #[must_use]
    pub fn with_rank(mut self, rank: u16) -> Self {
        self.rank = rank;
        self
    }

    /// Building on these decisions.
    #[must_use]
    pub fn with_assumes(mut self, assumes: Vec<DecisionId>) -> Self {
        self.assumes = assumes;
        self
    }

    /// With these blockers doubted.
    #[must_use]
    pub fn with_doubted(mut self, doubted: Vec<ItemId>) -> Self {
        self.doubted = doubted;
        self
    }

    /// Running with this many agents.
    #[must_use]
    pub fn with_agents(mut self, agents: u32) -> Self {
        self.agents = agents;
        self
    }

    /// Its `path:` entries, without the prefix, sorted, each once.
    pub(crate) fn paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self
            .resources
            .iter()
            .filter_map(|r| r.as_str().strip_prefix(PATH))
            .collect();
        paths.sort_unstable();
        paths.dedup();
        paths
    }

    /// Its declared resources (no `path:` entry), sorted, each once.
    pub(crate) fn listed(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self
            .resources
            .iter()
            .map(ResourceId::as_str)
            .filter(|r| !r.starts_with(PATH))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

/// A worker's report that its item is blocked on another (ADR-0187 §2's
/// `Discovered` edge): a hard edge for the rest of the run.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Discovered {
    /// The item that waits.
    pub item: ItemId,
    /// The item it waits on.
    pub on: ItemId,
    /// The worker that found it.
    pub worker: String,
    /// What blocks it, when the finder says (ticket 0016: `x held
    /// exclusively by 0001`): the why's text after `<item> waits: `, in
    /// place of `blocked on <on> (found by <worker>)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Discovered {
    /// `item` found blocked on `on` by `worker`.
    pub fn new(item: impl Into<ItemId>, on: impl Into<ItemId>, worker: impl Into<String>) -> Self {
        Self {
            item: item.into(),
            on: on.into(),
            worker: worker.into(),
            why: None,
        }
    }

    /// With this why: what blocks it.
    #[must_use]
    pub fn with_why(mut self, why: impl Into<String>) -> Self {
        self.why = Some(why.into());
        self
    }

    /// The why's text after `<item> waits: `.
    pub(crate) fn reason(&self) -> String {
        match &self.why {
            Some(why) => why.clone(),
            None => format!("blocked on {} (found by {})", self.on, self.worker),
        }
    }
}

/// The work graph: the open items, the resources, and the done items.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    /// The items not done (an item listed here and in `done` is done).
    pub items: Vec<Item>,
    /// The declared resources.
    #[serde(default)]
    pub resources: Vec<Resource>,
    /// The done items: the loader lists them, and never drops an edge.
    #[serde(default)]
    pub done: Vec<ItemId>,
    /// The known decisions, which an item's `assumes` must name.
    #[serde(default)]
    pub decisions: Vec<DecisionId>,
    /// The edges workers found while working.
    #[serde(default)]
    pub discovered: Vec<Discovered>,
}

impl Graph {
    /// The graph of these items, with no resource, none done.
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    /// With these resources.
    #[must_use]
    pub fn with_resources(mut self, resources: Vec<Resource>) -> Self {
        self.resources = resources;
        self
    }

    /// With these items done.
    #[must_use]
    pub fn with_done(mut self, done: Vec<ItemId>) -> Self {
        self.done = done;
        self
    }

    /// With these decisions known.
    #[must_use]
    pub fn with_decisions(mut self, decisions: Vec<DecisionId>) -> Self {
        self.decisions = decisions;
        self
    }

    /// With these discovered edges.
    #[must_use]
    pub fn with_discovered(mut self, discovered: Vec<Discovered>) -> Self {
        self.discovered = discovered;
        self
    }

    /// The declared resource `id`: the least of those with that id, so a
    /// duplicate (which [`crate::check`] reports) reads the same in any
    /// order.
    pub(crate) fn resource(&self, id: &str) -> Option<&Resource> {
        self.resources.iter().filter(|r| r.id.as_str() == id).min()
    }

    /// The same graph in a canonical order: each list sorted, each item and
    /// resource once (the least of a duplicate id), so that the plan is the
    /// same whatever the order given.
    pub(crate) fn normalized(&self) -> Self {
        let mut items: Vec<Item> = self
            .items
            .iter()
            .map(|item| {
                let mut item = item.clone();
                for list in [&mut item.blocked_by, &mut item.doubted] {
                    list.sort();
                    list.dedup();
                }
                item.resources.sort();
                item.resources.dedup();
                item.words.sort();
                item.words.dedup();
                item.assumes.sort();
                item.assumes.dedup();
                item
            })
            .collect();
        items.sort();
        items.dedup_by(|later, first| later.id == first.id);
        let mut resources: Vec<Resource> = self
            .resources
            .iter()
            .map(|r| {
                let mut r = r.clone();
                r.words.sort();
                r.words.dedup();
                r.globs.sort();
                r.globs.dedup();
                r
            })
            .collect();
        resources.sort();
        resources.dedup_by(|later, first| later.id == first.id);
        let mut done = self.done.clone();
        done.sort();
        done.dedup();
        let mut decisions = self.decisions.clone();
        decisions.sort();
        decisions.dedup();
        let mut discovered = self.discovered.clone();
        discovered.sort();
        discovered.dedup();
        Self {
            items,
            resources,
            done,
            decisions,
            discovered,
        }
    }
}

/// An item running now.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Running {
    /// The item.
    pub item: ItemId,
    /// The resources it claimed, beside those its item lists.
    #[serde(default)]
    pub claimed: Vec<ResourceId>,
    /// The blocker whose branch it is stacked on (3720), if any.
    #[serde(default)]
    pub stacked_on: Option<ItemId>,
}

impl Running {
    /// `item` running, with no claim, stacked on nothing.
    pub fn new(item: impl Into<ItemId>) -> Self {
        Self {
            item: item.into(),
            claimed: Vec::new(),
            stacked_on: None,
        }
    }

    /// With these claims.
    #[must_use]
    pub fn with_claimed(mut self, claimed: Vec<ResourceId>) -> Self {
        self.claimed = claimed;
        self
    }

    /// Stacked on `blocker`'s branch.
    #[must_use]
    pub fn with_stacked_on(mut self, blocker: Option<ItemId>) -> Self {
        self.stacked_on = blocker;
        self
    }
}

/// A file's learned conflict rate.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PathWeight {
    /// The file.
    pub path: String,
    /// P(conflict in it | both change it).
    pub rate: Permille,
    /// The pairs it was learned over.
    pub support: u32,
}

impl PathWeight {
    /// `path` conflicting at `rate`, learned over `support` pairs.
    pub fn new(path: impl Into<String>, rate: Permille, support: u32) -> Self {
        Self {
            path: path.into(),
            rate,
            support,
        }
    }
}

/// A resource's learned conflict rate.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ResourceWeight {
    /// The resource.
    pub id: ResourceId,
    /// P(conflict in one of its files | both change one of them).
    pub rate: Permille,
    /// The pairs it was learned over.
    pub support: u32,
}

impl ResourceWeight {
    /// Resource `id` conflicting at `rate`, learned over `support` pairs.
    pub fn new(id: impl Into<ResourceId>, rate: Permille, support: u32) -> Self {
        Self {
            id: id.into(),
            rate,
            support,
        }
    }
}

/// A word that raised a pair's conflict rate above the base rate.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LiftWord {
    /// The word.
    pub word: Word,
    /// The pairs' rate, as a lift over the base rate.
    pub lift: Lift,
    /// P(conflict) when both items say it.
    pub p: Permille,
    /// The pairs it was measured over.
    pub support: u32,
}

impl LiftWord {
    /// `word`, lifting by `lift`, with P(conflict) `p`, measured over
    /// `support` pairs.
    pub fn new(word: impl Into<Word>, lift: Lift, p: Permille, support: u32) -> Self {
        Self {
            word: word.into(),
            lift,
            p,
            support,
        }
    }
}

/// The rates the score reads before its priors: what was learned from the
/// project's history, and the seeded lift words.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weights {
    /// Each file's learned rate, read in place of its kind's prior.
    #[serde(default)]
    pub paths: Vec<PathWeight>,
    /// Each resource's learned rate, read in place of its seeded one.
    #[serde(default)]
    pub resources: Vec<ResourceWeight>,
    /// The learned lift words.
    #[serde(default)]
    pub words: Vec<LiftWord>,
    /// The seeded lift words, read where nothing was learned of them.
    #[serde(default)]
    pub seeded_words: Vec<LiftWord>,
}

impl Weights {
    /// Nothing learned and nothing seeded.
    pub fn new() -> Self {
        Self::default()
    }

    /// With these learned file rates.
    #[must_use]
    pub fn with_paths(mut self, paths: Vec<PathWeight>) -> Self {
        self.paths = paths;
        self
    }

    /// With these learned resource rates.
    #[must_use]
    pub fn with_resources(mut self, resources: Vec<ResourceWeight>) -> Self {
        self.resources = resources;
        self
    }

    /// With these learned lift words.
    #[must_use]
    pub fn with_words(mut self, words: Vec<LiftWord>) -> Self {
        self.words = words;
        self
    }

    /// With these seeded lift words.
    #[must_use]
    pub fn with_seeded_words(mut self, seeded_words: Vec<LiftWord>) -> Self {
        self.seeded_words = seeded_words;
        self
    }
}

/// A verdict a project's own `conflicts` command gave on a pair, used by
/// [`crate::plan`] in place of [`crate::pair`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Given {
    /// One item of the pair.
    pub a: ItemId,
    /// The other: the order of the two doesn't matter.
    pub b: ItemId,
    /// The command's verdict.
    pub verdict: Verdict,
}

impl Given {
    /// The command's `verdict` on items `a` and `b`.
    pub fn new(a: impl Into<ItemId>, b: impl Into<ItemId>, verdict: Verdict) -> Self {
        Self {
            a: a.into(),
            b: b.into(),
            verdict,
        }
    }
}

/// What [`crate::plan`] plans with beside the graph.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Params {
    /// The agents that may run at once (the user's agent count, or less:
    /// `shuyi-crew`'s cap, ticket 0003); each item counts its
    /// [`Item::agents`].
    pub cap: u32,
    /// The building sessions the machine fits (ticket 0003): each running
    /// item counts one. Unbounded ([`u32::MAX`]) when not given.
    #[serde(default = "unbounded")]
    pub sessions: u32,
    /// The score at or over which a pair is apart. 500 by default.
    #[serde(default = "hold_at")]
    pub hold_at: Permille,
    /// The lift at or over which a word both items say holds them apart.
    /// 3000 (three times the base rate) by default.
    #[serde(default = "hold_lift")]
    pub hold_lift: Lift,
    /// The score from which an item runs only as speculative. 300 by
    /// default.
    #[serde(default = "speculate_from")]
    pub speculate_from: Permille,
    /// The learned and seeded rates.
    #[serde(default)]
    pub weights: Weights,
    /// The open `AskBlocking` questions (ADR-0187 §5) and the items each
    /// holds.
    #[serde(default)]
    pub open_blocking: Vec<(QuestionId, ItemId)>,
    /// The open blocking problems (ticket 3708) and the item each holds.
    #[serde(default)]
    pub open_problems: Vec<(ProblemId, ItemId)>,
    /// The items a worker found blocked on a run outside the graph, whose
    /// item isn't known (a refused claim's holder in another clone, ticket
    /// 0016): the run's branch, and the item it holds, reason `Discovered`.
    #[serde(default)]
    pub blocked_on_branch: Vec<(String, ItemId)>,
    /// The verdicts of the project's own `conflicts` command, when its
    /// `shuyi-crew.ron` names one: each used in place of [`crate::pair`].
    #[serde(default)]
    pub verdicts: Vec<Given>,
    /// The course the user set (ticket 3732), if any: its items go first,
    /// and without [`Course::fill`] nothing off it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course: Option<Course>,
    /// Whether the user answers now ([`Attention::Attended`], the default)
    /// or is away ([`Attention::HandsOff`]).
    #[serde(default)]
    pub attention: Attention,
    /// The items past their retry bound (ticket 3732), each with the
    /// journal event of its last failure and its failed attempts: held
    /// with [`Code::Failed`].
    #[serde(default)]
    pub failed: Vec<Failed>,
    /// The [`Human::SignOff`] items whose work is done (their run wrote its
    /// report) and not landed: each is held for the user's sign-off unless
    /// it is in [`Params::signed_off`].
    #[serde(default)]
    pub worked: Vec<ItemId>,
    /// The items the user signed off at their current patch.
    #[serde(default)]
    pub signed_off: Vec<ItemId>,
    /// The items the project says aren't ready for a reason the graph
    /// doesn't hold (a blocker outside it, its status), each with that
    /// reason: held with [`Code::Blocked`].
    #[serde(default)]
    pub not_ready: Vec<(ItemId, String)>,
}

/// A course (ticket 3732): the items the user's goal unfolded to, its
/// blockers included.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Course {
    /// The items on it.
    pub items: Vec<ItemId>,
    /// Whether a slot the course leaves idle takes a ready item off it.
    #[serde(default)]
    pub fill: bool,
    /// The items that joined it as follow-ups (ticket 0055), each with its
    /// generation: 1 for a follow-up of an item the goal unfolded to, one
    /// more than its parent's for a follow-up's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub generations: Vec<(ItemId, u32)>,
    /// The last generation that runs: a later one is held with
    /// [`Code::FollowUpDepth`].
    #[serde(default)]
    pub follow_up_generations: u32,
    /// Its order of priority (ticket 0281): what is marked next, then each
    /// group. The items in none come after them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<Place>,
}

impl Course {
    /// The course of `items`, no fill.
    pub fn new(items: Vec<ItemId>) -> Self {
        Self {
            items,
            fill: false,
            generations: Vec::new(),
            follow_up_generations: 0,
            order: Vec::new(),
        }
    }

    /// In this order of priority (ticket 0281).
    #[must_use]
    pub fn with_order(mut self, order: Vec<Place>) -> Self {
        self.order = order;
        self
    }

    /// With these items on it as follow-ups, each of its generation, and
    /// the ones past generation `last` held (ticket 0055).
    #[must_use]
    pub fn with_generations(mut self, generations: Vec<(ItemId, u32)>, last: u32) -> Self {
        self.generations = generations;
        self.follow_up_generations = last;
        self
    }

    /// `item`'s generation, when it is past the last one that runs.
    pub fn too_deep(&self, item: &ItemId) -> Option<u32> {
        let of = self.generations.iter().filter(|(id, _)| id == item);
        of.map(|(_, n)| *n)
            .min()
            .filter(|n| *n > self.follow_up_generations)
    }

    /// Filling idle slots off the course, or not.
    #[must_use]
    pub fn with_fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }
}

/// Whether the user is there to answer (ticket 3732).
#[non_exhaustive]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Attention {
    /// Each item that needs the user runs as any other, and its worker
    /// asks the user in its own session (ticket 0089).
    #[default]
    Attended,
    /// The user is away: each item that needs them is held with
    /// [`Code::HandsOff`], nothing is asked, and nothing is assumed.
    HandsOff,
}

/// An item past its retry bound (ticket 3732).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Failed {
    /// The item.
    pub item: ItemId,
    /// Its last failure's journal event (`E12`).
    pub last: String,
    /// Its failed attempts since its hold was last cleared.
    pub attempts: u32,
}

impl Failed {
    /// `item`, failed `attempts` times, the last at event `last`.
    pub fn new(item: impl Into<ItemId>, last: impl Into<String>, attempts: u32) -> Self {
        Self {
            item: item.into(),
            last: last.into(),
            attempts,
        }
    }
}

const fn unbounded() -> u32 {
    u32::MAX
}

const fn hold_at() -> Permille {
    Permille(500)
}

const fn hold_lift() -> Lift {
    Lift(3000)
}

const fn speculate_from() -> Permille {
    Permille(300)
}

impl Params {
    /// Up to `cap` agents at once, the holds at their defaults, nothing
    /// learned, no question open, no verdict given.
    pub fn new(cap: u32) -> Self {
        Self {
            cap,
            sessions: unbounded(),
            hold_at: hold_at(),
            hold_lift: hold_lift(),
            speculate_from: speculate_from(),
            weights: Weights::default(),
            open_blocking: Vec::new(),
            open_problems: Vec::new(),
            blocked_on_branch: Vec::new(),
            verdicts: Vec::new(),
            course: None,
            attention: Attention::Attended,
            failed: Vec::new(),
            worked: Vec::new(),
            signed_off: Vec::new(),
            not_ready: Vec::new(),
        }
    }

    /// On this course.
    #[must_use]
    pub fn with_course(mut self, course: Option<Course>) -> Self {
        self.course = course;
        self
    }

    /// With the user attended, or away.
    #[must_use]
    pub fn with_attention(mut self, attention: Attention) -> Self {
        self.attention = attention;
        self
    }

    /// With these items past their retry bound.
    #[must_use]
    pub fn with_failed(mut self, failed: Vec<Failed>) -> Self {
        self.failed = failed;
        self
    }

    /// With these items worked, not landed.
    #[must_use]
    pub fn with_worked(mut self, worked: Vec<ItemId>) -> Self {
        self.worked = worked;
        self
    }

    /// With these items signed off at their current patch.
    #[must_use]
    pub fn with_signed_off(mut self, signed_off: Vec<ItemId>) -> Self {
        self.signed_off = signed_off;
        self
    }

    /// With these items not ready, each for its reason.
    #[must_use]
    pub fn with_not_ready(mut self, not_ready: Vec<(ItemId, String)>) -> Self {
        self.not_ready = not_ready;
        self
    }

    /// Up to `sessions` building sessions.
    #[must_use]
    pub fn with_sessions(mut self, sessions: u32) -> Self {
        self.sessions = sessions;
        self
    }

    /// Apart at or over `hold_at`.
    #[must_use]
    pub fn with_hold_at(mut self, hold_at: Permille) -> Self {
        self.hold_at = hold_at;
        self
    }

    /// Apart on a word lifting at or over `hold_lift`.
    #[must_use]
    pub fn with_hold_lift(mut self, hold_lift: Lift) -> Self {
        self.hold_lift = hold_lift;
        self
    }

    /// Speculative from `speculate_from`.
    #[must_use]
    pub fn with_speculate_from(mut self, speculate_from: Permille) -> Self {
        self.speculate_from = speculate_from;
        self
    }

    /// With these rates.
    #[must_use]
    pub fn with_weights(mut self, weights: Weights) -> Self {
        self.weights = weights;
        self
    }

    /// With these blocking questions open.
    #[must_use]
    pub fn with_open_blocking(mut self, open_blocking: Vec<(QuestionId, ItemId)>) -> Self {
        self.open_blocking = open_blocking;
        self
    }

    /// With these blocking problems open.
    #[must_use]
    pub fn with_open_problems(mut self, open_problems: Vec<(ProblemId, ItemId)>) -> Self {
        self.open_problems = open_problems;
        self
    }

    /// With these items blocked on a branch's run whose item isn't known.
    #[must_use]
    pub fn with_blocked_on_branch(mut self, blocked_on_branch: Vec<(String, ItemId)>) -> Self {
        self.blocked_on_branch = blocked_on_branch;
        self
    }

    /// With these verdicts given.
    #[must_use]
    pub fn with_verdicts(mut self, verdicts: Vec<Given>) -> Self {
        self.verdicts = verdicts;
        self
    }
}

/// The kind of a `why`: its code in JSON (ADR-0187 §2).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Code {
    /// A hard edge not met.
    Blocked,
    /// Both write an `Exclusive` resource.
    Exclusive,
    /// Both say a word lifting at or over the hold.
    Lift,
    /// The pair's score.
    Score,
    /// No slot left.
    Cap,
    /// An open blocking question.
    Question,
    /// A blocker a worker found.
    Discovered,
    /// A cycle of hard edges.
    Cycle,
    /// An open blocking problem a run reported (ticket 3708).
    Problem,
    /// Its footprint couldn't be read: its command failed, or its answer
    /// isn't footprint v1 (ticket 0018). What it writes is unknown, so it
    /// is never started.
    #[serde(rename = "no-footprint")]
    NoFootprint,
    /// It needs the user (ticket 3732): a decision or a setup before its
    /// work starts, a sign-off before it lands. No plan holds an item with
    /// it since ticket 0089 (attended, the item runs and its worker asks);
    /// it is read in a plan written before.
    Human,
    /// It needs the user, who is away (hands-off, ticket 3732): nothing is
    /// asked, and it waits for the mode to return to attended.
    #[serde(rename = "hands-off")]
    HandsOff,
    /// Parked: starting it is the user's call (ticket 3732).
    Parked,
    /// It failed past its retry bound (ticket 3732): the user clears it
    /// once its cause is fixed.
    Failed,
    /// Off the course the user set, which doesn't fill idle slots (ticket
    /// 3732).
    #[serde(rename = "off-course")]
    OffCourse,
    /// A follow-up of a follow-up, past the generations the course takes
    /// (ticket 0055): it runs once the user names it in a `course` call.
    #[serde(rename = "follow-up-depth")]
    FollowUpDepth,
}

/// Why an item waits, or why an edge is there: one line of at most
/// [`crate::WHY_BYTES`] bytes, and its code.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Why {
    /// The kind of the first reason.
    pub code: Code,
    /// The line, `<item> waits: <reason>[; <reason>]`.
    pub line: String,
}

impl Why {
    /// A why of `code` reading `line`.
    pub fn new(code: Code, line: impl Into<String>) -> Self {
        Self {
            code,
            line: line.into(),
        }
    }
}

/// An item the plan holds, and why.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Held {
    /// The item.
    pub item: ItemId,
    /// Why it waits.
    pub why: Why,
}

impl Held {
    /// `item`, held for `why`.
    pub fn new(item: impl Into<ItemId>, why: Why) -> Self {
        Self {
            item: item.into(),
            why,
        }
    }
}

/// The kind of an edge (ADR-0187 §2).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeKind {
    /// From `blocked_by`.
    Hard,
    /// A shared `Exclusive` resource, or a shared word lifting at or over
    /// the hold: computed each plan.
    InferredExclusive,
    /// A pair score in `[speculate_from, hold_at)`: the later item runs
    /// as speculative, scored against the earlier. It orders nothing at
    /// landing (ticket 0125): whichever passes first lands first.
    Soft,
    /// A worker's report that it is blocked on another item.
    Discovered,
}

/// An edge: `to` waits for `from`, or, for a `Soft` one, `to` was scored
/// against `from` and lands when it passes, before or after it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Edge {
    /// The item that goes first.
    pub from: ItemId,
    /// The item that waits.
    pub to: ItemId,
    /// Its kind.
    pub kind: EdgeKind,
    /// Why it is there.
    pub why: Why,
    /// A hard edge whose blocker is doubted (engine 3570): it stays hard.
    #[serde(default)]
    pub doubted: bool,
}

impl Edge {
    /// An edge of `kind` from `from` to `to`, for `why`, not doubted.
    pub fn new(from: impl Into<ItemId>, to: impl Into<ItemId>, kind: EdgeKind, why: Why) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            kind,
            why,
            doubted: false,
        }
    }

    /// Marked doubted, or not.
    #[must_use]
    pub fn with_doubted(mut self, doubted: bool) -> Self {
        self.doubted = doubted;
        self
    }
}

/// A wave: what runs, what runs as speculative, what waits and why, and the
/// edges the planner saw.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// The items to start, in the order they were picked.
    pub run: Vec<ItemId>,
    /// The items to start as speculative, each scored against the items of
    /// its `Soft` edges: it lands when it passes, before or after them, and
    /// `land` merges the new main and reruns the checks either way (ticket
    /// 0125).
    pub speculative: Vec<ItemId>,
    /// Every other open item, in the planner's order, each with one why.
    pub held: Vec<Held>,
    /// The edges, sorted.
    pub edges: Vec<Edge>,
    /// The course's order of priority with the open items of each place, in
    /// the order they were looked at (ticket 0281); empty with no order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
    /// The items that start though something ahead of them hasn't, each with
    /// why (ticket 0281).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed_over: Vec<PassedOver>,
}

impl Plan {
    /// The empty plan.
    pub fn new() -> Self {
        Self::default()
    }
}
