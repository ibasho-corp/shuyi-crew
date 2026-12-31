//! `shuyi-crew groups`: the conductor's groups and lines (ticket 0045).
//!
//! Which work goes in which group is judgment, and judgment is the
//! conductor model's: when it starts a course it names a few groups, puts
//! each item in one, may revise them, and writes a short plain line for a
//! group or a waiting item ("after your answer"). Shuyi Crew records those
//! choices, one `groups` event a call, so the pane and a compacted chat
//! read them back; it infers no group and parses no ticket file
//! (`AGENTS.md`, rule 4).
//!
//! It is live state, so it quotes a fresh read id like every
//! state-changing call (3705). A name or a line that isn't plain (an item
//! id, a branch, a path, a hold code: `shuyi_crew_plan::plain`) is
//! refused, naming it.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::secret;
use shuyi_crew_plan::plain::{Known, check};
use shuyi_crew_plan::{Change, Grouping, LineFor, RegroupRow, Reorder};

use crate::run::check_id;
use crate::store::{Event, Group, Kind, Marked, Outcome, Store, Wording, Writer};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew groups [--group <name>=<id>,<id>...]... [--line <name or id>=<words>]...
            --ack R<n>
                                  the conductor's groups and lines, which the
                                  pane counts and draws: a group given
                                  replaces its items (naming an item moves
                                  it), one given no ids is removed; a line
                                  replaces a group's or an item's, and
                                  `<target>=` clears it. Names and lines are
                                  the user's words: no item id, branch, path
                                  or hold code, never a secret value or a
                                  file's contents (refused, naming it).
                                  A `regroup:` line says what is out of
                                  balance (ticket 0152)
";

/// The most bytes of a group's name.
const NAME_BYTES: usize = 80;

/// The most bytes of a line.
const LINE_BYTES: usize = 160;

/// `groups`'s arguments: each group given, each line written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// Each group, its name and its items: none removes it.
    pub groups: Vec<(String, Vec<String>)>,
    /// Each line, its target and its words: none clears it.
    pub lines: Vec<(String, Option<String>)>,
}

impl Args {
    /// Refuses a credential in the conductor's words (ticket 0028), and a
    /// name or a line that isn't plain by the patterns alone, before the
    /// read id is used; `run` checks them again against the store's ids
    /// and branches.
    pub fn no_credential(&self) -> Result<(), String> {
        for (name, _) in &self.groups {
            secret::refuse("`--group`", name)?;
            plain("`--group`'s name", name, Known::default())?;
        }
        for (target, line) in &self.lines {
            secret::refuse("`--line`", target)?;
            if let Some(line) = line {
                secret::refuse("`--line`", line)?;
                plain("`--line`", line, Known::default())?;
            }
        }
        Ok(())
    }
}

/// Whether `words` (with the gate's flags) are a `groups` call: it changes
/// what the pane counts, so it quotes a read id.
pub fn gated(words: &[&str]) -> bool {
    words.first() == Some(&"groups")
}

/// `words` (the gate's flags taken out) as `groups`'s arguments: `None`
/// when they are another subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["groups", rest @ ..] = words else {
        return None;
    };
    let mut rest: &[&str] = rest;
    let mut args = Args::default();
    Some(loop {
        rest = match rest {
            [] if args.groups.is_empty() && args.lines.is_empty() => {
                break Err(
                    "`groups` takes `--group <name>=<ids>` or `--line <target>=<words>`, \
                     at least one"
                        .to_owned(),
                );
            }
            [] => break Ok(args),
            ["--group", g, more @ ..] => match group(g) {
                Ok(g) => {
                    args.groups.push(g);
                    more
                }
                Err(e) => break Err(e),
            },
            ["--line", l, more @ ..] => match line(l) {
                Ok(l) => {
                    args.lines.push(l);
                    more
                }
                Err(e) => break Err(e),
            },
            [other, ..] => break Err(format!("`groups` doesn't take `{other}`")),
        };
    })
}

/// `<name>=<id>,<id>` as a group: no ids removes it.
fn group(text: &str) -> Result<(String, Vec<String>), String> {
    let bad = || format!("`--group` is `<name>=<id>,<id>...`, not `{text}`");
    let (name, ids) = text.split_once('=').ok_or_else(bad)?;
    let name = name.trim();
    if name.is_empty() || name.len() > NAME_BYTES {
        return Err(format!(
            "`--group`'s name is a few words, 1 to {NAME_BYTES} bytes, not `{name}`"
        ));
    }
    let items: Vec<String> = ids
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    for id in &items {
        check_id(id)?;
    }
    Ok((name.to_owned(), items))
}

/// `<target>=<words>` as a line: no words clears it.
fn line(text: &str) -> Result<(String, Option<String>), String> {
    let (target, words) = text
        .split_once('=')
        .ok_or_else(|| format!("`--line` is `<name or id>=<words>`, not `{text}`"))?;
    let (target, words) = (target.trim(), words.trim());
    if target.is_empty() {
        return Err(format!(
            "`--line` names a group or an item: `{text}` names none"
        ));
    }
    if words.len() > LINE_BYTES || words.contains('\n') {
        return Err(format!(
            "`--line`'s words are one short line, at most {LINE_BYTES} bytes"
        ));
    }
    Ok((
        target.to_owned(),
        (!words.is_empty()).then(|| words.to_owned()),
    ))
}

/// The groups and lines in force in `events`: the course's groups (the
/// last `course` event, unless a `course-ended` came after it), then each
/// `groups` or `course-added` event after it, in the order of priority its
/// `course-ordered` events give, with their marks, each until what it marks
/// landed (ticket 0281). A new course starts its groups anew.
pub fn in_force(events: &[Event]) -> Grouping {
    let from = events
        .iter()
        .rposition(|e| matches!(e.kind, Kind::Course { .. } | Kind::CourseEnded {}));
    let first = from.unwrap_or(0);
    let mut grouping = Grouping::default();
    let mut landed: BTreeSet<&str> = BTreeSet::new();
    for (at, e) in events.iter().enumerate() {
        // Read from the first event on, as an item may have landed before
        // the course was set anew.
        match &e.kind {
            Kind::Landed { item, .. } => {
                landed.insert(item);
            }
            Kind::Finish { item, outcome, .. } if Outcome::read(outcome) == Outcome::Landed => {
                landed.insert(item);
            }
            Kind::Start { item, .. } => {
                landed.remove(item.as_str());
            }
            _ => {}
        }
        if at < first {
            continue;
        }
        match &e.kind {
            // Items added to the course name their groups as a `groups`
            // event does (ticket 0120).
            Kind::Course { groups, .. } | Kind::CourseAdded { groups, .. } => {
                grouping.apply(&change(groups, &[]));
            }
            Kind::Groups { groups, lines } => grouping.apply(&change(groups, lines)),
            Kind::CourseOrdered {
                order,
                next,
                not_next,
            } => grouping.reorder(&Reorder {
                order: order.clone(),
                next: next.iter().filter_map(marked).collect(),
                not_next: not_next.iter().filter_map(marked).collect(),
            }),
            _ => {}
        }
        if !grouping.next.is_empty() {
            grouping.end_marks(|i| landed.contains(i));
        }
    }
    grouping
}

/// What `mark` names, as the planner has it.
fn marked(mark: &Marked) -> Option<LineFor> {
    match (&mark.group, &mark.item) {
        (Some(g), _) => Some(LineFor::Group(g.clone())),
        (None, Some(i)) => Some(LineFor::Item(i.clone())),
        (None, None) => None,
    }
}

/// What is out of balance in the groups in force in `events` (ticket
/// 0152): nothing with no course, or once its items landed.
pub fn regroup(events: &[Event]) -> Vec<RegroupRow> {
    let Some(course) = crate::course::now(events) else {
        return Vec::new();
    };
    let landed = crate::grown::landed(events);
    shuyi_crew_plan::regroup(&course.items, &in_force(events).groups, |i| {
        landed.contains(i)
    })
}

/// What starts each line of [`regroup_lines`].
pub const REGROUP: &str = "regroup: ";

/// A `regroup:` line per row of [`regroup`], onto `out`.
pub fn regroup_lines(out: &mut String, events: &[Event]) {
    for row in regroup(events) {
        let _ = writeln!(out, "{REGROUP}{}", row.line);
    }
}

/// A `groups` event as the planner's change.
fn change(groups: &[Group], lines: &[Wording]) -> Change {
    Change {
        groups: groups
            .iter()
            .map(|g| (g.name.clone(), g.items.clone()))
            .collect(),
        lines: lines
            .iter()
            .filter_map(|l| {
                let target = match (&l.group, &l.item) {
                    (Some(g), _) => LineFor::Group(g.clone()),
                    (None, Some(i)) => LineFor::Item(i.clone()),
                    (None, None) => return None,
                };
                Some((target, l.line.clone()))
            })
            .collect(),
    }
}

/// The ids and the run branches `events` and the last plan name: what a
/// user string is checked against beside the patterns.
pub fn known(events: &[Event], planned: &[String]) -> (Vec<String>, Vec<String>) {
    let mut ids: BTreeSet<String> = planned.iter().cloned().collect();
    let mut branches = BTreeSet::new();
    for e in events {
        match &e.kind {
            Kind::Start { item, .. } => {
                ids.insert(item.clone());
                if let Some(b) = &e.branch {
                    branches.insert(b.clone());
                }
            }
            Kind::Course { items, .. } | Kind::CourseAdded { items, .. } => {
                ids.extend(items.iter().cloned());
            }
            Kind::CourseGrown { added, .. } => ids.extend(added.iter().map(|a| a.item.clone())),
            _ => {}
        }
    }
    (ids.into_iter().collect(), branches.into_iter().collect())
}

/// `<field>`'s `text`, refused unless it is plain, naming what it holds.
fn plain(field: &str, text: &str, known: Known<'_>) -> Result<(), String> {
    check(text, known).map_err(|u| {
        format!(
            "{field} `{text}` names {}: a user reads it, so write it in their words, with no \
             item id, branch, file path or hold code; nothing is written",
            u.what()
        )
    })
}

/// Runs `groups` in the project's root `root`.
pub fn run(root: &Path, args: &Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let writer = Writer::here(root);
    let lock = store.lock()?;
    let mut events = lock.events()?;
    let planned = crate::plan::last_plan(&store)
        .map_or_else(Vec::new, |p| p.items.into_iter().map(|r| r.id).collect());
    let (ids, branches) = known(&events, &planned);
    let known_ = Known {
        ids: &ids,
        branches: &branches,
    };
    let course = crate::course::now(&events);
    for (name, items) in &args.groups {
        plain("`--group`'s name", name, known_)?;
        if let Some(course) = &course
            && let Some(id) = items.iter().find(|id| !course.items.contains(id))
        {
            return Err(format!(
                "group `{name}` names {id}, which isn't on the course"
            ));
        }
    }
    let mut after = in_force(&events);
    after.apply(&Change {
        groups: args.groups.clone(),
        lines: Vec::new(),
    });
    let mut lines = Vec::new();
    for (target, words) in &args.lines {
        if let Some(words) = words {
            plain("`--line`", words, known_)?;
        }
        let (group, item) = if after.groups.iter().any(|g| g.name == *target) {
            (Some(target.clone()), None)
        } else if check_id(target).is_ok() && ids.iter().any(|i| i == target) {
            (None, Some(target.clone()))
        } else {
            return Err(format!(
                "`--line {target}=…` names no group in force and no item the store knows: \
                 name a group (`shuyi-crew status` lists them) or an item"
            ));
        };
        lines.push(Wording {
            group,
            item,
            line: words.clone(),
        });
    }
    let groups: Vec<Group> = args
        .groups
        .iter()
        .map(|(name, items)| Group {
            name: name.clone(),
            items: items.clone(),
        })
        .collect();
    let event = lock.append(
        Kind::Groups {
            groups: groups.clone(),
            lines: lines.clone(),
        },
        &writer,
    )?;
    after.apply(&change(&groups, &lines));
    let mut said = text(&event.id, &after);
    events.push(event);
    regroup_lines(&mut said, &events);
    print!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// The groups and lines in force, for the conductor.
fn text(id: &str, grouping: &Grouping) -> String {
    let mut out = format!("{id}: the groups and lines in force\n");
    if grouping.groups.is_empty() {
        out.push_str("groups       none\n");
    }
    for g in &grouping.groups {
        let line = g
            .line
            .as_deref()
            .map_or_else(String::new, |l| format!(": {l}"));
        let _ = writeln!(
            out,
            "group        {} ({}){line}",
            g.name,
            g.items.join(", ")
        );
    }
    for (item, line) in &grouping.lines {
        let _ = writeln!(out, "line         {item}: {line}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| panic!("not a groups call"))
    }

    #[test]
    fn the_arguments_are_checked() {
        let a = parsed(&[
            "groups",
            "--group",
            "lighting=0001, 0002",
            "--group",
            "old=",
            "--line",
            "lighting=after your answer",
            "--line",
            "0003=",
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            a.groups,
            vec![
                (
                    "lighting".to_owned(),
                    vec!["0001".to_owned(), "0002".to_owned()]
                ),
                ("old".to_owned(), vec![]),
            ]
        );
        assert_eq!(
            a.lines,
            vec![
                ("lighting".to_owned(), Some("after your answer".to_owned())),
                ("0003".to_owned(), None),
            ]
        );
        assert!(parse(&["status"]).is_none());
        for bad in [
            &["groups"][..],
            &["groups", "--group", "lighting"],
            &["groups", "--group", "=0001"],
            &["groups", "--group", "a=b c"],
            &["groups", "--line", "after"],
            &["groups", "--line", "=words"],
            &["groups", "--frob"],
        ] {
            assert!(parsed(bad).is_err(), "{bad:?}");
        }
    }

    fn event(n: u64, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: n,
            branch: None,
            head: None,
            kind,
        }
    }

    fn course(groups: &[(&str, &[&str])]) -> Kind {
        Kind::Course {
            goal: "3D".to_owned(),
            items: vec![],
            fill: false,
            title: None,
            groups: groups
                .iter()
                .map(|(n, i)| Group {
                    name: (*n).to_owned(),
                    items: i.iter().map(|i| (*i).to_owned()).collect(),
                })
                .collect(),
            outside: vec![],
            worktree: None,
            agents: None,
            harness: None,
            chats: false,
            milestones: None,
        }
    }

    fn mark(group: Option<&str>, item: Option<&str>) -> Marked {
        Marked {
            group: group.map(str::to_owned),
            item: item.map(str::to_owned),
        }
    }

    /// Ticket 0281: the order and the marks are the journal's alone, and an
    /// older journal keeps the order the groups were named in.
    #[test]
    fn the_order_in_force_is_folded_from_the_journal() {
        let ordered = |order: &[&str], next: Vec<Marked>| Kind::CourseOrdered {
            order: order.iter().map(|g| (*g).to_owned()).collect(),
            next,
            not_next: vec![],
        };
        let landed = |item: &str| Kind::Landed {
            item: item.to_owned(),
            pr: None,
            commit: None,
            base: None,
            title: None,
            to: vec![],
        };
        let names = |events: &[Event]| -> Vec<String> {
            let groups = in_force(events).groups;
            groups.into_iter().map(|g| g.name).collect()
        };
        let marks = |events: &[Event]| in_force(events).next.len();
        let mut events = vec![
            event(1, landed("4")),
            event(2, course(&[("a", &["1", "2"]), ("b", &["3", "4"])])),
        ];
        assert_eq!(names(&events), ["a", "b"]);
        let next = vec![mark(None, Some("1")), mark(Some("b"), None)];
        events.push(event(3, ordered(&["b"], next)));
        assert_eq!(names(&events), ["b", "a"]);
        assert_eq!(marks(&events), 2);
        // One of `b` landed before the course: the other's landing ends it.
        events.push(event(4, landed("3")));
        assert_eq!(marks(&events), 1);
        events.push(event(5, landed("1")));
        assert_eq!(marks(&events), 0);
        // A new course has neither.
        events.push(event(6, ordered(&[], vec![mark(None, Some("2"))])));
        assert_eq!(marks(&events), 1);
        events.push(event(7, course(&[("a", &["1"]), ("b", &["2"])])));
        assert_eq!((names(&events).len(), marks(&events)), (2, 0));
        assert_eq!(names(&events), ["a", "b"]);
    }

    #[test]
    fn the_groups_in_force_start_from_the_last_course() {
        let revise = Kind::Groups {
            groups: vec![Group {
                name: "shadows".to_owned(),
                items: vec!["2".to_owned()],
            }],
            lines: vec![Wording {
                group: Some("shadows".to_owned()),
                item: None,
                line: Some("after lighting".to_owned()),
            }],
        };
        let events = [
            event(1, revise.clone()),
            event(2, course(&[("lighting", &["1", "2"])])),
            event(3, revise.clone()),
        ];
        let g = in_force(&events);
        assert_eq!(g.groups.len(), 2);
        assert_eq!(g.groups[0].items, vec!["1".to_owned()]);
        assert_eq!(g.line_of("2"), Some("after lighting"));
        // A new course starts anew; an ended one leaves none.
        let mut later = events.to_vec();
        later.push(event(4, course(&[("sky", &["1"])])));
        assert_eq!(in_force(&later).groups.len(), 1);
        later.push(event(5, Kind::CourseEnded {}));
        assert_eq!(in_force(&later), Grouping::default());
        // With no course, `groups` events alone.
        assert_eq!(in_force(&events[..1]).groups[0].name, "shadows");
    }
}
