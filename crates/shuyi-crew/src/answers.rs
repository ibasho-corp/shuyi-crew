//! What a project's `footprint`, `conflicts` and `context.item` commands
//! answer, in Shuyi Crew's own contract, version 1
//! (`docs/shuyi-crew-ron.md`, *The footprint and conflicts JSON*, and
//! `docs/context.md`). The footprint's and the conflicts' shape is the one
//! Shuyi Engine's ticket commands answer in, so the engine's profile works
//! unchanged; any project whose command prints the same shape works the
//! same.
//!
//! A field these types don't name is ignored (a project may say more). A
//! field missing or of the wrong type is an error that names its path
//! (`resources[2].kind`). The schemas under `docs/schemas/` are generated
//! from these types, and a test fails when one drifts.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// The most permille: a rate is `0..=1000`.
pub const MAX_PERMILLE: u16 = 1000;

/// An item's footprint: the files and the shared resources it is expected
/// to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/footprint/v1")]
pub struct Footprint {
    /// The files (`a/b.rs`), folders (`a/b/`) and globs (`a/*/c.rs`) it
    /// writes.
    pub paths: Vec<PathEntry>,
    /// The project's shared resources it writes.
    pub resources: Vec<ResourceEntry>,
}

/// A file, a folder or a glob an item writes, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PathEntry {
    /// The path, from the project's root, with `/` between folders.
    pub path: String,
    /// It isn't in the repository yet.
    pub planned: bool,
    /// Why the project thinks the item writes it.
    pub reasons: Vec<String>,
}

/// A shared resource an item writes, how two writers fare, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ResourceEntry {
    /// The resource's id, as the project names it. Never `path:...`: a
    /// path goes in `paths`, and a resource with that id would be read as
    /// a path, its kind lost.
    #[serde(deserialize_with = "resource_id")]
    #[schemars(regex(pattern = r"^(?!path:)"))]
    pub id: String,
    /// How two items both writing it fare.
    pub kind: Kind,
    /// Why the project thinks the item writes it.
    pub reasons: Vec<String>,
}

/// How two items both writing a resource fare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Kind {
    /// Never two at once.
    Exclusive,
    /// Each adds; they merge mechanically.
    Append,
    /// A text merge, conflicting in this many pairs of 1,000.
    Ordinary(
        #[serde(deserialize_with = "permille")]
        #[schemars(range(max = 1000))]
        u16,
    ),
    /// The text may merge cleanly and the result still break the checks:
    /// two writers conflict in this many pairs of 1,000, the planner
    /// scoring them at that rate. Added in footprint v1.1; an older
    /// footprint, which never says it, reads unchanged.
    Semantic(
        #[serde(deserialize_with = "permille")]
        #[schemars(range(max = 1000))]
        u16,
    ),
}

/// Which of some items may run together: one row a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/conflicts/v1")]
pub struct Conflicts {
    /// The pairs. A row naming an item the plan doesn't plan (an open
    /// pull request, `#812`) is left out.
    pub pairs: Vec<Row>,
}

/// One pair's verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Row {
    /// One item.
    pub a: String,
    /// The other.
    pub b: String,
    /// Whether they may run together.
    pub together: bool,
    /// The pair's conflict score; 1000 when a rule holds them apart.
    #[serde(deserialize_with = "permille")]
    #[schemars(range(max = 1000))]
    pub score_permille: u16,
    /// Why, sorted.
    pub reasons: Vec<String>,
    /// An `apart` whose reason is precise enough to hold the pair apart.
    /// An `apart` that isn't trusted runs only as speculative.
    pub trusted: bool,
}

/// A work item and its acceptance, as a project's `context.item` command
/// answers (`shuyi-crew context`, ticket 3706).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/item/v1")]
pub struct ItemV1 {
    /// Its title, one line.
    pub title: String,
    /// Its goal, one line: the title when left out.
    #[serde(default)]
    pub goal: Option<String>,
    /// What the worker reads of it, as text: its context, scope and steps.
    #[serde(default)]
    pub text: Option<String>,
    /// Its acceptance criteria, one each.
    pub acceptance: Vec<String>,
}

/// Every open item, ready or not, as a project's `graph` command answers
/// (ticket 3732): what `course` unfolds a goal through, and where `plan`
/// reads what each item needs of the user. Shuyi Crew parses no ticket
/// file: the project says these, and nothing else is read of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/graph/v1")]
pub struct GraphV1 {
    /// The open items: each not done, ready or not.
    pub items: Vec<GraphItem>,
}

/// One open item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GraphItem {
    /// Its id, as `items` and `footprint` name it.
    pub id: String,
    /// Its title, one line.
    #[serde(default)]
    pub title: Option<String>,
    /// Its milestone, which a course's goal may name.
    #[serde(default)]
    pub milestone: Option<String>,
    /// The ids it still waits for: not done, whatever repository they are
    /// in (`2100`, `game#1300`).
    #[serde(default)]
    pub waits_for: Vec<String>,
    /// What it needs of the user, if anything: `decision` or `setup`
    /// before its work starts, `sign-off` on its result before it lands.
    #[serde(default)]
    pub human: Option<HumanV1>,
    /// Parked: starting it is the user's call.
    #[serde(default)]
    pub parked: bool,
    /// Why it isn't ready when that is neither a wait nor parked (`in
    /// progress`, `status: blocked`), as the project says it.
    #[serde(default)]
    pub reason: Option<String>,
    /// The branch its worker works on (ticket 0102): `step` makes it, from
    /// the `main` the item lands on, when it starts the item.
    #[serde(default)]
    pub branch: Option<String>,
    /// Its model pair, `<claude word> / <openai word>`, as `harness launch
    /// --model` takes it (ticket 0102).
    #[serde(default)]
    pub model: Option<String>,
    /// Its effort word, as `harness launch --effort` takes it (ticket 0102).
    #[serde(default)]
    pub effort: Option<String>,
    /// The slots it reserves, its worker counted in them, as `harness
    /// launch --agents` takes it; left out, one (ticket 0102).
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub agents: Option<u32>,
}

/// What an item needs of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HumanV1 {
    /// A design decision only the user makes.
    Decision,
    /// A setup step only the user takes.
    Setup,
    /// The user's look at its result before it lands.
    SignOff,
}

/// A number of permille, refused over 1000.
fn permille<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let n = u16::deserialize(d)?;
    if n > MAX_PERMILLE {
        return Err(serde::de::Error::custom(format!(
            "{n} permille is more than {MAX_PERMILLE}"
        )));
    }
    Ok(n)
}

/// A resource's id, refused when it starts `path:`.
fn resource_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let id = String::deserialize(d)?;
    if id.starts_with("path:") {
        return Err(serde::de::Error::custom(format!(
            "`{id}` starts `path:`, which names a path: a path goes in `paths`"
        )));
    }
    Ok(id)
}

/// `value` read as a `T`, or why not: the path of the field that is wrong
/// (`resources[0].kind`, `.` the answer itself), and what is wrong with it.
pub fn read<T: for<'de> Deserialize<'de>>(value: &serde_json::Value) -> Result<T, String> {
    serde_path_to_error::deserialize(value).map_err(|e| {
        let path = e.path().to_string();
        format!("at `{path}`: {}", e.inner())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_footprint_reads_each_kind_and_ignores_fields_it_doesnt_know() {
        let value = json!({
            "schema": "shuyi-tickets/footprint/v1",
            "ticket": "3701",
            "paths": [{"path": "a/b.rs", "planned": false, "reasons": ["named"], "more": 1}],
            "resources": [
                {"id": "x", "kind": "Exclusive", "reasons": []},
                {"id": "y", "kind": "Append", "reasons": []},
                {"id": "z", "kind": {"Ordinary": 120}, "reasons": []},
                {"id": "w", "kind": {"Semantic": 300}, "reasons": []},
            ],
            "lift_words": ["schema"],
        });
        let f: Footprint = read(&value).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(f.paths[0].path, "a/b.rs");
        let kinds: Vec<Kind> = f.resources.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Exclusive,
                Kind::Append,
                Kind::Ordinary(120),
                Kind::Semantic(300)
            ]
        );
    }

    #[test]
    fn a_missing_or_mistyped_field_is_named_by_its_path() {
        let e = read::<Footprint>(&json!({"paths": []})).err();
        assert_eq!(
            e.as_deref(),
            Some("at `.`: missing field `resources`"),
            "{e:?}"
        );
        let e = read::<Footprint>(&json!({
            "paths": [],
            "resources": [{"id": "x", "kind": "Shared", "reasons": []}],
        }))
        .err()
        .unwrap_or_default();
        assert!(
            e.starts_with("at `resources[0].kind`: unknown variant `Shared`"),
            "{e}"
        );
        let e = read::<Footprint>(&json!({
            "paths": [{"path": 3, "planned": false, "reasons": []}],
            "resources": [],
        }))
        .err()
        .unwrap_or_default();
        assert!(e.starts_with("at `paths[0].path`: invalid type"), "{e}");
    }

    #[test]
    fn a_rate_over_1000_permille_is_refused() {
        let e = read::<Footprint>(&json!({
            "paths": [],
            "resources": [{"id": "x", "kind": {"Ordinary": 1001}, "reasons": []}],
        }))
        .err()
        .unwrap_or_default();
        assert!(e.contains("resources[0].kind"), "{e}");
        assert!(e.contains("1001 permille is more than 1000"), "{e}");
        let e = read::<Footprint>(&json!({
            "paths": [],
            "resources": [{"id": "x", "kind": {"Semantic": 1001}, "reasons": []}],
        }))
        .err()
        .unwrap_or_default();
        assert!(e.contains("1001 permille is more than 1000"), "{e}");
        let row = json!({"a": "1", "b": "2", "together": true, "score_permille": 2000,
                         "reasons": [], "trusted": false});
        let e = read::<Conflicts>(&json!({"pairs": [row]}))
            .err()
            .unwrap_or_default();
        assert!(e.starts_with("at `pairs[0].score_permille`"), "{e}");
    }

    #[test]
    fn a_resource_whose_id_names_a_path_is_refused() {
        let e = read::<Footprint>(&json!({
            "paths": [],
            "resources": [{"id": "path:registry", "kind": "Exclusive", "reasons": []}],
        }))
        .err()
        .unwrap_or_default();
        assert!(
            e.starts_with("at `resources[0].id`: `path:registry` starts `path:`"),
            "{e}"
        );
    }

    #[test]
    fn a_conflicts_answer_reads_its_rows() {
        let value = json!({
            "schema": "shuyi-tickets/conflicts/v1",
            "hold_at_permille": 500,
            "pairs": [{"a": "1", "b": "#812", "pr_ticket": null, "together": false,
                       "score_permille": 1000, "reasons": ["r"], "trusted": true, "trust": "x"}],
        });
        let c: Conflicts = read(&value).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.pairs.len(), 1);
        assert!(c.pairs[0].trusted && !c.pairs[0].together);
        let e = read::<Conflicts>(&json!("none")).err().unwrap_or_default();
        assert!(e.starts_with("at `.`: invalid type: string"), "{e}");
    }
}
