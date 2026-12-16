//! `shuyi-crew context` on fixture projects (ticket 3706): git
//! repositories in temporary folders whose commands print files the test
//! writes.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .env_remove("SHUYI_CREW_ARM")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// The standard output and error of a call that must exit 0.
fn ok(dir: &Path, args: &[&str]) -> (String, String) {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    (text(&out.stdout), text(&out.stderr))
}

/// The command printing the file `path` (folders split by `/`).
fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// `command`, then `placeholder` in a comment, so the command names it and
/// ignores its value.
fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("context")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    for sub in ["fp", "item"] {
        fs::create_dir_all(dir.join(sub)).unwrap_or_else(|e| panic!("{e}"));
    }
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// `n` standing rules, a list line each, led by its id.
fn rules(n: usize) -> String {
    let mut text = String::from("# Standing rules\n\n");
    for i in 1..=n {
        let _ = writeln!(
            text,
            "- [`D-2026-10-14.{i}`](decisions.md#x): rule number {i} of the project."
        );
    }
    text
}

/// `n` lines of `what`.
fn lines(what: &str, n: usize) -> String {
    (1..=n).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{what} {i:03}: a line of the section, as printed");
        out
    })
}

/// The `context` block: each section's command, `None` to leave one out.
struct Sections {
    item: Option<String>,
    decisions: Option<String>,
    outlines: Option<String>,
    docs: Option<String>,
}

impl Sections {
    /// Every section from a file the test writes.
    fn files() -> Self {
        Self {
            item: Some(print_file("item/{id}.json")),
            decisions: Some(print_file("decisions.txt")),
            outlines: Some(print_file("outlines.txt")),
            docs: Some(ignoring(&print_file("docs.txt"), "{id}")),
        }
    }
}

/// A git repository on `main` in `dir`, its one item `0001` writing
/// `src/a.rs`, `docs/b.md` and the resource `registry`, its context
/// sections `sections`.
fn project(dir: &Path, sections: &Sections) {
    let opt = |s: &Option<String>| {
        s.as_ref()
            .map_or("None".to_owned(), |s| format!("Some({s:?})"))
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         footprint: {:?},\n        conflicts: {:?},\n        checks: [],\n        \
         charter: Some({:?}),\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n    \
         context: Some((\n        item: {},\n        decisions: {},\n        \
         outlines: {},\n        docs: {},\n    )),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("charter.md"),
        opt(&sections.item),
        opt(&sections.decisions),
        opt(&sections.outlines),
        opt(&sections.docs),
    );
    write(dir, "shuyi-crew.ron", &ron);
    write(dir, "items.txt", "0001\n");
    let fp = json!({
        "paths": [
            {"path": "src/a.rs", "planned": false, "reasons": ["named"]},
            {"path": "docs/b.md", "planned": true, "reasons": ["named"]},
        ],
        "resources": [{"id": "registry", "kind": "Exclusive", "reasons": []}],
    });
    write(dir, "fp/0001.json", &fp.to_string());
    let item = json!({
        "title": "Packs say what they cut",
        "goal": "A worker gets what its item needs, and knows what was left out.",
        "text": "Build `context`.\n\nKeep the planner pure.",
        "acceptance": [
            "A pack fits its budget.",
            "A pack over its budget warns.",
        ],
    });
    write(dir, "item/0001.json", &item.to_string());
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(dir, "charter.md", &rules(5));
    write(
        dir,
        "decisions.txt",
        "src/a.rs:\n  ADR-0187: the planner is pure (docs/adr/0187.md)\n",
    );
    write(dir, "outlines.txt", &lines("outline", 10));
    write(dir, "docs.txt", &lines("doc", 10));
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// `context --json`'s answer, checked against its schema.
fn context_json(dir: &Path, args: &[&str]) -> Value {
    let mut all = vec!["context", "0001", "--json"];
    all.extend(args);
    let (out, _) = ok(dir, &all);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/context.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// The journal's `charter-read` events.
fn reads(dir: &Path) -> usize {
    let journal = dir.join(".git/shuyi-crew/journal.jsonl");
    fs::read_to_string(journal)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("\"kind\":\"charter-read\""))
        .count()
}

/// The pack's closing block.
fn closing(pack: &str) -> &str {
    pack.split_once("## Before you start\n")
        .map_or_else(|| panic!("no closing block in:\n{pack}"), |(_, c)| c)
}

#[test]
fn a_pack_fits_its_budget_holds_the_rules_and_decisions_and_its_read_id_is_accepted() {
    let dir = folder("fits");
    project(&dir, &Sections::files());
    let (pack, err) = ok(&dir, &["context", "0001"]);
    assert!(pack.len() <= 24_576, "{} bytes", pack.len());
    for want in [
        "# Context pack: 0001\n",
        "0001: Packs say what they cut\nGoal: A worker gets what its item needs, and knows \
         what was left out.\n\nBuild `context`.\n\nKeep the planner pure.\n",
        "- [`D-2026-10-14.5`](decisions.md#x): rule number 5 of the project.\n",
        "ADR-0187: the planner is pure",
        "outline 010:",
        "doc 010:",
        "whole: `shuyi-crew context 0001 --section decisions`",
        "whole: `shuyi-crew charter`",
    ] {
        assert!(pack.contains(want), "{want:?} in:\n{pack}");
    }
    let end = closing(&pack);
    assert!(
        end.starts_with(
            "\nGoal: A worker gets what its item needs, and knows what was left out.\n\
             Acceptance:\n- A pack fits its budget.\n- A pack over its budget warns.\n\
             Standing rules (charter sha256:"
        ),
        "{end}"
    );
    assert!(
        end.contains("cut: nothing; read further as you need\n"),
        "{end}"
    );
    assert!(
        end.contains("Read id: R1 for worker main: quote `--ack R1`"),
        "{end}"
    );
    // The byte count is on standard error, never in the pack.
    let count = format!("the pack of 0001 is {} of 24576 bytes", pack.len());
    assert!(err.contains(&count), "{err}");
    assert!(!pack.contains(&format!("{}", pack.len())), "{pack}");
    assert!(!pack.contains("24576"), "{pack}");
    assert_eq!(reads(&dir), 1);

    // The read id it issued is the charter's: a gated call takes it.
    let claim = crew(&dir, &["claim", "src/a.rs", "--ack", "R1"]);
    assert!(claim.status.success(), "{claim:?}");
    // And the claim is on its resources: the next pack's journal has it.
    let (again, _) = ok(&dir, &["context", "0001"]);
    assert!(again.contains("claim by main: path:src/a.rs"), "{again}");
}

#[test]
fn a_fixed_part_over_the_budget_prints_exits_0_and_warns_each_size() {
    let dir = folder("over");
    project(&dir, &Sections::files());
    write(&dir, "charter.md", &rules(400));
    let out = crew(&dir, &["context", "0001", "--budget", "4096"]);
    assert!(out.status.success(), "{out:?}");
    let (pack, err) = (text(&out.stdout), text(&out.stderr));
    assert!(pack.len() > 4_096);
    assert!(
        pack.contains("rule number 400 of the project."),
        "the rules whole"
    );
    assert!(pack.contains("Acceptance:\n- A pack fits its budget."));
    let warning = err
        .lines()
        .find(|l| l.starts_with("shuyi-crew: warning: "))
        .unwrap_or_else(|| panic!("no warning in:\n{err}"));
    assert!(warning.contains("over its budget of 4096"), "{warning}");
    for size in [
        "item ",
        "rules ",
        "decisions 0 of ",
        "outlines 0 of ",
        "closing ",
    ] {
        assert!(warning.contains(size), "{size:?} in {warning}");
    }
    let value = context_json(&dir, &["--budget", "4096"]);
    assert_eq!(value["warnings"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_cut_pack_names_each_cut_with_its_ref_and_its_count_is_only_in_json_and_stderr() {
    let dir = folder("cut");
    project(&dir, &Sections::files());
    write(&dir, "outlines.txt", &lines("outline", 400));
    write(&dir, "docs.txt", &lines("doc", 400));
    let (pack, err) = ok(&dir, &["context", "0001", "--budget", "8192"]);
    assert!(pack.len() <= 8_192, "{} bytes", pack.len());
    let end = closing(&pack);
    assert!(
        end.contains("cut: outlines (whole; `shuyi-crew context 0001 --section outlines`), docs ("),
        "{end}"
    );
    assert!(
        end.contains(
            "lines kept; `shuyi-crew context 0001 --section docs`); read further as you need"
        ),
        "{end}"
    );
    assert!(!pack.contains("## Its footprint's files"), "{pack}");
    assert!(pack.contains("[cut here: "), "{pack}");
    assert!(
        err.contains(&format!("is {} of 8192 bytes", pack.len())),
        "{err}"
    );

    let value = context_json(&dir, &["--budget", "8192"]);
    assert_eq!(value["budget"], 8_192);
    let bytes = value["bytes"].as_u64().unwrap_or_default();
    assert!(bytes > 0 && bytes <= 8_192, "{value}");
    let text = value["text"].as_str().unwrap_or_default();
    assert_eq!(text.len() as u64, bytes);
    assert!(!text.contains(&bytes.to_string()), "{text}");
    assert!(!text.contains("8192"), "{text}");
    assert_eq!(value["cut"][0]["section"], "outlines");
    assert_eq!(value["cut"][0]["kept"], 0);
    assert_eq!(value["cut"][1]["section"], "docs");

    // The ref prints the whole.
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "outlines"]);
    assert_eq!(whole, lines("outline", 400));
}

#[test]
fn since_prints_only_the_changed_sections_and_no_read_id_without_the_rules() {
    let dir = folder("since");
    project(&dir, &Sections::files());
    let first = context_json(&dir, &[]);
    let digest = first["digest"].as_str().unwrap_or_default().to_owned();
    assert_eq!(first["read"]["read"], "R1");
    assert_eq!(reads(&dir), 1);

    // Nothing changed: one line, and no read id.
    let (same, _) = ok(&dir, &["context", "0001", "--since", &digest]);
    assert_eq!(
        same,
        format!("unchanged    {digest}: nothing changed since that pack\n")
    );
    let unchanged = context_json(&dir, &["--since", &digest]);
    assert_eq!(unchanged["unchanged"], true);
    assert_eq!(reads(&dir), 1);

    // The decisions changed: only they print, and the rules don't, so no
    // read id is issued.
    write(
        &dir,
        "decisions.txt",
        "src/a.rs:\n  ADR-0188: a newer decision\n",
    );
    let (pack, _) = ok(&dir, &["context", "0001", "--since", &digest]);
    assert!(pack.contains("ADR-0188: a newer decision"), "{pack}");
    for gone in ["## Standing rules", "## The item", "## Docs", "Read id:"] {
        assert!(!pack.contains(gone), "{gone:?} in:\n{pack}");
    }
    let end = closing(&pack);
    assert!(end.contains("so no read id is issued"), "{end}");
    assert!(
        end.contains(
            "unchanged since that pack, not printed: item, rules, outlines, docs, journal"
        ),
        "{end}"
    );
    assert!(
        end.contains("Acceptance:\n- A pack fits its budget."),
        "{end}"
    );
    assert_eq!(reads(&dir), 1);
    let value = context_json(&dir, &["--since", &digest]);
    assert_eq!(value["read"], Value::Null);
    assert_eq!(
        value["left_out"],
        json!(["item", "rules", "outlines", "docs", "journal"])
    );
    assert_eq!(reads(&dir), 1);

    // The goal alone changed: the item prints again, the goal in it.
    let item = json!({
        "title": "Packs say what they cut",
        "goal": "A worker knows what was left out of its pack.",
        "text": "Build `context`.\n\nKeep the planner pure.",
        "acceptance": ["A pack fits its budget.", "A pack over its budget warns."],
    });
    write(&dir, "item/0001.json", &item.to_string());
    let (pack, _) = ok(&dir, &["context", "0001", "--since", &digest]);
    assert!(pack.contains("## The item and its acceptance"), "{pack}");
    assert!(
        pack.contains("Goal: A worker knows what was left out of its pack.\n\nBuild"),
        "{pack}"
    );
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "item"]);
    assert!(
        whole.contains("Goal: A worker knows what was left out"),
        "{whole}"
    );

    // So with an empty title: its goal is no less shown.
    let untitled = |goal: &str| {
        json!({"title": "", "goal": goal, "acceptance": ["A pack fits its budget."]}).to_string()
    };
    write(&dir, "item/0001.json", &untitled("First goal."));
    let before = context_json(&dir, &["--since", &digest]);
    let untitled_digest = before["digest"].as_str().unwrap_or_default().to_owned();
    write(&dir, "item/0001.json", &untitled("Second goal."));
    let (pack, _) = ok(&dir, &["context", "0001", "--since", &untitled_digest]);
    assert!(pack.contains("0001\nGoal: Second goal.\n"), "{pack}");
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "item"]);
    assert!(whole.starts_with("0001\nGoal: Second goal.\n"), "{whole}");

    // The charter changed: the rules print, and a read id with them.
    write(&dir, "charter.md", &rules(6));
    let (pack, _) = ok(&dir, &["context", "0001", "--since", &digest]);
    assert!(pack.contains("## Standing rules"), "{pack}");
    assert!(pack.contains("Read id: R2 for worker main"), "{pack}");
    assert_eq!(reads(&dir), 2);
}

#[test]
fn an_items_own_headings_nest_under_its_section_and_its_digest_is_of_the_item_as_gathered() {
    let dir = folder("item-headings");
    project(&dir, &Sections::files());
    let text = "## Context\nWhy.\n\n```md\n## not a heading\n```\n\n### Steps\n#hashtag";
    let item = json!({
        "title": "Packs say what they cut",
        "goal": "A worker gets what its item needs.",
        "text": text,
        "acceptance": ["A pack fits its budget."],
    });
    write(&dir, "item/0001.json", &item.to_string());

    let (pack, _) = ok(&dir, &["context", "0001"]);
    let headings: Vec<&str> = pack.lines().filter(|l| l.starts_with("## ")).collect();
    assert!(
        headings
            .iter()
            .all(|h| !h.contains("Context") && !h.contains("Steps")),
        "{headings:?}"
    );
    for want in [
        "\n#### Context\nWhy.\n",
        "```md\n## not a heading\n```\n",
        "\n##### Steps\n#hashtag\n",
    ] {
        assert!(pack.contains(want), "{want:?} in:\n{pack}");
    }
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "item"]);
    assert!(whole.contains("\n#### Context\n"), "{whole}");

    // The digest is of the item as gathered: its text as given.
    let gathered = format!(
        "0001: Packs say what they cut\nGoal: A worker gets what its item needs.\n\n{text}\n\n\
         Acceptance:\n- A pack fits its budget.\n"
    );
    let hex: String = Sha256::digest(gathered.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    let value = context_json(&dir, &[]);
    let digest = value["digest"].as_str().unwrap_or_default();
    let first = digest
        .strip_prefix("pack:")
        .and_then(|d| d.split('.').next())
        .unwrap_or_else(|| panic!("{digest}"));
    assert!(hex.starts_with(first), "{first} is not {hex}");
}

#[test]
fn a_section_without_its_command_gets_the_paths_only() {
    let dir = folder("paths-only");
    project(
        &dir,
        &Sections {
            item: None,
            decisions: None,
            outlines: None,
            docs: None,
        },
    );
    let (pack, _) = ok(&dir, &["context", "0001"]);
    for want in [
        "shuyi-crew.ron names no `context.decisions`: the paths only.\nsrc/a.rs\ndocs/b.md\n",
        "shuyi-crew.ron names no `context.outlines`: the paths only.\n",
        "shuyi-crew.ron names no `context.item`: read the item yourself.",
        "Acceptance: none given.",
    ] {
        assert!(pack.contains(want), "{want:?} in:\n{pack}");
    }
}

#[test]
fn the_paths_reach_a_command_on_its_input_and_in_its_placeholder() {
    let dir = folder("paths");
    project(
        &dir,
        &Sections {
            outlines: Some("sort".to_owned()),
            decisions: Some("echo governs {paths}".to_owned()),
            ..Sections::files()
        },
    );
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "outlines"]);
    assert_eq!(whole, "docs/b.md\nsrc/a.rs\n");
    let (whole, _) = ok(&dir, &["context", "0001", "--section", "decisions"]);
    assert!(
        whole.starts_with("governs ") && whole.contains("src/a.rs") && whole.contains("docs/b.md"),
        "{whole}"
    );
}

/// The pack of a fixed item, byte for byte. To write it again after a
/// change, run this test with `SHUYI_CREW_BLESS=1`, and review the diff.
#[test]
fn the_pack_of_a_fixed_item_is_its_snapshot() {
    let dir = folder("snapshot");
    project(&dir, &Sections::files());
    write(&dir, "outlines.txt", &lines("outline", 120));
    let (pack, _) = ok(&dir, &["context", "0001", "--budget", "6144"]);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/context-0001.txt");
    if std::env::var_os("SHUYI_CREW_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap_or(&path)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, &pack).unwrap_or_else(|e| panic!("{e}"));
        return;
    }
    let want = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n");
    assert!(
        pack == want,
        "the pack differs from tests/golden/context-0001.txt: run this test with \
         SHUYI_CREW_BLESS=1 and review the diff.\nThe pack:\n{pack}"
    );
}
