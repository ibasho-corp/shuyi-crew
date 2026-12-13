//! The acceptance cases of Shuyi Engine's ticket 3568, copied from its
//! `crates/xtask/src/tickets/conflicts/tests.rs` (as of 2026-12-12), their
//! assertions unchanged.
//!
//! Where a case there predicts a ticket's footprint from its text, the item
//! here is that footprint written out: its `path:` entries, its resources
//! and its lift words. The resources and seeded lift words are those of the
//! engine's `tools/resources.ron` that the cases read. The cases of the
//! report, its rendering, open PRs, the precision file and the command are
//! the engine's own (the planner has none of them) and are not copied.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::model::{
    Lift, LiftWord, PathWeight, Resource, ResourceId, ResourceWeight, Weights, Word,
};

fn p(permille: u16) -> Permille {
    Permille::new(permille).unwrap_or(Permille::MAX)
}

/// The engine's resources the cases read.
fn graph() -> Graph {
    let strings = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<String>>();
    let words = |xs: &[&str]| xs.iter().map(|w| Word::new(*w)).collect::<Vec<Word>>();
    Graph::default().with_resources(vec![
        Resource::new("registry:contract-version", Mode::Exclusive)
            .with_globs(strings(&[
                "crates/cli/src/contract.rs",
                "crates/cli/schemas/versions.json",
                "docs/contract.md",
            ]))
            .with_words(words(&["contract version", "contract op", "mcp op"])),
        Resource::new("index:adr", Mode::Append).with_globs(strings(&["docs/adr/README.md"])),
        Resource::new("index:roadmap", Mode::Append)
            .with_globs(strings(&["docs/ROADMAP.md"]))
            .with_words(words(&["roadmap"])),
        Resource::new("index:cargo-lock", Mode::Append).with_globs(strings(&["Cargo.lock"])),
        Resource::new("area:hello-grid", Mode::Ordinary(p(100)))
            .with_globs(strings(&["examples/hello-grid/**"]))
            .with_words(words(&["hello-grid"])),
    ])
}

/// The engine's seeded lift words.
fn seeded() -> Vec<LiftWord> {
    [
        ("sprite", 4800, 13, 377),
        ("skin", 3100, 16, 244),
        ("schema", 2800, 18, 220),
        ("golden", 2300, 11, 181),
        ("contract", 2100, 72, 165),
        ("pack", 2000, 100, 157),
    ]
    .into_iter()
    .map(|(word, lift, support, rate)| LiftWord::new(word, Lift::new(lift), p(rate), support))
    .collect()
}

/// The repository's holds and seeded words, nothing learned.
fn resources() -> Params {
    Params::new(3).with_weights(Weights::new().with_seeded_words(seeded()))
}

/// What the engine's `WEIGHTS_TEXT` learned.
fn learned() -> Params {
    let weights = Weights::new()
        .with_seeded_words(seeded())
        .with_paths(vec![PathWeight::new("crates/x/src/a.rs", p(120), 9)])
        .with_words(vec![
            LiftWord::new("draw", Lift::new(3500), p(500), 6),
            LiftWord::new("pack", Lift::new(900), p(130), 40),
            LiftWord::new("sprite", Lift::new(1500), p(220), 12),
        ])
        .with_resources(vec![
            ResourceWeight::new("area:hello-grid", p(400), 7),
            ResourceWeight::new("registry:contract-version", p(100), 8),
        ]);
    Params::new(3).with_weights(weights)
}

/// A footprint as an item: its paths, its resources, its lift words.
fn ticket(id: &str, paths: &[&str], resources: &[&str], words: &[&str]) -> Item {
    let mut ids: Vec<ResourceId> = paths
        .iter()
        .map(|path| ResourceId::new(alloc::format!("path:{path}")))
        .collect();
    ids.extend(resources.iter().map(|r| ResourceId::new(*r)));
    Item::new(id)
        .with_resources(ids)
        .with_words(words.iter().map(|w| Word::new(*w)).collect())
}

fn verdict_with(a: &Item, b: &Item, with: &Params) -> Verdict {
    pair(a, b, &graph(), with)
}

fn verdict(a: &Item, b: &Item) -> Verdict {
    verdict_with(a, b, &resources())
}

const CONTRACT: &str = "crates/cli/src/contract.rs";
const A: &str = "crates/x/src/a.rs";
const B: &str = "crates/x/src/b.rs";
const C: &str = "crates/x/src/c.rs";
const D: &str = "crates/y/src/d.rs";

fn reasons(v: &Verdict) -> Vec<&str> {
    v.reasons.iter().map(String::as_str).collect()
}

#[test]
fn two_tickets_naming_the_contract_are_apart_by_its_registry() {
    // "Add an op to `crates/cli/src/contract.rs`." and "Rename one in
    // crates/cli/src/contract.rs."
    let footprint = |id| ticket(id, &[CONTRACT], &["registry:contract-version"], &[]);
    let v = verdict(&footprint("2001"), &footprint("2002"));
    assert!(!v.together);
    assert_eq!(v.score_permille.get(), 1000);
    assert_eq!(
        reasons(&v),
        ["both write registry:contract-version (exclusive)"]
    );
}

#[test]
fn sharing_only_the_adr_index_is_together() {
    let footprint = |id| ticket(id, &["docs/adr/README.md"], &["index:adr"], &[]);
    let v = verdict(&footprint("2001"), &footprint("2002"));
    assert_eq!(
        v,
        Verdict {
            together: true,
            score_permille: p(0),
            reasons: vec!["both write index:adr (append, 0)".to_string()],
        }
    );
}

#[test]
fn both_saying_sprite_is_apart_and_both_saying_book_together() {
    let v = verdict(
        &ticket("2001", &[A], &[], &["sprite"]),
        &ticket("2002", &[D], &[], &["sprite"]),
    );
    assert!(!v.together);
    assert_eq!(reasons(&v), ["both say \"sprite\" (lift 4.8)"]);
    // "book" is no lift word: neither footprint lists it.
    let v = verdict(
        &ticket("2001", &[A], &[], &[]),
        &ticket("2002", &[D], &[], &[]),
    );
    assert_eq!(
        v,
        Verdict {
            together: true,
            score_permille: p(0),
            reasons: Vec::new(),
        }
    );
}

#[test]
fn a_lower_lift_word_is_a_term_of_the_score() {
    let footprint = |id| ticket(id, &[A], &[], &["schema"]);
    let v = verdict(&footprint("2001"), &footprint("2002"));
    assert_eq!(
        v,
        Verdict {
            together: true,
            score_permille: p(493),
            reasons: vec![
                "both say \"schema\" (lift 2.8, P 220)".to_string(),
                "both write crates/x/src/a.rs (350)".to_string(),
            ],
        }
    );
    let footprint = |id| ticket(id, &[A, B], &[], &["schema"]);
    let v = verdict(&footprint("2001"), &footprint("2002"));
    assert_eq!((v.together, v.score_permille.get()), (false, 671));
}

#[test]
fn shared_rust_files_score_by_the_floored_product() {
    let one = verdict(
        &ticket("2001", &[A], &[], &[]),
        &ticket("2002", &[A], &[], &[]),
    );
    assert_eq!((one.together, one.score_permille.get()), (true, 350));
    let three = verdict(
        &ticket("2001", &[A, B, C], &[], &[]),
        &ticket("2002", &[A, B, C], &[], &[]),
    );
    assert_eq!((three.together, three.score_permille.get()), (false, 726));
    assert_eq!(score([350, 350, 350]), 726);
    // In ascending `p` whatever the order given (ADR-0187 §2): 900, 810,
    // 697; descending `p` would give 861, 774, 696.
    assert_eq!(score([139, 100, 100]), 303);
    assert_eq!(score([100, 139, 100]), 303);
    assert_eq!(score([]), 0);
    assert_eq!(score([1000, 10]), 1000);
}

#[test]
fn the_hold_holds_at_its_edge_on_both_sides() {
    let (a, b) = (
        ticket("2001", &[A], &[], &[]),
        ticket("2002", &[A], &[], &[]),
    );
    let mut held = resources().with_hold_at(p(350));
    assert!(!pair(&a, &b, &graph(), &held).together);
    held.hold_at = p(351);
    assert!(pair(&a, &b, &graph(), &held).together);

    let (a, b) = (
        ticket("2001", &[], &[], &["schema"]),
        ticket("2002", &[], &[], &["schema"]),
    );
    held.hold_lift = Lift::new(2800);
    assert_eq!(
        reasons(&pair(&a, &b, &graph(), &held)),
        ["both say \"schema\" (lift 2.8)"]
    );
    held.hold_lift = Lift::new(2801);
    let v = pair(&a, &b, &graph(), &held);
    assert_eq!((v.together, v.score_permille.get()), (true, 220));
}

#[test]
fn a_folder_counts_once_and_not_over_a_file_both_name() {
    let v = verdict(
        &ticket("2001", &["crates/x/"], &[], &[]),
        &ticket("2002", &[A, B], &[], &[]),
    );
    assert_eq!(reasons(&v), ["both write under crates/x/ (50)"]);
    assert_eq!(v.score_permille.get(), 50);
    let v = verdict(
        &ticket("2001", &["crates/x/", A], &[], &[]),
        &ticket("2002", &[A, B], &[], &[]),
    );
    assert_eq!(reasons(&v), ["both write crates/x/src/a.rs (350)"]);
}

#[test]
fn files_score_by_their_kind() {
    assert_eq!(file_permille("a/b.rs"), RS);
    assert_eq!(file_permille("README.md"), MARKDOWN);
    assert_eq!(file_permille(".github/workflows/ci.yml"), CI);
    assert_eq!(file_permille("Cargo.lock"), OTHER_FILE);
    assert_eq!(lift_times(2850), "2.85");
    assert_eq!(lift_times(3000), "3.0");
    // Not the engine's: the kind is read as `std::path` reads it.
    assert_eq!(file_permille(".rs"), OTHER_FILE);
    assert_eq!(file_permille("a/B.RS"), RS);
}

#[test]
fn a_file_both_name_scores_by_its_resource_even_unlisted() {
    // A path found after the resources were: the file still counts as its
    // resource.
    let both = ["docs/ROADMAP.md", "Cargo.lock"];
    let v = verdict(
        &ticket("2001", &both, &[], &[]),
        &ticket("2002", &both, &[], &[]),
    );
    assert_eq!(
        v,
        Verdict {
            together: true,
            score_permille: p(0),
            reasons: vec![
                "both write index:cargo-lock (append, 0)".to_string(),
                "both write index:roadmap (append, 0)".to_string(),
            ],
        }
    );
    let contract = ["crates/cli/schemas/versions.json"];
    let v = verdict(
        &ticket("2001", &contract, &[], &[]),
        &ticket("2002", &contract, &[], &[]),
    );
    assert_eq!(
        reasons(&v),
        ["both write registry:contract-version (exclusive)"]
    );
}

#[test]
fn globs_overlap_only_where_one_file_can_match_both() {
    // `*` never crosses a `/`: tests and benches share no file.
    assert!(!overlap("crates/*/tests/*.rs", "crates/*/benches/*.rs"));
    assert!(!overlap("crates/*/src/*.rs", "crates/*/src/*.md"));
    assert!(overlap("crates/*/tests/*.rs", "crates/x/"));
    assert!(!overlap("crates/*/tests/*.rs", "crates/x/src/"));
    assert!(overlap("docs/**", "docs/adr/*.md"));
    assert!(overlap("**/*.rs", "crates/x/"));
    assert!(overlap("crates/x/", "crates/x/src/"));
    assert!(!overlap("crates/x/", "crates/y/"));
    assert!(overlap("crates/a*/", "crates/*b/"));
    // The review's case: schema and one `.rs` file stay at 493, together.
    let a = ticket("2001", &[A, "crates/*/tests/*.rs"], &[], &["schema"]);
    let b = ticket("2002", &[A, "crates/*/benches/*.rs"], &[], &["schema"]);
    let v = verdict(&a, &b);
    assert_eq!((v.together, v.score_permille.get()), (true, 493), "{v:?}");
}

#[test]
fn an_apart_is_held_by_its_rule_or_its_score() {
    // The holds of the engine's `an_apart_is_trusted_only_for_…` case; the
    // trust is the engine's.
    let contract = |id| ticket(id, &[CONTRACT], &["registry:contract-version"], &[]);
    let v = verdict(&contract("2001"), &contract("2002"));
    assert_eq!(
        holds_of(&v),
        [Hold::Exclusive("registry:contract-version".to_string())]
    );
    let sprite = verdict(
        &ticket("2001", &[A], &[], &["sprite"]),
        &ticket("2002", &[D], &[], &["sprite"]),
    );
    assert_eq!(holds_of(&sprite), [Hold::Word("sprite".to_string())]);
    let footprint = |id| ticket(id, &[A, B], &[], &["schema"]);
    let scored = verdict(&footprint("2001"), &footprint("2002"));
    assert!(!scored.together, "{scored:?}");
    assert_eq!(holds_of(&scored), [Hold::Score]);
    let together = verdict(
        &ticket("2001", &[A], &[], &[]),
        &ticket("2002", &[D], &[], &[]),
    );
    assert_eq!(holds_of(&together), []);
}

#[test]
fn a_learned_rate_scores_a_file_in_place_of_its_kinds_prior() {
    let (a, b) = (
        ticket("2001", &[A], &[], &[]),
        ticket("2002", &[A], &[], &[]),
    );
    assert_eq!(verdict_with(&a, &b, &resources()).score_permille.get(), RS);
    let v = verdict_with(&a, &b, &learned());
    assert_eq!(
        reasons(&v),
        ["both write crates/x/src/a.rs (120, learned over 9 pairs)"]
    );
    assert_eq!((v.together, v.score_permille.get()), (true, 120));
    // A file the weights don't list keeps its prior.
    let (a, b) = (
        ticket("2001", &[B], &[], &[]),
        ticket("2002", &[B], &[], &[]),
    );
    assert_eq!(verdict_with(&a, &b, &learned()).score_permille.get(), RS);
}

#[test]
fn a_learned_rate_scores_an_ordinary_resource_in_place_of_its_seeded_one() {
    // `area:hello-grid` is seeded at 100; learned, 400.
    let footprint = |id| ticket(id, &[], &["area:hello-grid"], &[]);
    let (a, b) = (footprint("2001"), footprint("2002"));
    let v = verdict_with(&a, &b, &resources());
    assert_eq!(
        (v.score_permille.get(), reasons(&v)),
        (100, vec!["both write area:hello-grid (100)"])
    );
    let v = verdict_with(&a, &b, &learned());
    assert_eq!(
        reasons(&v),
        ["both write area:hello-grid (400, learned over 7 pairs)"]
    );
    assert_eq!((v.together, v.score_permille.get()), (true, 400));
    // An `Exclusive` resource stays exclusive, whatever its learned rate.
    let footprint = |id| ticket(id, &[], &["registry:contract-version"], &["contract"]);
    let v = verdict_with(&footprint("2001"), &footprint("2002"), &learned());
    assert!(!v.together);
    assert!(
        v.reasons
            .contains(&"both write registry:contract-version (exclusive)".to_string()),
        "{:?}",
        v.reasons
    );
}

#[test]
fn a_learned_word_replaces_the_seeded_one_and_adds_its_own() {
    // Seeded, `sprite` lifts 4.8 and holds; learned, 1.5 and is a term.
    // "Draw a sprite." says `draw` too, a lift word once learned.
    let (a, b) = (
        ticket("2001", &[], &[], &["draw", "sprite"]),
        ticket("2002", &[], &[], &["sprite"]),
    );
    assert!(!verdict_with(&a, &b, &resources()).together);
    let v = verdict_with(&a, &b, &learned());
    assert_eq!(
        v,
        Verdict {
            together: true,
            score_permille: p(220),
            reasons: vec!["both say \"sprite\" (lift 1.5, P 220)".to_string()],
        }
    );
    // `draw` is no seeded word: learned at 3.5, it holds.
    let footprint = |id| ticket(id, &[], &[], &["draw"]);
    let (a, b) = (footprint("2001"), footprint("2002"));
    let v = verdict_with(&a, &b, &learned());
    assert_eq!(reasons(&v), ["both say \"draw\" (lift 3.5)"]);
    assert!(verdict_with(&a, &b, &resources()).together);
    // `pack`, seeded at 2.0, learned at 0.9: no lift word at all.
    let footprint = |id| ticket(id, &[], &[], &["pack"]);
    let (a, b) = (footprint("2001"), footprint("2002"));
    let v = verdict_with(&a, &b, &resources());
    assert_eq!(v.score_permille.get(), 157);
    let v = verdict_with(&a, &b, &learned());
    assert_eq!((v.score_permille.get(), v.reasons.len()), (0, 0));
    let graph = graph();
    let learned = learned();
    let words: Vec<&str> = lift_words_in_use(&graph, &learned.weights)
        .iter()
        .map(|w| w.word.as_str())
        .collect();
    assert_eq!(
        words,
        ["contract", "draw", "golden", "schema", "skin", "sprite"]
    );
}

// Not the engine's: the planner's own cases of the copy.

#[test]
fn a_semantic_resource_scores_as_an_ordinary_one() {
    let graph = Graph::default().with_resources(vec![Resource::new(
        "golden:replays",
        Mode::Semantic(p(400)),
    )]);
    let footprint = |id| ticket(id, &[], &["golden:replays"], &[]);
    let v = pair(&footprint("1"), &footprint("2"), &graph, &resources());
    assert_eq!(
        (v.together, v.score_permille.get(), reasons(&v)),
        (true, 400, vec!["both write golden:replays (400)"])
    );
}

#[test]
fn the_fold_is_the_floored_product_for_every_pair_of_rates() {
    // Every pair in 0..=1000: the fold is `1000 − ⌊⌊1000·(1000−lo)/1000⌋
    // ·(1000−hi)/1000⌋`, lo ≤ hi, whatever the order given, and never
    // over 1000 nor under either rate.
    for x in 0..=1000_u16 {
        for y in 0..=1000_u16 {
            let (lo, hi) = (u32::from(x.min(y)), u32::from(x.max(y)));
            let product = (1000 - lo) * (1000 - hi) / 1000;
            let expected = u16::try_from(1000 - product).unwrap_or(1000);
            assert_eq!(score([x, y]), expected, "{x} {y}");
            assert_eq!(score([y, x]), expected, "{y} {x}");
            assert!(expected >= x.max(y) && expected <= 1000, "{x} {y}");
        }
    }
}
