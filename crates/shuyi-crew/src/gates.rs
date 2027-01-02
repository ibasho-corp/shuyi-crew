//! A project's checks before a push (ticket 0275, `docs/gates.md`): the
//! `gates` section of its `shuyi-crew.ron`, and which of its checks a run
//! starts. Nothing is run or read here: the program does that.
//!
//! In doubt a check runs. It is skipped only where the changed paths and the
//! groups they are in are known ([`Changes`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use shuyi_crew_plan::glob_matches;

/// The `gates` section of `shuyi-crew.ron`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Gates {
    /// The command that is given the changed paths, one a line, and prints
    /// the groups they are in.
    pub groups: Option<String>,
    /// The checks, in the order they run.
    pub list: Vec<Check>,
}

/// One check.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Check {
    /// What it is called, here and on the command line.
    pub name: String,
    /// Its steps, each a command line.
    pub run: Vec<String>,
    /// Whether `--fast` runs it.
    pub fast: bool,
    /// Which runs it is for.
    pub on: On,
    /// Which changes it is for.
    pub when: When,
    /// The CI job it stands for.
    pub job: Option<String>,
    /// What to do when it fails.
    pub hint: Option<String>,
    /// Why only CI runs it, in place of steps.
    pub ci_only: Option<String>,
    /// The folder its steps run in, from the project's root.
    pub dir: Option<String>,
    /// The environment variables its steps get.
    pub env: BTreeMap<String, String>,
}

/// Which runs a check is for.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub enum On {
    /// Each run.
    #[default]
    Any,
    /// Only one with `--push`.
    Push,
}

/// Which changes a check is for.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub enum When {
    /// Every one.
    #[default]
    Always,
    /// One of a path that one of these globs names.
    Paths(Vec<String>),
    /// One in one of these groups.
    Groups(Vec<String>),
}

/// What a run was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// The checks named: these alone, whatever changed.
    pub names: Vec<String>,
    /// Only the fast ones.
    pub fast: bool,
    /// Those for a push too.
    pub push: bool,
    /// Whatever changed.
    pub all: bool,
}

/// What the branch changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// The paths.
    pub paths: BTreeSet<String>,
    /// The groups they are in.
    pub groups: BTreeSet<String>,
}

/// What a run does with a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// It runs.
    Run,
    /// It doesn't: why.
    Skip(String),
    /// Only CI runs it: why.
    CiOnly(String),
}

/// The `gates` section of the `shuyi-crew.ron` whose text is `text`, its
/// other sections unread; `None` when it has none.
///
/// # Errors
///
/// The section is wrong: the field, and why.
pub fn of_project(text: &str) -> Result<Option<Gates>, String> {
    #[derive(Deserialize)]
    struct Only {
        #[serde(default)]
        gates: Option<Gates>,
    }
    let only: Only = ron::from_str(text).map_err(|e| format!("shuyi-crew.ron: {e}"))?;
    if let Some(gates) = &only.gates {
        gates
            .check()
            .map_err(|(field, why)| format!("shuyi-crew.ron: {field}: {why}"))?;
    }
    Ok(only.gates)
}

/// Whether `name` is a word that a command line takes for a check's name.
fn is_name(name: &str) -> bool {
    let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !name.is_empty() && !name.starts_with('-') && name.chars().all(good)
}

/// Whether `dir` is a plain path to a folder inside the project.
fn is_inside(dir: &str) -> bool {
    let plain = |part: &str| !part.is_empty() && part != "." && part != "..";
    !dir.contains(['\\', ':']) && dir.split('/').all(plain)
}

fn is_variable(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `names`, each in backticks.
pub fn named<'a>(names: impl IntoIterator<Item = &'a String>) -> String {
    let names: Vec<_> = names.into_iter().map(|name| format!("`{name}`")).collect();
    names.join(", ")
}

impl Gates {
    /// What is wrong with the section: the field, from `gates` on, and why.
    ///
    /// # Errors
    ///
    /// The first wrong field.
    pub fn check(&self) -> Result<(), (String, String)> {
        let blank = |text: &String| text.trim().is_empty();
        if self.groups.as_ref().is_some_and(blank) {
            let why = "is empty: a command is needed, or leave it out";
            return Err(("gates.groups".to_owned(), why.to_owned()));
        }
        let mut names = BTreeSet::new();
        for (i, check) in self.list.iter().enumerate() {
            let wrong = |field: &str, why: &str| {
                let why = format!("{why} (the check `{}`)", check.name);
                Err((format!("gates.list[{i}]{field}"), why))
            };
            if !is_name(&check.name) {
                let why = "is no name: letters, digits, `.`, `_` and `-`, no `-` first";
                return wrong(".name", why);
            }
            if !names.insert(&check.name) {
                return wrong(".name", "is another check's too");
            }
            match (&check.ci_only, check.run.is_empty()) {
                (None, true) => {
                    return wrong("", "has neither `run`, its steps, nor `ci_only`, why not");
                }
                (Some(_), false) => {
                    return wrong("", "has both `run` and `ci_only`: one or the other");
                }
                (Some(why), true) if blank(why) => {
                    return wrong(".ci_only", "is empty: say why only CI runs it");
                }
                _ => {}
            }
            if let Some(step) = check.run.iter().position(blank) {
                return wrong(&format!(".run[{step}]"), "is empty: a command is needed");
            }
            match &check.when {
                When::Paths(all) | When::Groups(all) if all.is_empty() || all.iter().any(blank) => {
                    return wrong(".when", "names nothing, or has an empty name");
                }
                When::Groups(_) if self.groups.is_none() => {
                    let why = "has `Groups`, and no `gates.groups` command says what is in them";
                    return wrong(".when", why);
                }
                When::Always | When::Paths(_) | When::Groups(_) => {}
            }
            if check.dir.as_ref().is_some_and(|dir| !is_inside(dir)) {
                let why = "is no folder inside the project, its parts parted by `/`";
                return wrong(".dir", why);
            }
            if !check.env.keys().all(|name| is_variable(name)) {
                let why = "names no environment variable: letters, digits and `_`, no digit first";
                return wrong(".env", why);
            }
        }
        Ok(())
    }

    /// The groups in `printed`, the `groups` command's output: a word each.
    ///
    /// # Errors
    ///
    /// No check knows one of them: which.
    pub fn read_groups(&self, printed: &str) -> Result<BTreeSet<String>, String> {
        let is_known = |group: &str| {
            self.list.iter().any(|check| match &check.when {
                When::Groups(groups) => groups.iter().any(|known| known == group),
                When::Always | When::Paths(_) => false,
            })
        };
        let groups: BTreeSet<String> = printed.split_whitespace().map(str::to_owned).collect();
        match groups.iter().find(|group| !is_known(group)) {
            Some(group) => Err(format!(
                "it named the group `{group}`, which no check knows"
            )),
            None => Ok(groups),
        }
    }

    /// The first of `names` that is no check's.
    pub fn unknown<'a>(&self, names: &'a [String]) -> Option<&'a String> {
        let is_one = |name: &String| self.list.iter().any(|check| check.name == *name);
        names.iter().find(|name| !is_one(name))
    }

    /// Each check a run `asked` like this is about, and what it does with it,
    /// in the list's order. Without `changes` none is skipped for them.
    pub fn choose(&self, asked: &Asked, changes: Option<&Changes>) -> Vec<(&Check, Choice)> {
        let about = |check: &&Check| asked.names.is_empty() || asked.names.contains(&check.name);
        let checks = self.list.iter().filter(about);
        checks
            .map(|check| (check, check.choice(asked, changes)))
            .collect()
    }
}

impl Check {
    fn choice(&self, asked: &Asked, changes: Option<&Changes>) -> Choice {
        if let Some(why) = &self.ci_only {
            return Choice::CiOnly(why.clone());
        }
        if !asked.names.is_empty() {
            return Choice::Run;
        }
        if asked.fast && !self.fast {
            return Choice::Skip("not a fast one".to_owned());
        }
        if self.on == On::Push && !asked.push {
            return Choice::Skip("only for a push".to_owned());
        }
        let Some(changes) = changes.filter(|_| !asked.all) else {
            return Choice::Run;
        };
        let (is_touched, what) = match &self.when {
            When::Always => return Choice::Run,
            When::Paths(globs) => {
                let in_one = |path: &String| globs.iter().any(|glob| glob_matches(glob, path));
                (changes.paths.iter().any(in_one), named(globs))
            }
            When::Groups(groups) => {
                let is_in = |group: &String| changes.groups.contains(group);
                let what = format!("the groups {}", named(groups));
                (groups.iter().any(is_in), what)
            }
        };
        if is_touched {
            Choice::Run
        } else {
            Choice::Skip(format!("no change in {what}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list shaped like Shuyi Engine's, from the ticket.
    const ENGINE: &str = r#"(gates: Some((
        groups: Some("bash scripts/changed-groups.sh"),
        list: [
            (name: "fmt", run: ["cargo fmt --all --check"], fast: true, job: Some("lint")),
            (name: "tickets", run: ["cargo xtask ticket-lint"], fast: true, job: Some("tickets")),
            (name: "size", run: ["shuyi-crew pr-size"], fast: true),
            (name: "tests", run: ["cargo xtask test-touched"], when: Groups(["code"]), job: Some("test")),
            (name: "sound", ci_only: Some("needs the runner's sound device"), job: Some("sound-parity")),
        ],
    )))"#;
    /// One shaped like the game's.
    const GAME: &str = r#"(gates: Some((
        list: [
            (name: "push-guard", run: ["cargo xtask push-guard"], fast: true, on: Push),
            (name: "fmt", run: ["cargo fmt --all --check"], fast: true, job: Some("lint")),
            (name: "tests", run: ["cargo nextest run"], when: Paths(["crates/**", "assets/**"]), job: Some("test"),
             hint: Some("run the failing test alone with `cargo nextest run <name>`")),
        ],
    )))"#;

    fn read(text: &str) -> Gates {
        match of_project(text) {
            Ok(Some(gates)) => gates,
            other => panic!("{other:?}"),
        }
    }

    fn changes(paths: &[&str], groups: &[&str]) -> Changes {
        let set = |all: &[&str]| all.iter().map(|s| (*s).to_owned()).collect();
        Changes {
            paths: set(paths),
            groups: set(groups),
        }
    }

    /// The names of the checks that run.
    fn run(gates: &Gates, asked: &Asked, changes: Option<&Changes>) -> Vec<String> {
        let chosen = gates.choose(asked, changes).into_iter();
        let runs = chosen.filter(|(_, choice)| *choice == Choice::Run);
        runs.map(|(check, _)| check.name.clone()).collect()
    }

    #[test]
    fn the_engines_list_goes_by_groups_and_runs_in_order() {
        let gates = read(ENGINE);
        let every = Asked::default();
        let code = changes(&["a.rs"], &["code"]);
        let doc = changes(&["a.md"], &[]);
        let all = ["fmt", "tickets", "size", "tests"];
        assert_eq!(run(&gates, &every, Some(&code)), all);
        assert_eq!(run(&gates, &every, None), all);
        assert_eq!(run(&gates, &every, Some(&doc)), all[..3]);
        let chosen = gates.choose(&every, Some(&doc));
        let why = "no change in the groups `code`".to_owned();
        assert_eq!(chosen[3].1, Choice::Skip(why));
        let why = "needs the runner's sound device".to_owned();
        assert_eq!(chosen[4].1, Choice::CiOnly(why));
        let asked = Asked {
            all: true,
            ..Asked::default()
        };
        assert_eq!(run(&gates, &asked, Some(&doc)), all);
        let asked = Asked {
            fast: true,
            ..Asked::default()
        };
        assert_eq!(run(&gates, &asked, None), all[..3]);
    }

    #[test]
    fn the_games_list_goes_by_paths_and_has_a_check_for_a_push() {
        let gates = read(GAME);
        let code = changes(&["crates/a/src/lib.rs"], &[]);
        let doc = changes(&["docs/a.md"], &[]);
        let asked = |fast, push| Asked {
            fast,
            push,
            ..Asked::default()
        };
        let pushed = ["push-guard", "fmt", "tests"];
        assert_eq!(run(&gates, &asked(false, false), Some(&code)), pushed[1..]);
        assert_eq!(run(&gates, &asked(false, true), Some(&code)), pushed);
        assert_eq!(run(&gates, &asked(true, true), Some(&code)), pushed[..2]);
        assert_eq!(run(&gates, &asked(true, false), Some(&code)), ["fmt"]);
        assert_eq!(run(&gates, &asked(false, false), Some(&doc)), ["fmt"]);
        let why = "no change in `crates/**`, `assets/**`".to_owned();
        let chosen = gates.choose(&asked(false, false), Some(&doc));
        assert_eq!(chosen[2].1, Choice::Skip(why));
    }

    #[test]
    fn a_named_check_runs_alone_whatever_changed() {
        let gates = read(GAME);
        let asked = |name: &str| Asked {
            names: vec![name.to_owned()],
            ..Asked::default()
        };
        let none = Changes::default();
        for name in ["tests", "push-guard"] {
            assert_eq!(run(&gates, &asked(name), Some(&none)), [name]);
            assert_eq!(gates.choose(&asked(name), Some(&none)).len(), 1);
        }
        let names = ["fmt".to_owned(), "nope".to_owned()];
        assert_eq!(gates.unknown(&names), Some(&names[1]));
        assert_eq!(gates.unknown(&names[..1]), None);
    }

    #[test]
    fn a_group_no_check_knows_is_an_error() {
        let gates = read(ENGINE);
        assert_eq!(
            gates.read_groups("code\n"),
            Ok(changes(&[], &["code"]).groups)
        );
        assert_eq!(gates.read_groups("\n"), Ok(BTreeSet::new()));
        let error = gates.read_groups("code\r\nimages\r\n").err();
        assert!(error.is_some_and(|e| e.contains("`images`")));
    }

    #[test]
    fn a_wrong_section_names_its_field() {
        let wrong = |section: &str| {
            let read = of_project(&format!("(gates: Some(({section})))"));
            read.err().unwrap_or_else(|| panic!("read: {section}"))
        };
        for (section, field) in [
            (r#"groups: Some(" ")"#, "gates.groups: "),
            (r#"list: [(run: ["x"])]"#, "gates.list[0].name: "),
            (
                r#"list: [(name: "-a", run: ["x"])]"#,
                "gates.list[0].name: ",
            ),
            (
                r#"list: [(name: "a", run: ["x"]), (name: "a", run: ["y"])]"#,
                "gates.list[1].name: ",
            ),
            (r#"list: [(name: "a")]"#, "gates.list[0]: has neither"),
            (
                r#"list: [(name: "a", run: ["x"], ci_only: Some("y"))]"#,
                "gates.list[0]: has both",
            ),
            (
                r#"list: [(name: "a", ci_only: Some(""))]"#,
                "gates.list[0].ci_only: ",
            ),
            (
                r#"list: [(name: "a", run: ["x", " "])]"#,
                "gates.list[0].run[1]: ",
            ),
            (
                r#"list: [(name: "a", run: ["x"], when: Paths([]))]"#,
                "gates.list[0].when: names nothing",
            ),
            (
                r#"list: [(name: "a", run: ["x"], when: Groups(["code"]))]"#,
                "gates.list[0].when: has `Groups`",
            ),
            (
                r#"list: [(name: "a", run: ["x"], dir: Some("../b"))]"#,
                "gates.list[0].dir: ",
            ),
            (
                r#"list: [(name: "a", run: ["x"], dir: Some("/b"))]"#,
                "gates.list[0].dir: ",
            ),
            (
                r#"list: [(name: "a", run: ["x"], env: {"A=B": "c"})]"#,
                "gates.list[0].env: ",
            ),
        ] {
            let error = wrong(section);
            let start = format!("shuyi-crew.ron: {field}");
            assert!(error.starts_with(&start), "{section}: {error}");
        }
        assert_eq!(of_project("(version: 1)"), Ok(None));
    }
}
