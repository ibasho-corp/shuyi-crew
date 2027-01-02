//! `shuyi-crew tickets lint` (ticket 0271): each shared rule and each
//! setting over a ticket that breaks it and one that keeps it, the shapes
//! of three projects, and the command itself with a stand-in for `gh`.
//! Then what a pull request does to them (ticket 0272), each in a scratch
//! repository with a base and a branch.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use shuyi_crew::tickets::lint::{Gh, Numbers, Report, Siblings, lint, read};
use shuyi_crew::tickets::pull_request::{self, Change, Named};
use shuyi_crew::tickets::{Folder, Rules, of_project};

/// The sections of the ticket, as Shuyi Engine and the game would write them.
const ENGINE: &str = r#"
    models: Some((
        now: ["sonnet-5.6 / gpt-6.1-terra", "opus-5.6 / gpt-6.2-sol"],
        retired: ["opus-5.5 / gpt-6.1-sol"],
    )),
    more_fields: ["touches", "rank", "tier"],
    siblings: {
        "game": LookUp("owner/game"),
        "crew": LookUp("ibasho-corp/shuyi-crew"),
    },
    parked_note: true,
    notes: Some((since: Some("2026-12-31"))),
    boxes: Some((since: Some("2026-12-31"))),
    estimate: Some((split_over: 1000, let_off: ["0009"])),
"#;
const GAME: &str = r#"
    types: ["feature", "infra", "design-decision", "content", "bug", "tuning", "research", "playtest"],
    nick_input: ["none", "decision", "setup", "sign-off", "answer-first"],
    models: Some((now: ["m"], retired: ["old"])),
    siblings: {"engine": ByForm},
    blocks: true,
    parked_note: true,
    boxes: Some((since: Some("2026-12-04"))),
    estimate: Some((split_over: 3000)),
"#;

fn rules(settings: &str) -> Rules {
    match of_project(&format!("(version: 1, tickets: Some(({settings})))")) {
        Ok(Some(rules)) => rules,
        other => panic!("{settings}: {other:?}"),
    }
}

/// Every sibling has 0001 open and 0002 done; each question is kept.
#[derive(Default)]
struct Fed(RefCell<Vec<String>>);

impl Siblings for Fed {
    fn numbers(&self, repository: &str) -> Result<Numbers, String> {
        self.0.borrow_mut().push(repository.to_owned());
        Ok(Numbers {
            open: BTreeSet::from(["0001".to_owned()]),
            done: BTreeSet::from(["0002".to_owned()]),
        })
    }
}

/// A folder of tickets, empty.
struct Tickets(PathBuf);

impl Tickets {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("tickets-lint")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        for folder in ["open", "done"] {
            fs::create_dir_all(dir.join("tickets").join(folder)).unwrap_or_else(|e| panic!("{e}"));
        }
        Self(dir)
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join("tickets").join(path), text).unwrap_or_else(|e| panic!("{e}"));
    }

    /// Writes the ticket `path`: `fields` in place of a good one's, one
    /// `key: value` a line, `-key` for a field left out; then `body`.
    fn ticket(&self, path: &str, fields: &str, body: &str) -> &Self {
        let done = path.starts_with("done/");
        let id = &path[5..9];
        let mut all: Vec<(String, String)> = [
            ("id", format!("\"{id}\"").as_str()),
            ("title", "A title"),
            ("type", "research"),
            ("milestone", "Later"),
            ("model", "m"),
            ("effort", "low"),
            ("status", if done { "done" } else { "todo" }),
            ("blocked_by", "[]"),
            ("nick_input", "none"),
            ("completed", if done { "2026-12-31" } else { "" }),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        for line in fields.lines() {
            if let Some(gone) = line.strip_prefix('-') {
                all.retain(|(k, _)| k != gone);
                continue;
            }
            let (key, value) = line.split_once(": ").unwrap_or((line, ""));
            match all.iter_mut().find(|(k, _)| k == key) {
                Some(field) => value.clone_into(&mut field.1),
                None => all.push((key.to_owned(), value.to_owned())),
            }
        }
        let mut text = "---\n".to_owned();
        for (key, value) in all {
            text.extend([key.as_str(), ": ", value.as_str(), "\n"]);
        }
        self.write(path, &format!("{text}---\n\n# {id} — A title\n\n{body}\n"));
        self
    }

    fn folder(&self) -> Folder {
        Folder::at(&self.0.join("tickets")).unwrap_or_else(|e| panic!("{e}"))
    }

    fn lint(&self, settings: &str) -> Report {
        lint(&self.folder(), &rules(settings), &Fed::default()).0
    }
}

/// One rule: the settings that turn it on, the tickets that keep it, those
/// that break it, and what the one error starts with and holds.
struct Rule {
    name: &'static str,
    on: &'static str,
    good: &'static [(&'static str, &'static str, &'static str)],
    bad: &'static [(&'static str, &'static str, &'static str)],
    error: (&'static str, &'static str),
}

/// The rules every project has.
const SHARED: &[Rule] = &[
    Rule {
        name: "a field is missing",
        on: "",
        good: &[("open/0001-a.md", "", "")],
        bad: &[("open/0001-a.md", "-effort", "")],
        error: ("open/0001-a.md: ", "field `effort` is missing"),
    },
    Rule {
        name: "completed is a field too",
        on: "",
        good: &[("open/0001-a.md", "completed: ", "")],
        bad: &[("open/0001-a.md", "-completed", "")],
        error: ("open/0001-a.md: ", "field `completed` is missing"),
    },
    Rule {
        name: "an empty title",
        on: "",
        good: &[("open/0001-a.md", "title: \"a: b\"", "")],
        bad: &[("open/0001-a.md", "title: \"\"", "")],
        error: ("open/0001-a.md: ", "`title` is empty"),
    },
    Rule {
        name: "an effort of no list",
        on: "",
        good: &[("open/0001-a.md", "effort: max", "")],
        bad: &[("open/0001-a.md", "effort: huge", "")],
        error: (
            "open/0001-a.md: ",
            "isn't one of low, medium, high, xhigh, max",
        ),
    },
    Rule {
        name: "a status of no list",
        on: "",
        good: &[("open/0001-a.md", "status: in-progress", "")],
        bad: &[("open/0001-a.md", "status: doing", "")],
        error: (
            "open/0001-a.md: ",
            "isn't one of todo, in-progress, blocked, done",
        ),
    },
    Rule {
        name: "an id of another file",
        on: "",
        good: &[("open/0001-a.md", "", "")],
        bad: &[("open/0001-a.md", "id: \"0002\"", "")],
        error: ("open/0001-a.md: ", "isn't its file name's number, 0001"),
    },
    Rule {
        name: "one id twice",
        on: "",
        good: &[("open/0001-a.md", "", ""), ("done/0002-b.md", "", "")],
        bad: &[("open/0001-a.md", "", ""), ("done/0001-b.md", "", "")],
        error: (
            "open/0001-a.md, done/0001-b.md: ",
            "id \"0001\" is held by each",
        ),
    },
    Rule {
        name: "the slug's letters",
        on: "",
        good: &[("open/0001-a-2.md", "", "")],
        bad: &[("open/0001-a_B.md", "", "")],
        error: ("open/0001-a_B.md: ", "slug `a_B`"),
    },
    Rule {
        name: "a blocker that is no list",
        on: "",
        good: &[("open/0001-a.md", "blocked_by: []", "")],
        bad: &[("open/0001-a.md", "blocked_by: 0002", "")],
        error: ("open/0001-a.md: ", "isn't a list"),
    },
    Rule {
        name: "a blocker with no quotes",
        on: "",
        good: &[
            ("open/0001-a.md", "blocked_by: [\"0002\"]", ""),
            ("open/0002-b.md", "", ""),
        ],
        bad: &[
            ("open/0001-a.md", "blocked_by: [0002]", ""),
            ("open/0002-b.md", "", ""),
        ],
        error: ("open/0001-a.md: ", "has no quotes: write \"0002\""),
    },
    Rule {
        name: "a blocker that is no ticket",
        on: "",
        good: &[
            ("open/0001-a.md", "blocked_by: [\"0002\"]", ""),
            ("done/0002-b.md", "", ""),
        ],
        bad: &[("open/0001-a.md", "blocked_by: [\"0002\"]", "")],
        error: (
            "open/0001-a.md: ",
            "\"0002\" is no ticket in open/ or done/",
        ),
    },
    Rule {
        name: "a done ticket not said done",
        on: "",
        good: &[("done/0001-a.md", "", "")],
        bad: &[("done/0001-a.md", "status: todo", "")],
        error: ("done/0001-a.md: ", "write `status: done`"),
    },
    Rule {
        name: "a done ticket with no date",
        on: "",
        good: &[("done/0001-a.md", "completed: 2026-01-02", "")],
        bad: &[("done/0001-a.md", "completed: ", "")],
        error: ("done/0001-a.md: ", "`completed` is empty"),
    },
    Rule {
        name: "a date that is none",
        on: "",
        good: &[("done/0001-a.md", "completed: 2026-01-02", "")],
        bad: &[("done/0001-a.md", "completed: yesterday", "")],
        error: ("done/0001-a.md: ", "isn't empty or YYYY-MM-DD"),
    },
    Rule {
        name: "an open ticket said done",
        on: "",
        good: &[("open/0001-a.md", "", "")],
        bad: &[("open/0001-a.md", "status: done", "")],
        error: ("open/0001-a.md: ", "move it to done/"),
    },
    Rule {
        name: "an open ticket with a date",
        on: "",
        good: &[("open/0001-a.md", "", "")],
        bad: &[("open/0001-a.md", "completed: 2026-01-02", "")],
        error: ("open/0001-a.md: ", "in open/ with `completed: 2026-01-02`"),
    },
    Rule {
        name: "a parked ticket not blocked",
        on: "",
        good: &[(
            "open/0001-a.md",
            "title: \"Parked: a\"\nstatus: blocked",
            "",
        )],
        bad: &[("open/0001-a.md", "title: \"Parked: a\"", "")],
        error: ("open/0001-a.md: ", "needs `status: blocked`"),
    },
    Rule {
        name: "a done ticket still parked",
        on: "",
        good: &[("done/0001-a.md", "", "")],
        bad: &[("done/0001-a.md", "title: \"Parked: a\"", "")],
        error: ("done/0001-a.md: ", "no done ticket's"),
    },
    Rule {
        name: "blocked by done tickets alone",
        on: "",
        good: &[
            (
                "open/0001-a.md",
                "status: blocked\nblocked_by: [\"0002\", \"0003\"]",
                "",
            ),
            ("done/0002-b.md", "", ""),
            ("open/0003-c.md", "status: blocked", ""),
        ],
        bad: &[
            (
                "open/0001-a.md",
                "status: blocked\nblocked_by: [\"0002\"]",
                "",
            ),
            ("done/0002-b.md", "", ""),
        ],
        error: ("open/0001-a.md: ", "every blocker is done (0002)"),
    },
    Rule {
        name: "done before its blocker",
        on: "",
        good: &[
            ("done/0001-a.md", "blocked_by: [\"0002\"]", ""),
            ("done/0002-b.md", "", ""),
        ],
        bad: &[
            ("done/0001-a.md", "blocked_by: [\"0002\"]", ""),
            ("open/0002-b.md", "", ""),
        ],
        error: ("done/0001-a.md: ", "blocker 0002 is still open"),
    },
];

/// The settings that only hold a ticket to more: left out, `bad` passes.
const SETTINGS: &[Rule] = &[
    Rule {
        name: "models, now",
        on: "models: Some((now: [\"m\"], retired: [\"old\"]))",
        good: &[("open/0001-a.md", "model: m", "")],
        bad: &[("open/0001-a.md", "model: other", "")],
        error: ("open/0001-a.md: ", "`model: other` isn't one of m"),
    },
    Rule {
        name: "models, retired",
        on: "models: Some((now: [\"m\"], retired: [\"old\"]))",
        good: &[("done/0001-a.md", "model: old", "")],
        bad: &[("open/0001-a.md", "model: old", "")],
        error: ("open/0001-a.md: ", "is retired"),
    },
    Rule {
        name: "parked_note",
        on: "parked_note: true",
        good: &[(
            "open/0001-a.md",
            "title: \"Parked: a\"\nstatus: blocked",
            "> **Parked** until later.",
        )],
        bad: &[(
            "open/0001-a.md",
            "title: \"Parked: a\"\nstatus: blocked",
            "Text first.\n\n> **Parked** until later.",
        )],
        error: ("open/0001-a.md: ", "write `> **Parked** …`"),
    },
    Rule {
        name: "either_order",
        on: "either_order: true",
        good: &[
            ("open/0001-a.md", "", "Either order with\n`0002`: x."),
            ("open/0002-b.md", "", "0001 does it."),
        ],
        bad: &[
            ("open/0001-a.md", "", "Either order with\n`0002`: x."),
            ("open/0002-b.md", "", "other#0001 does it."),
        ],
        error: ("open/0001-a.md: ", "has no other half: open/0002-b.md"),
    },
    Rule {
        name: "notes, the follow-ups",
        on: "notes: Some(())",
        good: &[(
            "done/0001-a.md",
            "",
            "## Completion notes\n\n- Follow-ups: none",
        )],
        bad: &[(
            "done/0001-a.md",
            "",
            "Follow-ups: none\n\n## Completion notes\n\nDone.",
        )],
        error: ("done/0001-a.md: ", "need a `Follow-ups:` line"),
    },
    Rule {
        name: "notes, a bug's guard",
        on: "notes: Some(())",
        good: &[(
            "done/0001-a.md",
            "type: bug",
            "## Completion notes\n\nGuard: a test.\nFollow-ups: none",
        )],
        bad: &[(
            "done/0001-a.md",
            "type: bug",
            "## Completion notes\n\nFollow-ups: none",
        )],
        error: ("done/0001-a.md: ", "need a `Guard:` line"),
    },
    Rule {
        name: "notes, from their date on",
        on: "notes: Some((since: Some(\"2026-12-04\")))",
        good: &[("done/0001-a.md", "completed: 2026-12-03", "")],
        bad: &[("done/0001-a.md", "completed: 2026-12-04", "")],
        error: ("done/0001-a.md: ", "need a `Follow-ups:` line"),
    },
    Rule {
        name: "boxes, unticked",
        on: "boxes: Some(())",
        good: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [x] a\n- [ ] ~~b~~\n  (not done: 0002)\n\n## Other\n\n- [ ] c",
        )],
        bad: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [x] a\n- [ ] b, no `(not done: x)`",
        )],
        error: ("done/0001-a.md: line 19: ", "unticked box says why"),
    },
    Rule {
        name: "boxes, with no why",
        on: "boxes: Some(())",
        good: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [ ] a (not done: `0002` (b))\n- [ ] c (not done: `0002`)",
        )],
        bad: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [ ] a (not done: )",
        )],
        error: ("done/0001-a.md: ", "unticked box says why"),
    },
    Rule {
        name: "boxes, never closed",
        on: "boxes: Some(())",
        good: &[("done/0001-a.md", "", "## Acceptance criteria\n\n- [x] a")],
        bad: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [ ] a (not done: b",
        )],
        error: ("done/0001-a.md: ", "unticked box says why"),
    },
    Rule {
        name: "boxes, past a quoted heading",
        on: "boxes: Some(())",
        good: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n```\n- [ ] quoted\n```\n- [x] a",
        )],
        bad: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n```\n## Example\n```\n- [ ] a",
        )],
        error: ("done/0001-a.md: ", "unticked box says why"),
    },
    Rule {
        name: "either_order, after a sibling with a hyphen",
        on: "either_order: true",
        good: &[
            ("open/0001-a.md", "", "Either order with a-b#0009 and 0002."),
            ("open/0002-b.md", "", "0001 does it."),
        ],
        bad: &[
            ("open/0001-a.md", "", "Either order with a-b#0009 and 0002."),
            ("open/0002-b.md", "", "a-#0001 does it."),
        ],
        error: ("open/0001-a.md: ", "has no other half: open/0002-b.md"),
    },
    Rule {
        name: "either_order, a hyphen after the id",
        on: "either_order: true",
        good: &[
            ("open/0001-a.md", "", "Either order with 0002-0004."),
            ("open/0002-b.md", "", "0001 does it."),
        ],
        bad: &[
            ("open/0001-a.md", "", "Either order with 0002-0004."),
            ("open/0002-b.md", "", "Nothing."),
        ],
        error: ("open/0001-a.md: ", "has no other half: open/0002-b.md"),
    },
    Rule {
        name: "boxes, ticked and not done",
        on: "boxes: Some(())",
        good: &[("open/0001-a.md", "", "## Acceptance criteria\n\n- [ ] a")],
        bad: &[(
            "done/0001-a.md",
            "",
            "## Acceptance criteria\n\n- [x] ~~a~~",
        )],
        error: ("done/0001-a.md: line 18: ", "keeps its box unticked"),
    },
    Rule {
        name: "boxes, from their date on",
        on: "boxes: Some((since: Some(\"2026-12-04\")))",
        good: &[(
            "done/0001-a.md",
            "completed: 2026-12-03",
            "## Acceptance criteria\n\n- [ ] a",
        )],
        bad: &[(
            "done/0001-a.md",
            "completed: 2026-12-04",
            "## Acceptance criteria\n\n- [ ] a",
        )],
        error: ("done/0001-a.md: ", "unticked box says why"),
    },
    Rule {
        name: "estimate, none",
        on: "estimate: Some((split_over: 1000))",
        good: &[
            ("open/0001-a.md", "type: feature\neffort: medium", ""),
            ("open/0002-b.md", "type: bug\neffort: high", ""),
            (
                "open/0003-c.md",
                "type: infra\neffort: max",
                "**Estimated size:** about 1,000 lines",
            ),
        ],
        bad: &[(
            "open/0001-a.md",
            "type: feature\neffort: high",
            "~~~md\n**Estimated size:** 9\n~~~\n````\n```\n**Estimated size:** 9\n````",
        )],
        error: ("open/0001-a.md: ", "says its size"),
    },
    Rule {
        name: "estimate, no number",
        on: "estimate: Some((split_over: 1000))",
        good: &[("open/0001-a.md", "", "**Estimated size:** ~90 lines")],
        bad: &[("open/0001-a.md", "", "**Estimated size:** small")],
        error: ("open/0001-a.md: ", "starts with no number"),
    },
    Rule {
        name: "estimate, over the split",
        on: "estimate: Some((split_over: 1000))",
        good: &[(
            "open/0001-a.md",
            "",
            "**Estimated size:** 1,001 lines\n**Split:** past 900 lines, b.",
        )],
        bad: &[(
            "open/0001-a.md",
            "",
            "**Estimated size:** 1,001 lines\n**Split:** somewhere",
        )],
        error: ("open/0001-a.md: ", "1001 lines is over 1000"),
    },
];

fn tickets(name: &str, tickets: &[(&str, &str, &str)]) -> Tickets {
    let dir = Tickets::new(&name.replace([' ', ','], "-"));
    for (path, fields, body) in tickets {
        dir.ticket(path, fields, body);
    }
    dir
}

fn one_error(name: &str, report: &Report, (start, holds): (&str, &str)) {
    let [error] = report.errors.as_slice() else {
        panic!("{name}: not one error: {report:?}");
    };
    assert!(
        error.starts_with(start) && error.contains(holds),
        "{name}: {error}"
    );
}

#[test]
fn each_rule_fails_what_breaks_it_and_passes_what_keeps_it() {
    for rule in SHARED.iter().chain(SETTINGS) {
        let good = tickets(&format!("{} good", rule.name), rule.good).lint(rule.on);
        assert_eq!(good, Report::default(), "{}", rule.name);
        let bad = tickets(&format!("{} bad", rule.name), rule.bad);
        one_error(rule.name, &bad.lint(rule.on), rule.error);
    }
}

#[test]
fn a_setting_left_out_reports_nothing() {
    for rule in SETTINGS {
        let bad = tickets(&format!("{} off", rule.name), rule.bad).lint("");
        assert_eq!(bad, Report::default(), "{}", rule.name);
    }
}

/// These settings take a list or a form in, so left out they refuse it.
#[test]
fn what_a_setting_lets_in_is_refused_without_it() {
    for (name, on, fields, error) in [
        (
            "types",
            "types: [\"tuning\"]",
            "type: tuning",
            "isn't one of feature, infra",
        ),
        (
            "nick_input",
            "nick_input: [\"answer-first\"]",
            "nick_input: answer-first",
            "isn't one of none, decision",
        ),
        (
            "more_fields",
            "more_fields: [\"rank\"]",
            "rank: 3",
            "`rank` is no field of a ticket: take it away, or write one of id, title, type",
        ),
        (
            "placeholders",
            "placeholders: true",
            "blocked_by: [\"?a-slug\"]",
            "write `NNNN`",
        ),
        (
            "by form",
            "siblings: {\"engine\": ByForm}",
            "blocked_by: [\"engine#9999\"]",
            "write `NNNN`",
        ),
        (
            "looked up",
            "siblings: {\"engine\": LookUp(\"a/b\")}",
            "blocked_by: [\"engine#0001\"]",
            "write `NNNN`",
        ),
        (
            "blocks",
            "blocks: true",
            "blocks: []",
            "`blocks` is no field",
        ),
    ] {
        // `types` alone names one type, so the ticket is of it.
        let dir = tickets(
            &format!("lets in {name}"),
            &[("open/0001-a.md", fields, "")],
        );
        let on = if name == "types" || name == "nick_input" {
            on.to_owned()
        } else {
            format!("types: [\"research\"], {on}")
        };
        assert_eq!(dir.lint(&on), Report::default(), "{name}");
        one_error(name, &dir.lint(""), ("open/0001-a.md: ", error));
    }
}

#[test]
fn a_placeholder_of_a_wrong_form_or_of_no_sibling_is_refused() {
    for item in ["?A", "engine#?a_b", "other#?a"] {
        let dir = tickets(
            "wrong placeholder",
            &[("open/0001-a.md", &format!("blocked_by: [\"{item}\"]"), "")],
        );
        one_error(
            item,
            &dir.lint("placeholders: true, siblings: {\"engine\": ByForm}"),
            ("open/0001-a.md: ", "write `?<slug>` or `engine#?<slug>`"),
        );
    }
}

#[test]
fn blocks_is_the_other_half_of_blocked_by() {
    let pair = |blocked_by: &str, blocks: &str| {
        tickets(
            "blocks",
            &[
                (
                    "open/0001-a.md",
                    &format!("blocked_by: {blocked_by}\nblocks: []"),
                    "",
                ),
                ("open/0002-b.md", &format!("blocks: {blocks}"), ""),
            ],
        )
        .lint("blocks: true")
    };
    assert_eq!(pair("[\"0002\"]", "[\"0001\"]"), Report::default());
    one_error(
        "no blocks",
        &pair("[\"0002\"]", "[]"),
        ("open/0002-b.md: ", "its `blocks` doesn't name 0001"),
    );
    one_error(
        "no blocked_by",
        &pair("[]", "[\"0001\"]"),
        ("open/0001-a.md: ", "its `blocked_by` doesn't name 0002"),
    );
    one_error(
        "no ticket",
        &pair("[]", "[\"0009\"]"),
        ("open/0002-b.md: ", "blocks \"0009\" is no ticket"),
    );
}

#[test]
fn a_let_off_ticket_passes_and_one_that_needs_no_letting_off_is_a_warning() {
    let dir = tickets(
        "let off",
        &[("open/0001-a.md", "type: feature\neffort: high", "")],
    );
    let report = dir.lint("estimate: Some((split_over: 9, let_off: [\"0001\", \"0002\"]))");
    assert!(report.passes(), "{report:?}");
    let [warning] = report.warnings.as_slice() else {
        panic!("{report:?}");
    };
    assert!(warning.contains("0002 is no open ticket"), "{warning}");
}

#[test]
fn a_file_that_isnt_a_ticket_is_named_and_a_readme_is_left_alone() {
    let dir = Tickets::new("files");
    dir.write("open/README.md", "Not a ticket.");
    dir.write("open/notes.txt", "Not one either.");
    assert_eq!(dir.lint(""), Report::default());
    dir.write("open/0001-a.md", "# No front matter");
    one_error("front", &dir.lint(""), ("open/0001-a.md: ", "`---`"));
    dir.ticket("open/0001-a.md", "", "");
    dir.ticket("open/00012-long.md", "id: \"0001\"", "");
    let errors = dir.lint("").errors;
    assert!(
        errors
            .iter()
            .any(|e| e.starts_with("open/00012-long.md: ") && e.contains("`NNNN-slug.md`")),
        "{errors:?}"
    );
}

#[test]
fn a_sibling_is_asked_once_and_only_when_a_ticket_names_it() {
    let dir = tickets(
        "asked once",
        &[
            (
                "open/0001-a.md",
                "blocked_by: [\"one#0001\", \"one#0002\"]",
                "",
            ),
            ("open/0002-b.md", "blocked_by: [\"one#0003\"]", ""),
            (
                "open/0003-c.md",
                "status: blocked\nblocked_by: [\"one#0002\"]",
                "",
            ),
            (
                "open/0004-d.md",
                "status: blocked\nblocked_by: [\"form#0002\"]",
                "",
            ),
        ],
    );
    let rules = rules(
        "siblings: {\"one\": LookUp(\"a/one\"), \"two\": LookUp(\"a/two\"), \"form\": ByForm}",
    );
    let fed = Fed::default();
    let (report, _) = lint(&dir.folder(), &rules, &fed);
    assert_eq!(*fed.0.borrow(), ["a/one"]);
    let [unknown, blocked] = report.errors.as_slice() else {
        panic!("{report:?}");
    };
    assert!(
        unknown.starts_with("open/0002-b.md: ") && unknown.contains("no ticket of a/one"),
        "{unknown}"
    );
    assert!(
        blocked.starts_with("open/0003-c.md: ") && blocked.contains("every blocker is done"),
        "{blocked}"
    );
}

#[test]
fn tickets_in_the_engines_shape_pass_with_its_section() {
    let dir = tickets(
        "engine",
        &[
            (
                "open/0001-a.md",
                "type: feature\nmodel: opus-5.6 / gpt-6.2-sol\neffort: xhigh\n\
                 touches: [\"crates/a/\"]\nrank: 2\nblocked_by: [\"game#0001\", \"crew#0002\"]",
                "**Estimated size:** about 2,200 lines\n**Split:** past 1,000 lines.",
            ),
            (
                "open/0002-b.md",
                "title: \"Parked: b\"\nstatus: blocked\nmodel: opus-5.6 / gpt-6.2-sol\ntier: 1",
                "> **Parked** until 1.0.",
            ),
            (
                "open/0009-old.md",
                "type: infra\neffort: high\nmodel: sonnet-5.6 / gpt-6.1-terra",
                "",
            ),
            (
                "done/0003-c.md",
                "model: opus-5.5 / gpt-6.1-sol\ncompleted: 2026-12-30",
                "## Acceptance criteria\n\n- [ ] a",
            ),
            (
                "done/0004-d.md",
                "type: bug\nmodel: opus-5.6 / gpt-6.2-sol",
                "## Acceptance criteria\n\n- [ ] ~~a~~ (not done: moved to 0001)\n\n\
                 ## Completion notes\n\nFollow-ups: 0001\nGuard: a test",
            ),
        ],
    );
    assert_eq!(dir.lint(ENGINE), Report::default());
}

#[test]
fn tickets_in_the_games_shape_pass_with_its_section() {
    let dir = tickets(
        "game",
        &[
            (
                "open/0001-a.md",
                "type: design-decision\nnick_input: answer-first\nblocks: [\"0002\"]\n\
                 blocked_by: [\"engine#0123\"]",
                "",
            ),
            (
                "open/0002-b.md",
                "type: playtest\nblocked_by: [\"0001\"]\nblocks: []",
                "",
            ),
            (
                "open/0003-c.md",
                "title: \"Parked: c\"\nstatus: blocked\ntype: content\nblocks: []",
                "> **Parked** until the demo.",
            ),
            (
                "done/0004-d.md",
                "type: tuning\nmodel: old\ncompleted: 2026-12-03\nblocks: []",
                "## Acceptance criteria\n\n- [ ] a\n\n## Completion notes\n\nDone.",
            ),
        ],
    );
    assert_eq!(dir.lint(GAME), Report::default());
}

// The command itself.

/// The commands every `shuyi-crew.ron` has.
const COMMANDS: &str = "version: 1, commands: (items: \"echo 0001 a\", footprint: \"echo {id}\", \
                        conflicts: \"echo {ids}\", checks: [])";

/// A stand-in for `gh`: it keeps each call's words in `calls`, and prints
/// the file `open` or `done`, by the folder asked for, or fails without it.
fn stand_in(dir: &Path) -> PathBuf {
    let (name, text) = if cfg!(windows) {
        (
            "gh.cmd",
            "@echo off\r\necho %2>>\"%~dp0calls\"\r\nset f=done\r\n\
             echo %2| findstr /e open >nul && set f=open\r\n\
             if not exist \"%~dp0%f%\" (echo HTTP 404 1>&2& exit /b 1)\r\ntype \"%~dp0%f%\"\r\n"
                .to_owned(),
        )
    } else {
        (
            "gh.sh",
            "#!/bin/sh\nhere=$(dirname \"$0\")\necho \"$2\" >> \"$here/calls\"\n\
             f=${2##*/}\n[ -f \"$here/$f\" ] || { echo HTTP 404 >&2; exit 1; }\ncat \"$here/$f\"\n"
                .to_owned(),
        )
    };
    let path = dir.join(name);
    fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    path
}

fn crew(dir: &Path, gh: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .env("SHUYI_CREW_GH", gh)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn a_sibling_is_looked_up_by_its_file_names_and_one_unread_is_a_warning() {
    let dir = tickets(
        "command",
        &[("open/0001-a.md", "blocked_by: [\"engine#0007\"]", "")],
    );
    let root = &dir.0;
    let gh = stand_in(root);
    fs::write(
        root.join("shuyi-crew.ron"),
        format!("({COMMANDS}, tickets: Some((siblings: {{\"engine\": LookUp(\"a/b\")}})))"),
    )
    .unwrap_or_else(|e| panic!("{e}"));

    let out = crew(root, &gh, &["tickets", "lint"]);
    let said = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        said.starts_with("warning: the tickets of a/b couldn't be read"),
        "{said}"
    );
    assert!(
        said.contains("HTTP 404") && said.contains("unchecked: engine#0007"),
        "{said}"
    );
    assert!(
        said.ends_with("1 tickets in tickets: 0 errors, 1 warnings\n"),
        "{said}"
    );

    let _ = fs::remove_file(root.join("calls"));
    let list = |name: &str, lines: &str| {
        fs::write(root.join(name), lines).unwrap_or_else(|e| panic!("{e}"));
    };
    list("open", "false\n0001-x.md\n");
    list("done", "false\nREADME.md\n0007-y.md\n");
    let out = crew(root, &gh, &["tickets", "lint"]);
    assert_eq!(
        text(&out.stdout),
        "1 tickets in tickets: 0 errors, 0 warnings\n",
        "{out:?}"
    );
    let calls = fs::read_to_string(root.join("calls")).unwrap_or_default();
    let calls: Vec<&str> = calls.lines().map(str::trim).collect();
    assert_eq!(
        calls,
        [
            "repos/a/b/git/trees/main:tickets/open",
            "repos/a/b/git/trees/main:tickets/done"
        ]
    );

    list("done", "false\n0008-z.md\n");
    let out = crew(root, &gh, &["tickets", "lint", "--json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let answer: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(answer["schema"], "shuyi-crew/tickets-lint/v1");
    assert_eq!(answer["tickets"], 1);
    assert_eq!(answer["warnings"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        answer["errors"][0],
        "open/0001-a.md: blocked_by \"engine#0007\" is no ticket of a/b: write the id of one"
    );

    // A part of a folder is not the folder.
    list("done", "true\n0007-y.md\n");
    let out = crew(root, &gh, &["tickets", "lint"]);
    assert!(
        text(&out.stdout).contains("only a part of the folder"),
        "{out:?}"
    );
}

#[test]
fn a_project_with_no_section_has_no_ticket_read() {
    let dir = Tickets::new("no section");
    dir.write("open/0001-a.md", "broken");
    let root = &dir.0;
    let gh = stand_in(root);
    fs::write(root.join("shuyi-crew.ron"), format!("({COMMANDS})"))
        .unwrap_or_else(|e| panic!("{e}"));
    let out = crew(root, &gh, &["tickets", "lint"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "shuyi-crew: `shuyi-crew.ron` names no `tickets` section: no ticket is checked\n"
    );
    let out = crew(root, &gh, &["items"]);
    assert_eq!(text(&out.stdout).trim(), "0001  a", "{out:?}");
    let out = crew(root, &gh, &["tickets"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

#[test]
fn the_folder_is_the_one_the_project_names() {
    let dir = Tickets::new("folder");
    let root = &dir.0;
    fs::create_dir_all(root.join("work/items/open")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(root.join("work/items/open/0001-a.md"), "broken").unwrap_or_else(|e| panic!("{e}"));
    let gh = stand_in(root);
    let ron = |folder: &str| {
        fs::write(
            root.join("shuyi-crew.ron"),
            format!("({COMMANDS}, tickets: Some((folder: \"{folder}\")))"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        crew(root, &gh, &["tickets", "lint"])
    };
    let out = ron("work/items");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out.stdout).starts_with("error: open/0001-a.md: "),
        "{out:?}"
    );
    let out = ron("nowhere");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out.stdout).contains("no tickets folder there"),
        "{out:?}"
    );
    let out = ron("../elsewhere");
    assert!(
        text(&out.stderr).contains("shuyi-crew.ron: tickets.folder: "),
        "{out:?}"
    );
}

#[test]
fn a_gh_that_isnt_there_is_a_warning() {
    let dir = tickets(
        "no gh",
        &[("open/0001-a.md", "blocked_by: [\"engine#0007\"]", "")],
    );
    let gh = Gh {
        program: "shuyi-crew-no-such-gh-program".into(),
    };
    let rules = rules("siblings: {\"engine\": LookUp(\"a/b\")}");
    let (report, read) = lint(&dir.folder(), &rules, &gh);
    assert!(report.passes(), "{report:?}");
    assert_eq!((report.warnings.len(), read.len()), (1, 1), "{report:?}");
}

/// Links the folder `at` to the folder `to`: a junction on Windows, which
/// needs no right of its own.
fn link_folder(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(windows)]
    {
        // `mklink` reads a `/` as a switch.
        let own = |path: &Path| path.components().collect::<PathBuf>();
        let out = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([own(at), own(to)])
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{out:?}");
    }
}

/// Only ticket files are read (Nick's limit): a linked folder may hold any
/// other, inside the project or out of it.
#[test]
fn a_linked_folder_is_refused_and_never_read() {
    let outside = tickets("links outside", &[("open/0001-a.md", "", "")]);
    let dir = Tickets::new("links");
    let root = &dir.0;
    let gh = stand_in(root);
    let lint_in = |folder: &str| {
        fs::write(
            root.join("shuyi-crew.ron"),
            format!("({COMMANDS}, tickets: Some((folder: \"{folder}\")))"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        crew(root, &gh, &["tickets", "lint"])
    };
    fs::remove_dir(root.join("tickets/open")).unwrap_or_else(|e| panic!("{e}"));
    link_folder(&outside.0.join("tickets/open"), &root.join("tickets/open"));
    let out = lint_in("tickets");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = text(&out.stdout);
    assert!(
        said.starts_with("error: open/: is a link") && said.contains("\n0 tickets in tickets"),
        "{said}"
    );

    link_folder(&outside.0, &root.join("out"));
    for folder in ["out/tickets", "out"] {
        let out = lint_in(folder);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(
            text(&out.stderr).contains("tickets.folder: ")
                && text(&out.stderr).contains("is a link"),
            "{out:?}"
        );
        assert_eq!(text(&out.stdout), "", "{folder}");
    }
}

#[cfg(unix)]
#[test]
fn a_linked_file_is_refused_and_never_read() {
    let dir = Tickets::new("linked file");
    let other = dir.0.join("other.txt");
    fs::write(&other, "a secret").unwrap_or_else(|e| panic!("{e}"));
    std::os::unix::fs::symlink(&other, dir.0.join("tickets/open/0001-a.md"))
        .unwrap_or_else(|e| panic!("{e}"));
    one_error("file", &dir.lint(""), ("open/0001-a.md: ", "is a link"));
}

/// The `pull_requests` of the ticket 0272, as Shuyi Engine and the game
/// would write them, and a title of each one's forms: one that works 0001,
/// one that writes 0001 and 0004, one with no ticket.
struct Project {
    name: &'static str,
    section: &'static str,
    works: &'static str,
    writes: &'static str,
    none: &'static str,
    /// A path beside `tickets/` that one that writes tickets may change.
    beside: &'static str,
}

const PROJECTS: [Project; 2] = [
    Project {
        name: "engine",
        section: r#"pull_requests: Some((
            works: ["[{id}] "],
            writes: ["Ticket {ids}: ", "Tickets {ids}: "],
            none: (titles: ["Crew pin: ", "Post: "], branches: ["dependabot/**", "sonar/**"]),
            branch: Some("t{id}-"),
            ticket_paths: ["tickets/**", "docs/ROADMAP.md", "docs/decisions.md"],
        ))"#,
        works: "[0001] A title",
        writes: "Tickets 0001 and 0004: two of them",
        none: "Crew pin: v0.5.0",
        beside: "docs/ROADMAP.md",
    },
    Project {
        name: "game",
        section: r#"pull_requests: Some((
            works: ["[{id}] "],
            writes: ["[ticket] {ids}: ", "[tickets] "],
            none: (titles: ["Engine pin: "], branches: ["engine-pin/**", "sonar/**"]),
            branch: Some("t{id}-"),
            ticket_paths: ["tickets/**", "docs/research/**"],
        ))"#,
        works: "[0001] A title",
        writes: "[ticket] 0001, 0004: two of them",
        none: "Engine pin: 54df538",
        beside: "docs/research/a/b.md",
    },
];

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository whose `main` has 0001 and 0002 in `open/`, 0003 in `done/`
/// and a file of code.
fn repository(name: &str) -> Tickets {
    let dir = tickets(
        name,
        &[
            ("open/0001-a.md", "", ""),
            ("open/0002-b.md", "", ""),
            ("done/0003-c.md", "", ""),
        ],
    );
    put(&dir.0, "src/a.rs");
    git(&dir.0, &["init", "-q", "-b", "main"]);
    git(&dir.0, &["add", "-A"]);
    git(&dir.0, &["commit", "-q", "-m", "base"]);
    dir
}

/// Writes something new to the file `path` under `root`.
fn put(root: &Path, path: &str) {
    let path = root.join(path);
    let folder = path.parent().unwrap_or(root);
    fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    let was = fs::read_to_string(&path).unwrap_or_default();
    fs::write(&path, was + "x\n").unwrap_or_else(|e| panic!("{e}"));
}

/// Moves a ticket of `open/` to `done/`.
fn finish(dir: &Tickets, file: &str) {
    fs::remove_file(dir.0.join("tickets/open").join(file)).unwrap_or_else(|e| panic!("{e}"));
    dir.ticket(&format!("done/{file}"), "", "");
}

/// A branch off `main` with `work` committed.
fn branch(dir: &Tickets, work: impl Fn(&Tickets)) {
    git(&dir.0, &["switch", "-q", "-C", "work", "main"]);
    work(dir);
    git(&dir.0, &["add", "-A"]);
    git(&dir.0, &["commit", "-q", "--allow-empty", "-m", "work"]);
}

fn judged(dir: &Tickets, section: &str, named: Named<'_>) -> Report {
    let rules = rules(section);
    let change = Change::since(&dir.0, "main", &rules).unwrap_or_else(|e| panic!("{e}"));
    pull_request::check(
        &read(&dir.folder(), &mut Vec::new()),
        &rules,
        &change,
        named,
    )
}

fn titled(title: &str) -> Named<'_> {
    Named {
        title: Some(title),
        ..Named::default()
    }
}

#[test]
fn a_pull_request_that_works_a_ticket_moves_it_to_done() {
    for project in &PROJECTS {
        let (name, section) = (project.name, project.section);
        let dir = repository(&format!("works-{name}"));
        let named = titled(project.works);

        branch(&dir, |dir| {
            finish(dir, "0001-a.md");
            put(&dir.0, "src/a.rs");
        });
        assert_eq!(judged(&dir, section, named), Report::default(), "{name}");
        let same = Named {
            branch: Some("t0001-a"),
            ..named
        };
        assert_eq!(judged(&dir, section, same), Report::default(), "{name}");
        let other = Named {
            branch: Some("t0002-b"),
            ..named
        };
        let report = judged(&dir, section, other);
        one_error(
            name,
            &report,
            ("the pull request's title names 0001", "names 0002"),
        );
        // No title: the branch says it, and the output says so.
        let bare = Named {
            title: None,
            ..other
        };
        let report = judged(&dir, section, bare);
        one_error(name, &report, ("open/0002-b.md: ", "isn't in `done/` yet"));
        let [warning] = report.warnings.as_slice() else {
            panic!("{name}: {report:?}");
        };
        assert!(
            warning.contains("its branch alone, \"t0002-b\": it works 0002"),
            "{warning}"
        );

        branch(&dir, |dir| put(&dir.0, "src/a.rs"));
        let report = judged(&dir, section, named);
        one_error(name, &report, ("open/0001-a.md: ", "isn't in `done/` yet"));
        // One that was done before, and one that is no ticket.
        let report = judged(&dir, section, titled("[0003] C"));
        one_error(name, &report, ("done/0003-c.md: ", "it was done before"));
        let report = judged(&dir, section, titled("[0009] None"));
        one_error(name, &report, ("the pull request works 0009", "no ticket"));
    }
}

#[test]
fn wip_lets_the_open_ticket_pass_with_a_warning_and_nothing_else() {
    for project in &PROJECTS {
        let dir = repository(&format!("wip-{}", project.name));
        branch(&dir, |dir| put(&dir.0, "src/a.rs"));
        let wip = Named {
            wip: true,
            ..titled(project.works)
        };
        let report = judged(&dir, project.section, wip);
        assert!(report.passes(), "{report:?}");
        assert!(
            report.warnings.len() == 1 && report.warnings[0].starts_with("open/0001-a.md: "),
            "{report:?}"
        );
        for (title, branch, start) in [
            ("[0003] C", None, "done/0003-c.md: "),
            ("[0009] None", None, "the pull request works 0009"),
            ("No form", None, "the pull request's title \"No form\""),
            (
                project.works,
                Some("t0002-b"),
                "the pull request's title names 0001",
            ),
            (project.writes, None, "the pull request only writes tickets"),
        ] {
            let named = Named {
                branch,
                wip: true,
                ..titled(title)
            };
            let report = judged(&dir, project.section, named);
            one_error(title, &report, (start, ""));
        }
    }
}

#[test]
fn a_pull_request_that_only_writes_tickets_changes_nothing_else() {
    for project in &PROJECTS {
        let (name, section) = (project.name, project.section);
        let dir = repository(&format!("writes-{name}"));
        let named = titled(project.writes);

        let write = |dir: &Tickets| {
            dir.ticket("open/0001-a.md", "effort: high", "");
            dir.ticket("open/0004-d.md", "", "");
            put(&dir.0, project.beside);
        };
        branch(&dir, write);
        assert_eq!(judged(&dir, section, named), Report::default(), "{name}");

        branch(&dir, |dir| {
            write(dir);
            put(&dir.0, "src/a.rs");
            put(&dir.0, "docs/other.md");
        });
        let report = judged(&dir, section, named);
        let holds = "changes docs/other.md, src/a.rs: change only tickets/**";
        one_error(name, &report, ("the pull request only writes", holds));

        branch(&dir, |dir| finish(dir, "0001-a.md"));
        let report = judged(&dir, section, named);
        one_error(name, &report, ("done/0001-a.md: ", "it finishes this one"));
    }
}

#[test]
fn a_pull_request_with_no_ticket_is_asked_for_nothing_and_a_title_of_no_form_fails() {
    for project in &PROJECTS {
        let (name, section) = (project.name, project.section);
        let dir = repository(&format!("none-{name}"));
        branch(&dir, |dir| put(&dir.0, "src/a.rs"));
        let bot = Some("sonar/a/b");
        let by_branch = Named {
            branch: bot,
            ..titled("Anything at all")
        };
        for named in [titled(project.none), by_branch] {
            assert_eq!(judged(&dir, section, named), Report::default(), "{name}");
        }
        let untitled = Named {
            branch: bot,
            ..Named::default()
        };
        let report = judged(&dir, section, untitled);
        assert!(
            report.passes() && report.warnings[0].ends_with("it has no ticket"),
            "{report:?}"
        );

        let report = judged(&dir, section, titled("Anything at all"));
        let all = rules(section)
            .pull_requests
            .unwrap_or_else(|| panic!("{name}"));
        let forms = [
            &all.works,
            &all.writes,
            &all.none.titles,
            &all.none.branches,
        ];
        for form in forms.into_iter().flatten() {
            one_error(
                name,
                &report,
                ("the pull request's title ", &format!("`{form}`")),
            );
        }
    }
}

/// A base that moved on is no change of the branch's.
#[test]
fn a_branch_is_judged_from_where_it_left_its_base() {
    let dir = repository("behind");
    branch(&dir, |dir| finish(dir, "0001-a.md"));
    git(&dir.0, &["switch", "-q", "main"]);
    finish(&dir, "0002-b.md");
    put(&dir.0, "src/a.rs");
    git(&dir.0, &["add", "-A"]);
    git(&dir.0, &["commit", "-q", "-m", "on"]);
    git(&dir.0, &["switch", "-q", "work"]);
    let engine = &PROJECTS[0];
    let report = judged(&dir, engine.section, titled(engine.works));
    assert_eq!(report, Report::default());
    let report = judged(&dir, engine.section, titled(engine.writes));
    one_error("behind", &report, ("done/0001-a.md: ", "finishes"));
}

/// The command: the branch is git's own, `--base` without a section says
/// nothing of the pull request, and the two rules run with no other.
#[test]
fn the_command_judges_the_branch_checked_out() {
    let dir = repository("command-base");
    let root = &dir.0;
    let gh = stand_in(root);
    let ron = |settings: &str| {
        fs::write(
            root.join("shuyi-crew.ron"),
            format!("({COMMANDS}, tickets: Some(({settings})))"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    };
    git(root, &["switch", "-q", "-c", "t0002-b"]);
    let lint = |flags: &[&str]| {
        let out = crew(root, &gh, &[&["tickets", "lint"], flags].concat());
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    };
    let clean = "3 tickets in tickets: 0 errors, 0 warnings\n";

    ron("");
    let title = ["--base", "main", "--title", "[0001] A title"];
    assert_eq!(lint(&title), (Some(0), clean.to_owned(), String::new()));

    ron(PROJECTS[0].section);
    assert_eq!(lint(&[]), (Some(0), clean.to_owned(), String::new()));
    let (code, said, _) = lint(&title);
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("names 0001, and its branch \"t0002-b\" names 0002")
            && said.contains("error: open/0001-a.md: "),
        "{said}"
    );
    let (code, said, _) = lint(&["--base", "main", "--branch", "t0001-a", "--wip"]);
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("warning: open/0001-a.md: "), "{said}");
    let (code, said, _) = lint(&["--base", "nowhere"]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("since `nowhere` can't be told"), "{said}");
    for wrong in [
        &["--title", "x"][..],
        &["--wip"],
        &["--base"],
        &["--base", ""],
        &["--base", "--wip"],
        &["--base", "a", "--base", "b"],
        &["--strict"],
    ] {
        assert_eq!(lint(wrong).0, Some(2), "{wrong:?}");
    }

    finish(&dir, "0001-a.md");
    dir.ticket("open/0004-d.md", "blocked_by: [\"0001\"]", "");
    dir.ticket(
        "done/0005-e.md",
        "",
        "## Completion notes\n\nFollow-ups: the rest of it\n",
    );
    ron("");
    assert_eq!(lint(&["--base", "main"]).0, Some(0));
    for (setting, start) in [
        (
            "ready_on_landing: true",
            "error: open/0004-d.md: this pull request adds it",
        ),
        (
            "written_follow_ups: true",
            "error: done/0005-e.md: the Follow-ups item \"the rest of it\" names no ticket",
        ),
    ] {
        ron(setting);
        assert_eq!(lint(&[]).0, Some(0), "{setting}");
        let (code, said, _) = lint(&["--base", "main"]);
        assert_eq!(code, Some(1), "{said}");
        assert!(
            said.starts_with(start) && said.contains(" 1 errors, 0 warnings"),
            "{said}"
        );
    }
}
