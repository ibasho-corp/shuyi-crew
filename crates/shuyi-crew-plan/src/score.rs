//! The pair score: ticket 3568's, copied unchanged from Shuyi Engine's
//! `crates/xtask/src/tickets/conflicts.rs` (as of 2026-12-12), over the
//! planner's [`Item`]s in place of the engine's footprints.
//!
//! What changed in the copy, and only this: a footprint's paths are an
//! item's `path:` entries and its resources the item's other ids, with the
//! kind and globs of [`Graph::resources`]; the learned rates and the lift
//! words are [`Params::weights`]; the holds are [`Params::hold_at`] and
//! [`Params::hold_lift`]; a file's kind is read without `std::path`; and a
//! lookup among duplicates takes the least, so the order given never
//! matters.
//!
//! [`pair`] turns two items into a verdict:
//! 1. **apart** when both write an `Exclusive` resource;
//! 2. **apart** when both say a lift word whose lift is at least
//!    [`Params::hold_lift`];
//! 3. else a score, `1000 − Π(1000 − p)` over what both write, **apart** at
//!    or above [`Params::hold_at`]. Each `p`:
//!    - a resource both write (both list it, or a file both name is one of
//!      its globs): its learned rate when `Ordinary` or `Semantic`, else its
//!      seeded rate, or 0 when `Append`. Its files then count once, as the
//!      resource;
//!    - a file both name: its learned rate, else by its kind, [`RS`],
//!      [`MARKDOWN`], [`CI`] or [`OTHER_FILE`];
//!    - a folder or a glob one names and the other writes in, and no file
//!      both name is under: [`FOLDER`], once for the outermost;
//!    - a lift word both say, under the hold: its `p`.
//!
//!    The lift words are the learned ones, then the seeded ones the
//!    weights don't measure ([`lift_words_in_use`]).
//!
//!    The terms fold from 1000 in ascending `p`, `acc × (1000 − p) / 1000`
//!    floored to whole permille after each step (ADR-0187 §2).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::glob::matches;
use crate::model::{Graph, Item, LiftWord, Mode, Params, Permille, Weights, Word};

/// P(conflict), in permille, of two items writing one Rust file: the
/// registries aside, Rust source was where most conflicts were (Shuyi
/// Engine's study of 2026-11-28, §3.1).
pub const RS: u16 = 350;
/// Of a Markdown file.
pub const MARKDOWN: u16 = 300;
/// Of CI's workflow (`ci.yml`).
pub const CI: u16 = 100;
/// Of any other file (data, a manifest, a lock file). Not measured: a
/// file's learned rate replaces it.
pub const OTHER_FILE: u16 = 200;
/// Of a folder or a glob both write in, without naming one file both
/// write. Not measured either: low, as two items in one crate mostly change
/// different files.
pub const FOLDER: u16 = 50;

/// Whether two items may run together, their score, and why: 3568's
/// verdict, and the shape of its JSON (`together`, `score_permille`,
/// `reasons`).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Verdict {
    /// Whether they may run together.
    pub together: bool,
    /// The score; 1000 when a rule holds them apart.
    pub score_permille: Permille,
    /// Sorted. When a rule holds them apart, only the rules.
    #[serde(default)]
    pub reasons: Vec<String>,
}

impl Verdict {
    /// Together or not, at `score`, with no reason.
    pub fn new(together: bool, score: Permille) -> Self {
        Self {
            together,
            score_permille: score,
            reasons: Vec::new(),
        }
    }

    /// With these reasons.
    #[must_use]
    pub fn with_reasons(mut self, reasons: Vec<String>) -> Self {
        self.reasons = reasons;
        self
    }
}

/// What held an `apart`: a rule, or the score.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Both write this `Exclusive` resource.
    Exclusive(String),
    /// Both say this word, lifting at or over the hold.
    Word(String),
    /// The score.
    Score,
}

/// What held `verdict` apart, read from its reasons ([`pair`] writes them):
/// its rules, else the score. Nothing when it is together.
pub fn holds_of(verdict: &Verdict) -> Vec<Hold> {
    if verdict.together {
        return Vec::new();
    }
    let rules: Vec<Hold> = verdict
        .reasons
        .iter()
        .filter_map(|reason| {
            if let Some(id) = reason
                .strip_prefix("both write ")
                .and_then(|r| r.strip_suffix(" (exclusive)"))
            {
                return Some(Hold::Exclusive(id.to_string()));
            }
            // A word under the hold is a term of the score: `(lift x, P p)`.
            let word = reason.strip_prefix("both say \"")?;
            if reason.contains(", P ") {
                return None;
            }
            Some(Hold::Word(word.split('"').next()?.to_string()))
        })
        .collect();
    if rules.is_empty() {
        alloc::vec![Hold::Score]
    } else {
        rules
    }
}

/// The verdict on items `a` and `b`, with `graph`'s resources and
/// `params`' weights and holds.
pub fn pair<'x>(a: &'x Item, b: &'x Item, graph: &'x Graph, params: &'x Params) -> Verdict {
    let mut holds = Vec::new();
    let mut terms: Vec<(u16, String)> = Vec::new();
    let (a_paths, b_paths) = (a.paths(), b.paths());

    // Files both name.
    let mine: BTreeSet<&str> = a_paths.iter().copied().collect();
    let files: Vec<&str> = b_paths
        .iter()
        .copied()
        .filter(|p| is_file(p) && mine.contains(p))
        .collect();

    // Resources both write: both list it, or a file both name is one of
    // its (a path found after the resources were).
    let theirs: BTreeSet<&str> = b.listed().into_iter().collect();
    let mut shared: BTreeMap<&str, Mode> = a
        .listed()
        .into_iter()
        .filter(|id| theirs.contains(id))
        .filter_map(|id| graph.resource(id).map(|r| (id, r.mode)))
        .collect();
    // (With no file both name, no glob can match one.)
    if !files.is_empty() {
        let mut resources: Vec<_> = graph.resources.iter().collect();
        resources.sort();
        for resource in resources {
            let globs = &resource.globs;
            if files.iter().any(|f| globs.iter().any(|g| matches(g, f))) {
                shared.insert(resource.id.as_str(), resource.mode);
            }
        }
    }
    let mut shared_globs: Vec<&str> = Vec::new();
    for (id, mode) in shared {
        match mode {
            Mode::Exclusive => holds.push(format!("both write {id} (exclusive)")),
            Mode::Append => terms.push((0, format!("both write {id} (append, 0)"))),
            Mode::Ordinary(p) | Mode::Semantic(p) => {
                terms.push(ordinary_term(id, p.get(), &params.weights));
            }
        }
        if let Some(known) = graph.resource(id) {
            shared_globs.extend(known.globs.iter().map(String::as_str));
        }
    }

    // Lift words both say.
    lift_terms(a, b, graph, params, &mut holds, &mut terms);

    if !holds.is_empty() {
        holds.sort();
        return Verdict {
            together: false,
            score_permille: Permille::MAX,
            reasons: holds,
        };
    }

    let covered = |entry: &str| shared_globs.iter().any(|glob| inside(entry, glob));
    for file in files.iter().filter(|f| !covered(f)) {
        let learned = params
            .weights
            .paths
            .iter()
            .filter(|p| p.path == *file)
            .min();
        let (p, why) = if let Some(learned) = learned {
            let p = learned.rate.get();
            (p, format!("{p}, learned over {} pairs", learned.support))
        } else {
            let p = file_permille(file);
            (p, p.to_string())
        };
        terms.push((p, format!("both write {file} ({why})")));
    }
    // Folders and globs: the broader of each overlap, the outermost once.
    let mut keys: Vec<&str> = Vec::new();
    for x in &a_paths {
        for y in &b_paths {
            let (x, y) = (*x, *y);
            if (is_file(x) && is_file(y)) || !overlap(x, y) {
                continue;
            }
            keys.push(broader(x, y));
        }
    }
    keys.sort_by_key(|k| (literal(k).len(), *k));
    keys.dedup();
    let mut kept: Vec<&str> = Vec::new();
    for key in keys {
        let nested = kept.iter().any(|k| literal(key).starts_with(literal(k)));
        if !nested && !covered(key) && !files.iter().any(|f| overlap(key, f)) {
            kept.push(key);
        }
    }
    for key in kept {
        terms.push((FOLDER, format!("both write under {key} ({FOLDER})")));
    }

    let score_permille = score(terms.iter().map(|(p, _)| *p));
    let mut reasons: Vec<String> = terms.into_iter().map(|(_, r)| r).collect();
    reasons.sort();
    Verdict {
        together: score_permille < params.hold_at.get(),
        score_permille: Permille::saturating(score_permille),
        reasons,
    }
}

/// The lift words both `a` and `b` say: a hold for each at or over
/// [`Params::hold_lift`], else a term of the score.
fn lift_terms(
    a: &Item,
    b: &Item,
    graph: &Graph,
    params: &Params,
    holds: &mut Vec<String>,
    terms: &mut Vec<(u16, String)>,
) {
    if a.words.is_empty() || b.words.is_empty() {
        // No word both say.
        return;
    }
    let lifts = lift_words_in_use(graph, &params.weights);
    let mut said: Vec<&str> = a.words.iter().map(Word::as_str).collect();
    said.sort_unstable();
    said.dedup();
    for word in said
        .into_iter()
        .filter(|w| b.words.iter().any(|x| x.as_str() == *w))
    {
        let Some(lift) = lifts.iter().find(|l| l.word.as_str() == word) else {
            continue;
        };
        let times = lift_times(lift.lift.get());
        if lift.lift >= params.hold_lift {
            holds.push(format!("both say \"{word}\" (lift {times})"));
        } else {
            let p = lift.p.get();
            terms.push((p, format!("both say \"{word}\" (lift {times}, P {p})")));
        }
    }
}

/// The term of an `Ordinary` resource `id` seeded at `seeded`: its learned
/// rate, else its seeded one.
fn ordinary_term(id: &str, seeded: u16, weights: &Weights) -> (u16, String) {
    match weights
        .resources
        .iter()
        .filter(|r| r.id.as_str() == id)
        .min()
    {
        Some(learned) => {
            let p = learned.rate.get();
            let n = learned.support;
            (p, format!("both write {id} ({p}, learned over {n} pairs)"))
        }
        None => (seeded, format!("both write {id} ({seeded})")),
    }
}

/// The lift words [`pair`] weighs, sorted: each learned word lifting over
/// the base rate that no resource says (a word is counted once), then each
/// seeded word the weights don't measure.
pub fn lift_words_in_use<'x>(graph: &'x Graph, weights: &'x Weights) -> Vec<&'x LiftWord> {
    let resource_words: BTreeSet<String> = graph
        .resources
        .iter()
        .flat_map(|r| r.words.iter().map(|w| singular(w.as_str())))
        .collect();
    let learned: BTreeSet<String> = weights
        .words
        .iter()
        .map(|w| singular(w.word.as_str()))
        .collect();
    let mut words: Vec<&LiftWord> = weights
        .words
        .iter()
        .filter(|w| w.lift.get() > 1000 && !resource_words.contains(&singular(w.word.as_str())))
        .chain(
            weights
                .seeded_words
                .iter()
                .filter(|w| !learned.contains(&singular(w.word.as_str()))),
        )
        .collect();
    // By word, then the whole entry, so a duplicate reads the same in any
    // order.
    words.sort();
    words
}

/// A word lower-cased, without a plural `s`.
fn singular(word: &str) -> String {
    let word = word.to_lowercase();
    word.strip_suffix('s').unwrap_or(&word).to_string()
}

/// `1000 − Π(1000 − p)`: from `acc = 1000`, each `p` in ascending order,
/// `acc = acc × (1000 − p) / 1000` floored after each step (ADR-0187 §2).
pub fn score(ps: impl IntoIterator<Item = u16>) -> u16 {
    let mut terms: Vec<u32> = ps
        .into_iter()
        .map(|p| 1000 - u32::from(p.min(1000)))
        .collect();
    // Ascending `p` is descending `1000 − p`.
    terms.sort_unstable_by(|x, y| y.cmp(x));
    let product = terms.into_iter().fold(1000, |acc, t| acc * t / 1000);
    // The product never exceeds 1000.
    u16::try_from(1000 - product).unwrap_or(1000)
}

/// A lift in permille as times the base rate: 4800 is `4.8`, 2850 `2.85`.
pub(crate) fn lift_times(permille: u32) -> String {
    let hundredths = permille % 1000 / 10;
    if hundredths.is_multiple_of(10) {
        format!("{}.{}", permille / 1000, hundredths / 10)
    } else {
        format!("{}.{hundredths:02}", permille / 1000)
    }
}

/// P(conflict) of two items writing `file`, by its kind: the prior.
fn file_permille(file: &str) -> u16 {
    let name = file.rsplit('/').next().unwrap_or(file);
    // As `std::path::Path::extension`: none for `.hidden`, `""` for `a.`.
    let extension = name
        .rfind('.')
        .filter(|at| *at > 0)
        .map(|at| &name[at + 1..]);
    let is = |e: &str| extension.is_some_and(|x| x.eq_ignore_ascii_case(e));
    if name == "ci.yml" {
        CI
    } else if is("rs") {
        RS
    } else if is("md") {
        MARKDOWN
    } else {
        OTHER_FILE
    }
}

/// A path entry is a file (`a/b.rs`), a folder (`a/b/`) or a glob.
fn is_file(entry: &str) -> bool {
    !entry.ends_with('/') && !entry.contains('*')
}

/// What an entry holds for sure: a file whole, a folder whole, a glob up to
/// its first `*`.
fn literal(entry: &str) -> &str {
    entry.find('*').map_or(entry, |at| &entry[..at])
}

/// Whether entries `x` and `y` can name one file.
pub fn overlap(x: &str, y: &str) -> bool {
    match (is_file(x), is_file(y)) {
        (true, true) => x == y,
        (true, false) => holds(y, x),
        (false, true) => holds(x, y),
        (false, false) => patterns_meet(&pattern(x), &pattern(y)),
    }
}

/// A folder or a glob as glob segments: folder `a/b/` is `a/b/**`.
fn pattern(entry: &str) -> Vec<&str> {
    match entry.strip_suffix('/') {
        Some(folder) => folder.split('/').chain(["**"]).collect(),
        None => entry.split('/').collect(),
    }
}

/// Whether some path matches both segment lists: a `**` any number of
/// segments, none included; other segments one each.
fn patterns_meet(x: &[&str], y: &[&str]) -> bool {
    match (x.split_first(), y.split_first()) {
        (None, None) => true,
        (Some((&"**", rest)), _) => {
            patterns_meet(rest, y) || (!y.is_empty() && patterns_meet(x, &y[1..]))
        }
        (_, Some((&"**", rest))) => {
            patterns_meet(x, rest) || (!x.is_empty() && patterns_meet(&x[1..], y))
        }
        (Some((a, x_rest)), Some((b, y_rest))) => {
            segments_meet(a, b) && patterns_meet(x_rest, y_rest)
        }
        _ => false,
    }
}

/// Whether some segment matches both segment globs (`*` never crosses a
/// `/`). Two with a `*` each meet when their ends before the first `*`
/// and after the last can agree: it may say yes where no segment fits
/// both, never no where one does.
fn segments_meet(a: &str, b: &str) -> bool {
    match (a.contains('*'), b.contains('*')) {
        (false, _) => matches(b, a),
        (_, false) => matches(a, b),
        (true, true) => {
            let ends = |s: &str| {
                let (head, _) = s.split_once('*').unwrap_or((s, ""));
                let (_, tail) = s.rsplit_once('*').unwrap_or(("", s));
                (head.to_string(), tail.to_string())
            };
            let ((head_a, tail_a), (head_b, tail_b)) = (ends(a), ends(b));
            (head_a.starts_with(&head_b) || head_b.starts_with(&head_a))
                && (tail_a.ends_with(&tail_b) || tail_b.ends_with(&tail_a))
        }
    }
}

/// Whether folder or glob `entry` holds file `file`.
fn holds(entry: &str, file: &str) -> bool {
    if entry.contains('*') {
        matches(entry, file)
    } else {
        file.starts_with(entry)
    }
}

/// Of two overlapping entries, not both files, the one that holds the
/// other's region.
fn broader<'a>(x: &'a str, y: &'a str) -> &'a str {
    if is_file(x) {
        y
    } else if is_file(y) || (literal(x).len(), x) <= (literal(y).len(), y) {
        x
    } else {
        y
    }
}

/// Whether every file `entry` can name is one resource glob `glob` holds.
fn inside(entry: &str, glob: &str) -> bool {
    if is_file(entry) {
        matches(glob, entry)
    } else {
        // `**` at or above the folder holds what is under it.
        matches(glob, &format!("{}\u{0}", literal(entry)))
    }
}

#[cfg(test)]
mod tests;
