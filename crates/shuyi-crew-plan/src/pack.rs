//! `shuyi-crew context` (ticket 3706, Shuyi Engine's ADR-0187 §4): what
//! one item needs, in one pack within a byte budget.
//!
//! The program gathers each section through the project's commands and
//! the store, digests it, and hands it here; this module lays the pack out
//! in a fixed section order ([`Section::ORDER`]), cuts it to the budget in
//! a fixed cut order ([`Section::CUT`]), and closes it with a block that
//! restates the goal, the acceptance and the standing rules once, says
//! what was cut and where its whole is, and gives the read id.
//!
//! The item, its acceptance and the standing rules are never cut: a pack
//! whose fixed part is still over the budget is printed whole, with a
//! warning naming each section's size. The budget bounds this generator,
//! not the worker's context: the pack's byte count is for the conductor
//! and the evals ([`Pack::bytes`]), never in [`Pack::text`].

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use serde::Serialize;

/// The default budget, in bytes (ADR-0187 §4, `engine#3513`'s reading
/// budget). Set by the ADR; no round of 3717 has measured it.
pub const PACK_BUDGET: usize = 24_576;

/// The journal events a pack shows, newest first; `--section journal`
/// prints them all.
pub const JOURNAL_EVENTS: usize = 20;

/// The hex digits of a section's digest that its heading and the pack's
/// digest keep.
pub const SHORT: usize = 12;

/// A section of the pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    /// The item and its acceptance.
    Item,
    /// The standing rules, verbatim (the charter).
    Rules,
    /// The decisions governing the item's paths.
    Decisions,
    /// The footprint's files as outlines.
    Outlines,
    /// The docs hits, at the pinned revision.
    Docs,
    /// The last journal events on the item's resources.
    Journal,
}

impl Section {
    /// The sections, in the order the pack prints them.
    pub const ORDER: [Self; 6] = [
        Self::Item,
        Self::Rules,
        Self::Decisions,
        Self::Outlines,
        Self::Docs,
        Self::Journal,
    ];

    /// The sections a pack over its budget cuts, in this order: the first
    /// is cut first, from its end. The item and the rules are never cut.
    pub const CUT: [Self; 4] = [Self::Outlines, Self::Docs, Self::Journal, Self::Decisions];

    /// Its name, as `--section` and `--json` write it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Rules => "rules",
            Self::Decisions => "decisions",
            Self::Outlines => "outlines",
            Self::Docs => "docs",
            Self::Journal => "journal",
        }
    }

    /// The section named `name`, if one is.
    pub fn named(name: &str) -> Option<Self> {
        Self::ORDER.into_iter().find(|s| s.name() == name)
    }

    /// Whether it is never cut: the item (and its acceptance) and the
    /// standing rules.
    pub const fn fixed(self) -> bool {
        matches!(self, Self::Item | Self::Rules)
    }

    /// Its heading in the pack.
    const fn heading(self) -> &'static str {
        match self {
            Self::Item => "The item and its acceptance",
            Self::Rules => "Standing rules",
            Self::Decisions => "Decisions governing its paths",
            Self::Outlines => "Its footprint's files, outlined",
            Self::Docs => "Docs",
            Self::Journal => "Last journal events on its resources",
        }
    }
}

/// A section as the program gathered it, whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Which section.
    pub section: Section,
    /// Its text, whole.
    pub text: String,
    /// The digest of its text, `sha256:<hex>`.
    pub digest: String,
    /// Where its whole is: the call that prints it.
    pub reference: String,
}

/// The read id the pack issues, since it prints the rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadId {
    /// `R<n>`.
    pub read: String,
    /// The worker it is issued to.
    pub worker: String,
}

/// What the program gathered, for [`pack`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackInput {
    /// The item's id.
    pub item: String,
    /// The item's goal, one line.
    pub goal: String,
    /// The item's acceptance, a line each.
    pub acceptance: Vec<String>,
    /// The sections to print, in any order: every section, or with
    /// `--since` the ones that changed.
    pub parts: Vec<Part>,
    /// The sections `--since` left out, unchanged.
    pub left_out: Vec<Section>,
    /// The charter's rules' ids, for the closing block.
    pub rules: Vec<String>,
    /// The charter's digest.
    pub charter: String,
    /// The read id issued, when the rules are printed.
    pub read: Option<ReadId>,
    /// The pack's digest ([`pack_digest`]).
    pub digest: String,
}

/// The pack, as printed and as `--json` describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pack {
    /// What the worker reads: never its byte count.
    pub text: String,
    /// The bytes of `text`.
    pub bytes: u64,
    /// The budget, in bytes.
    pub budget: u64,
    /// Each section printed, in order.
    pub sections: Vec<Shown>,
    /// The bytes of the closing block.
    pub closing_bytes: u64,
    /// What was cut, in the cut order.
    pub cut: Vec<Cut>,
    /// The warnings: a fixed part over the budget.
    pub warnings: Vec<String>,
}

/// A section as the pack prints it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    /// Which section.
    pub section: Section,
    /// The digest of its whole.
    pub digest: String,
    /// Where its whole is.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Its bytes in the pack, heading included; 0 when cut whole.
    pub bytes: u64,
    /// Its bytes uncut, heading included.
    pub whole_bytes: u64,
    /// Its whole's lines.
    pub lines: u64,
    /// The lines the pack kept.
    pub kept: u64,
}

/// A section cut, in part or whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Cut {
    /// Which section.
    pub section: Section,
    /// The lines kept: 0 when cut whole.
    pub kept: u64,
    /// Its whole's lines.
    pub lines: u64,
    /// Where its whole is.
    #[serde(rename = "ref")]
    pub reference: String,
}

/// The first [`SHORT`] hex digits of `digest` (`sha256:<hex>`).
pub fn short(digest: &str) -> &str {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    hex.get(..SHORT).unwrap_or(hex)
}

/// The pack's digest: `pack:` and each section's short digest, in
/// [`Section::ORDER`], joined by `.`. `--since` reads the sections'
/// digests back from it ([`read_since`]), so no state keeps a pack.
pub fn pack_digest(digests: &[(Section, &str)]) -> String {
    let mut out = String::from("pack:");
    for (i, section) in Section::ORDER.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        let digest = digests
            .iter()
            .find(|(s, _)| s == section)
            .map_or("", |(_, d)| short(d));
        out.push_str(digest);
    }
    out
}

/// Each section's short digest in a pack's digest, in [`Section::ORDER`];
/// `None` when it isn't one.
pub fn read_since(digest: &str) -> Option<Vec<(Section, String)>> {
    let rest = digest.strip_prefix("pack:")?;
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() != Section::ORDER.len() {
        return None;
    }
    let hex = |p: &str| p.len() == SHORT && p.bytes().all(|b| b.is_ascii_hexdigit());
    if !parts.iter().all(|p| hex(p)) {
        return None;
    }
    Some(
        Section::ORDER
            .into_iter()
            .zip(parts)
            .map(|(s, p)| (s, p.to_ascii_lowercase()))
            .collect(),
    )
}

/// The item's section: its id and title, its goal when it isn't the
/// title, its text, then its acceptance. Every field it is given is
/// shown, so a change to any one alone changes the section's digest; an
/// item the project doesn't print passes no goal.
pub fn item_text(item: &str, title: &str, goal: &str, text: &str, acceptance: &[String]) -> String {
    let (title, goal) = (title.trim(), goal.trim());
    let mut out = if title.is_empty() {
        format!("{item}\n")
    } else {
        format!("{item}: {title}\n")
    };
    if !goal.is_empty() && goal != title {
        let _ = writeln!(out, "Goal: {goal}");
    }
    let text = text.trim_matches('\n');
    if !text.trim().is_empty() {
        out.push('\n');
        out.push_str(text);
        out.push('\n');
    }
    out.push('\n');
    acceptance_lines(&mut out, acceptance);
    out
}

/// `Acceptance:` and a list line each, or that none is given.
fn acceptance_lines(out: &mut String, acceptance: &[String]) {
    if acceptance.is_empty() {
        out.push_str("Acceptance: none given.\n");
        return;
    }
    out.push_str("Acceptance:\n");
    for line in acceptance {
        let mut lines = line.trim().lines();
        let _ = writeln!(out, "- {}", lines.next().unwrap_or_default());
        for more in lines {
            let _ = writeln!(out, "  {}", more.trim_end());
        }
    }
}

/// The pack of `input`, kept to `budget` bytes: the outlines are cut
/// first, then the docs, the journal and the decisions, each from its end,
/// a line at a time, until the pack fits. A section cut to no line is
/// left out, heading and all. The item, the rules and the closing block
/// are never cut: a pack still over the budget is whole, and warns naming
/// each section's size.
pub fn pack(input: &PackInput, budget: usize) -> Pack {
    let parts: Vec<&Part> = Section::ORDER
        .iter()
        .filter_map(|s| input.parts.iter().find(|p| p.section == *s))
        .collect();
    let lines: Vec<Vec<&str>> = parts.iter().map(|p| p.text.lines().collect()).collect();
    let mut kept: Vec<usize> = lines.iter().map(Vec::len).collect();
    let mut out = render(input, &parts, &lines, &kept);
    let whole = out.sizes.clone();
    for section in Section::CUT {
        let Some(i) = parts.iter().position(|p| p.section == section) else {
            continue;
        };
        while out.text.len() > budget && kept[i] > 0 {
            let over = out.text.len() - budget;
            let mut freed = 0;
            while kept[i] > 0 && freed < over {
                kept[i] -= 1;
                freed += lines[i][kept[i]].len() + 1;
            }
            out = render(input, &parts, &lines, &kept);
        }
    }
    let sections: Vec<Shown> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| Shown {
            section: p.section,
            digest: p.digest.clone(),
            reference: p.reference.clone(),
            bytes: out.sizes[i] as u64,
            whole_bytes: whole[i] as u64,
            lines: lines[i].len() as u64,
            kept: kept[i] as u64,
        })
        .collect();
    let mut warnings = Vec::new();
    if out.text.len() > budget {
        let mut sizes = String::new();
        for s in &sections {
            let _ = if s.bytes == s.whole_bytes {
                write!(sizes, "{} {} bytes, ", s.section.name(), s.bytes)
            } else {
                write!(
                    sizes,
                    "{} {} of {} bytes, ",
                    s.section.name(),
                    s.bytes,
                    s.whole_bytes
                )
            };
        }
        let _ = write!(sizes, "closing {} bytes", out.closing);
        warnings.push(format!(
            "the pack of {} is {} bytes, over its budget of {budget} after every cut it may make; \
             the item, its acceptance and the standing rules are never cut, so it is \
             printed whole: {sizes}",
            input.item,
            out.text.len()
        ));
    }
    Pack {
        bytes: out.text.len() as u64,
        budget: budget as u64,
        cut: cuts(&parts, &lines, &kept),
        closing_bytes: out.closing as u64,
        sections,
        warnings,
        text: out.text,
    }
}

/// The sections cut, in the cut order.
fn cuts(parts: &[&Part], lines: &[Vec<&str>], kept: &[usize]) -> Vec<Cut> {
    Section::CUT
        .iter()
        .filter_map(|section| {
            let i = parts.iter().position(|p| p.section == *section)?;
            (kept[i] < lines[i].len()).then(|| Cut {
                section: *section,
                kept: kept[i] as u64,
                lines: lines[i].len() as u64,
                reference: parts[i].reference.clone(),
            })
        })
        .collect()
}

/// A pack rendered: its text, each part's bytes, the closing block's.
struct Rendered {
    text: String,
    sizes: Vec<usize>,
    closing: usize,
}

/// The pack's text with `kept` lines of each part.
fn render(input: &PackInput, parts: &[&Part], lines: &[Vec<&str>], kept: &[usize]) -> Rendered {
    let mut text = format!("# Context pack: {}\n\n", input.item);
    let mut sizes = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let before = text.len();
        let all = lines[i].len();
        if kept[i] > 0 || all == 0 {
            let _ = writeln!(
                text,
                "## {} (sha256:{}; whole: `{}`)\n",
                part.section.heading(),
                short(&part.digest),
                part.reference
            );
            if all == 0 {
                text.push_str("(empty)\n");
            }
            for line in &lines[i][..kept[i]] {
                text.push_str(line);
                text.push('\n');
            }
            if kept[i] < all {
                let _ = writeln!(
                    text,
                    "[cut here: {} more of {all} lines; whole: `{}`]",
                    all - kept[i],
                    part.reference
                );
            }
            text.push('\n');
        }
        sizes.push(text.len() - before);
    }
    let before = text.len();
    closing(&mut text, input, parts, lines, kept);
    let closing = text.len() - before;
    Rendered {
        text,
        sizes,
        closing,
    }
}

/// The closing block: the goal, the acceptance and the standing rules
/// restated once, the read id, what was cut and where, and the digest.
/// The rules are restated by their ids: printed whole above and never
/// cut, a second copy would double a long charter (Shuyi Engine's is
/// 557 rules, 94 KB).
fn closing(
    out: &mut String,
    input: &PackInput,
    parts: &[&Part],
    lines: &[Vec<&str>],
    kept: &[usize],
) {
    out.push_str("## Before you start\n\n");
    let _ = writeln!(out, "Goal: {}", input.goal.trim());
    acceptance_lines(out, &input.acceptance);
    let item = &input.item;
    if input.left_out.contains(&Section::Rules) {
        let _ = writeln!(
            out,
            "Standing rules: unchanged since that pack (charter sha256:{}), not printed \
             again, so no read id is issued: read `shuyi-crew charter` for one.",
            short(&input.charter)
        );
    } else if input.rules.is_empty() {
        let _ = writeln!(
            out,
            "Standing rules: as printed above (charter sha256:{}).",
            short(&input.charter)
        );
    } else {
        let ids: Vec<String> = input.rules.iter().map(|id| format!("`{id}`")).collect();
        let _ = writeln!(
            out,
            "Standing rules (charter sha256:{}), each printed whole above: {}.",
            short(&input.charter),
            ids.join(", ")
        );
    }
    if let Some(read) = &input.read {
        let _ = writeln!(
            out,
            "Read id: {} for worker {}: quote `--ack {}` on each state-changing call; a \
             compaction or a change of the charter expires it.",
            read.read, read.worker, read.read
        );
    }
    if !input.left_out.is_empty() {
        let names: Vec<&str> = input.left_out.iter().map(|s| s.name()).collect();
        let _ = writeln!(
            out,
            "unchanged since that pack, not printed: {}",
            names.join(", ")
        );
    }
    let mut cut = Vec::new();
    for c in cuts(parts, lines, kept) {
        let how = if c.kept == 0 {
            "whole".to_owned()
        } else {
            format!("{} of {} lines kept", c.kept, c.lines)
        };
        cut.push(format!("{} ({how}; `{}`)", c.section.name(), c.reference));
    }
    if cut.is_empty() {
        out.push_str("cut: nothing; read further as you need\n");
    } else {
        let _ = writeln!(out, "cut: {}; read further as you need", cut.join(", "));
    }
    let _ = writeln!(
        out,
        "Digest {}: `shuyi-crew context {item} --since {}` prints only what changed.",
        input.digest, input.digest
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn digest(c: char) -> String {
        let mut d = String::from("sha256:");
        for _ in 0..64 {
            d.push(c);
        }
        d
    }

    fn part(section: Section, text: &str) -> Part {
        Part {
            section,
            text: text.to_owned(),
            digest: digest('a'),
            reference: format!("shuyi-crew context 0001 --section {}", section.name()),
        }
    }

    fn lines(prefix: &str, n: usize) -> String {
        let mut t = String::new();
        for i in 0..n {
            let _ = writeln!(t, "{prefix} line {i:03} of the section's text");
        }
        t
    }

    fn input() -> PackInput {
        let acceptance = vec!["It works.".to_owned(), "It is tested.".to_owned()];
        PackInput {
            item: "0001".to_owned(),
            goal: "The thing".to_owned(),
            parts: vec![
                part(
                    Section::Item,
                    &item_text("0001", "The thing", "", "Do it.", &acceptance),
                ),
                part(Section::Rules, "- `R-1` Be kind.\n- `R-2` Be brief.\n"),
                part(Section::Decisions, &lines("decision", 40)),
                part(Section::Outlines, &lines("outline", 40)),
                part(Section::Docs, &lines("doc", 40)),
                part(Section::Journal, &lines("event", 20)),
            ],
            acceptance,
            left_out: vec![],
            rules: vec!["R-1".to_owned(), "R-2".to_owned()],
            charter: digest('c'),
            read: Some(ReadId {
                read: "R1".to_owned(),
                worker: "t0001".to_owned(),
            }),
            digest: "pack:x".to_owned(),
        }
    }

    fn kept(p: &Pack, s: Section) -> u64 {
        p.sections
            .iter()
            .find(|x| x.section == s)
            .map_or(u64::MAX, |x| x.kept)
    }

    #[test]
    fn a_pack_that_fits_cuts_nothing_and_prints_its_sections_in_order() {
        let p = pack(&input(), PACK_BUDGET);
        assert!(p.cut.is_empty() && p.warnings.is_empty(), "{p:?}");
        let at = |h: &str| p.text.find(h).unwrap_or_else(|| panic!("no {h}"));
        let order = [
            at("## The item"),
            at("## Standing rules"),
            at("## Decisions"),
            at("## Its footprint"),
            at("## Docs"),
            at("## Last journal"),
            at("## Before you start"),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        assert!(p.text.contains("cut: nothing; read further as you need\n"));
        assert_eq!(p.bytes, p.text.len() as u64);
    }

    #[test]
    fn the_cut_order_is_outlines_docs_journal_then_decisions() {
        let full = pack(&input(), PACK_BUDGET);
        let whole = full.text.len();
        let size = |s: Section| {
            full.sections
                .iter()
                .find(|x| x.section == s)
                .map_or(0, |x| usize::try_from(x.bytes).unwrap_or(0))
        };
        // Just under: only the outlines lose lines.
        let p = pack(&input(), whole - 100);
        assert!(kept(&p, Section::Outlines) < 40, "{p:?}");
        assert_eq!(kept(&p, Section::Docs), 40);
        assert!(p.text.len() <= whole - 100);
        // Far under: the outlines and the docs go whole, then the journal,
        // and only then the decisions.
        let p = pack(
            &input(),
            whole - size(Section::Outlines) - size(Section::Docs) - 200,
        );
        assert_eq!(kept(&p, Section::Outlines), 0);
        assert_eq!(kept(&p, Section::Docs), 0);
        assert!(kept(&p, Section::Journal) < 20);
        assert_eq!(kept(&p, Section::Decisions), 40);
        let names: Vec<Section> = p.cut.iter().map(|c| c.section).collect();
        assert_eq!(
            names,
            [Section::Outlines, Section::Docs, Section::Journal],
            "{p:?}"
        );
        assert!(!p.text.contains("## Its footprint"));
        assert!(p.text.contains("[cut here: "), "{}", p.text);
    }

    #[test]
    fn the_closing_block_names_each_cut_with_its_ref() {
        let whole = pack(&input(), PACK_BUDGET).text.len();
        let p = pack(&input(), whole - 3_000);
        let closing = p
            .text
            .split_once("## Before you start")
            .map_or("", |(_, c)| c);
        assert!(
            closing.contains(
                "cut: outlines (whole; `shuyi-crew context 0001 --section outlines`), docs ("
            ),
            "{closing}"
        );
        assert!(closing.contains("read further as you need"), "{closing}");
    }

    #[test]
    fn a_fixed_part_over_the_budget_is_printed_whole_and_warns_each_size() {
        let mut i = input();
        i.parts[1] = part(Section::Rules, &lines("- `R-1` a long rule", 200));
        let p = pack(&i, 2_000);
        assert!(p.bytes > 2_000);
        assert!(
            p.text.contains("a long rule line 199"),
            "the rules are whole"
        );
        assert!(p.text.contains("Acceptance:\n- It works."));
        assert_eq!(p.warnings.len(), 1, "{p:?}");
        let w = &p.warnings[0];
        assert!(w.contains("over its budget of 2000"), "{w}");
        for name in [
            "item 1",
            "rules 1",
            "decisions 0 of ",
            "outlines 0 of ",
            "docs 0 of ",
            "journal 0 of ",
            "closing ",
        ] {
            assert!(w.contains(name), "{name} in {w}");
        }
        // Every section it may cut is cut, but the decisions keep the
        // heading only when they keep a line.
        assert_eq!(p.cut.len(), 4, "{p:?}");
    }

    #[test]
    fn the_closing_block_restates_the_goal_the_acceptance_and_the_rules_once() {
        let p = pack(&input(), PACK_BUDGET);
        let (body, closing) = p
            .text
            .split_once("## Before you start\n\n")
            .unwrap_or_else(|| panic!("no closing block"));
        assert!(closing.starts_with("Goal: The thing\nAcceptance:\n- It works.\n"));
        assert!(closing.contains(
            "Standing rules (charter sha256:cccccccccccc), each printed whole above: \
             `R-1`, `R-2`.\n"
        ));
        assert!(closing.contains("Read id: R1 for worker t0001"));
        assert_eq!(closing.matches("`R-2`").count(), 1);
        assert_eq!(body.matches("- `R-2` Be brief.").count(), 1);
        assert_eq!(closing.matches("Goal:").count(), 1);
    }

    #[test]
    fn the_item_shows_its_goal_beside_its_title_when_it_differs() {
        let a = vec!["Done.".to_owned()];
        assert_eq!(
            item_text("0001", "T", "Make T.", "", &a),
            "0001: T\nGoal: Make T.\n\nAcceptance:\n- Done.\n"
        );
        assert_eq!(
            item_text("0001", "T", "T", "", &a),
            "0001: T\n\nAcceptance:\n- Done.\n"
        );
        // An empty title hides no goal.
        assert_eq!(
            item_text("0001", "", "Make T.", "", &a),
            "0001\nGoal: Make T.\n\nAcceptance:\n- Done.\n"
        );
        assert_eq!(
            item_text("0001", "", "", "", &a),
            "0001\n\nAcceptance:\n- Done.\n"
        );
    }

    #[test]
    fn the_byte_count_is_never_in_the_text() {
        let p = pack(&input(), PACK_BUDGET);
        let count = format!("{}", p.bytes);
        assert!(!p.text.contains(&count), "{}", p.text);
        assert!(!p.text.contains(&format!("{PACK_BUDGET}")));
    }

    #[test]
    fn a_since_pack_that_leaves_the_rules_out_says_so_and_has_no_read_id() {
        let mut i = input();
        i.parts.retain(|p| p.section == Section::Decisions);
        i.left_out = vec![
            Section::Item,
            Section::Rules,
            Section::Outlines,
            Section::Docs,
            Section::Journal,
        ];
        i.read = None;
        let p = pack(&i, PACK_BUDGET);
        assert!(!p.text.contains("## Standing rules"));
        assert!(!p.text.contains("Read id"));
        assert!(p.text.contains("so no read id is issued"));
        assert!(
            p.text
                .contains("unchanged since that pack, not printed: item, rules, outlines")
        );
    }

    #[test]
    fn the_pack_digest_reads_back() {
        let a = digest('a');
        let b = digest('b');
        let all: Vec<(Section, &str)> = Section::ORDER
            .iter()
            .map(|s| {
                (
                    *s,
                    if *s == Section::Docs {
                        b.as_str()
                    } else {
                        a.as_str()
                    },
                )
            })
            .collect();
        let d = pack_digest(&all);
        assert_eq!(
            d,
            "pack:aaaaaaaaaaaa.aaaaaaaaaaaa.aaaaaaaaaaaa.aaaaaaaaaaaa.bbbbbbbbbbbb.aaaaaaaaaaaa"
        );
        let back = read_since(&d).unwrap_or_else(|| panic!("unread"));
        assert_eq!(back[4], (Section::Docs, "bbbbbbbbbbbb".to_owned()));
        for bad in [
            "",
            "pack:",
            "sha256:aa",
            "pack:a.b.c.d.e.f",
            &d[..d.len() - 1],
        ] {
            assert!(read_since(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn sections_are_named_as_the_flag_writes_them() {
        for s in Section::ORDER {
            assert_eq!(Section::named(s.name()), Some(s));
        }
        assert_eq!(Section::named("closing"), None);
        assert!(Section::CUT.iter().all(|s| !s.fixed()));
    }
}
