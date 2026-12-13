//! `shuyi-crew.ron`, read from a project's root: the commands through which
//! Shuyi Crew reaches the project (`AGENTS.md`, rule 4). The schema is
//! `docs/shuyi-crew-ron.md`'s.

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use shuyi_crew::cap::SessionNeed;

/// The file's name, at a project's root.
pub const FILE: &str = "shuyi-crew.ron";

/// The only schema version this program reads.
pub const VERSION: u32 = 1;

/// A project's `shuyi-crew.ron`.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The schema's version: [`VERSION`].
    pub version: u32,
    /// The project's commands.
    pub commands: Commands,
    /// What one building session needs; [`SessionNeed::DEFAULT`] when
    /// left out.
    #[serde(default)]
    pub session: Option<Session>,
}

impl Config {
    /// The project's need for one building session, if it sets one. A
    /// [`parse`]d file's is never refused.
    pub fn session_need(&self) -> Option<SessionNeed> {
        self.session.and_then(|s| s.need().ok())
    }
}

/// `session`: what one building session needs. A field left out is
/// [`SessionNeed::DEFAULT`]'s.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Logical cores, at least 1.
    #[serde(default = "default_cores")]
    pub cores: u32,
    /// Memory, in MiB, at least 1.
    #[serde(default = "default_memory_mib")]
    pub memory_mib: u64,
    /// Disk for a worktree and its build, in MiB, at least 1.
    #[serde(default = "default_disk_mib")]
    pub disk_mib: u64,
}

impl Session {
    /// The need it says, or which field is 0.
    fn need(self) -> Result<SessionNeed, shuyi_crew::cap::ZeroNeed> {
        SessionNeed::new(self.cores, self.memory_mib, self.disk_mib)
    }
}

fn default_cores() -> u32 {
    SessionNeed::DEFAULT.cores
}

fn default_memory_mib() -> u64 {
    SessionNeed::DEFAULT.memory_mib
}

fn default_disk_mib() -> u64 {
    SessionNeed::DEFAULT.disk_mib
}

/// The project's commands, each run in its root by the platform's shell.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    /// Lists the items ready to start, one a line, its id first.
    pub items: String,
    /// The line `items` prints when no item is ready: an output whose only
    /// non-blank line is this (trimmed) is no item.
    #[serde(default)]
    pub items_none: Option<String>,
    /// An item's footprint, as JSON; `{id}` is the item.
    pub footprint: String,
    /// Which items may run together, as JSON; `{ids}` is the items.
    pub conflicts: String,
    /// The doubts about the items' dependencies, warnings only.
    #[serde(default)]
    pub doubts: Option<String>,
    /// A new id, reserved for a branch; `{block}` is its block.
    #[serde(default)]
    pub new_id: Option<String>,
    /// The resources some paths write, as JSON; the paths come on its
    /// standard input, one a line.
    #[serde(default)]
    pub resources: Option<String>,
    /// The checks a branch passes before it lands; exit 0 is a pass.
    pub checks: Vec<String>,
}

/// Reads `root`'s `shuyi-crew.ron`: `Ok(None)` when it has none.
pub fn load(root: &Path) -> Result<Option<Config>, String> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).map(Some),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{FILE}: {e}")),
    }
}

/// Parses a `shuyi-crew.ron`. An error starts with the file's name and the
/// field that is wrong (`commands.footprint`), then says where and why.
pub fn parse(text: &str) -> Result<Config, String> {
    let mut de = ron::Deserializer::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    let config: Config = match serde_path_to_error::deserialize(&mut de) {
        Ok(config) => config,
        Err(e) => {
            // A syntax error between fields ends the path with `?`: the
            // struct it is in is the field to name.
            let path = e.path().to_string();
            let path = path.strip_suffix(".?").unwrap_or(&path).to_owned();
            let spanned = de.span_error(e.into_inner());
            return Err(if path == "." {
                format!("{FILE}: {spanned}")
            } else {
                format!("{FILE}: {path}: {spanned}")
            });
        }
    };
    de.end()
        .map_err(|e| format!("{FILE}: {}", de.span_error(e)))?;
    check(&config).map_err(|(field, why)| format!("{FILE}: {field}: {why}"))?;
    Ok(config)
}

/// What serde can't say: the version, empty commands, the placeholders
/// each command needs, a blank `items_none` and a 0 in `session`.
fn check(config: &Config) -> Result<(), (String, String)> {
    if config.version != VERSION {
        return Err((
            "version".to_owned(),
            format!(
                "{} is not a version this program reads (only {VERSION})",
                config.version
            ),
        ));
    }
    if let Some(session) = config.session
        && let Err(zero) = session.need()
    {
        return Err((
            format!("session.{}", zero.field),
            shuyi_crew::cap::ZeroNeed::WHY.to_owned(),
        ));
    }
    let c = &config.commands;
    if let Some(none) = &c.items_none
        && none.trim().is_empty()
    {
        return Err((
            "commands.items_none".to_owned(),
            "is blank: a line is needed, or leave it out".to_owned(),
        ));
    }
    let mut fields: Vec<(String, &str, Option<&str>)> = vec![
        ("commands.items".to_owned(), &c.items, None),
        ("commands.footprint".to_owned(), &c.footprint, Some("{id}")),
        ("commands.conflicts".to_owned(), &c.conflicts, Some("{ids}")),
    ];
    if let Some(doubts) = &c.doubts {
        fields.push(("commands.doubts".to_owned(), doubts, None));
    }
    if let Some(new_id) = &c.new_id {
        fields.push(("commands.new_id".to_owned(), new_id, Some("{block}")));
    }
    if let Some(resources) = &c.resources {
        fields.push(("commands.resources".to_owned(), resources, None));
    }
    for (i, check) in c.checks.iter().enumerate() {
        let mut field = "commands.checks".to_owned();
        let _ = write!(field, "[{i}]");
        fields.push((field, check, None));
    }
    for (field, command, placeholder) in fields {
        if command.trim().is_empty() {
            return Err((field, "is empty: a command is needed".to_owned()));
        }
        if let Some(placeholder) = placeholder
            && !command.contains(placeholder)
        {
            return Err((field, format!("has no `{placeholder}` placeholder")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"(
    version: 1,
    commands: (
        items: "list",
        items_none: Some("none"),
        footprint: "footprint {id}",
        conflicts: "conflicts {ids}",
        doubts: Some("doubt"),
        new_id: Some("next {block}"),
        resources: Some("resources"),
        checks: ["check a", "check b"],
    ),
)"#;

    /// `GOOD` with `from` replaced by `to`, which must be there.
    fn with(from: &str, to: &str) -> String {
        assert!(GOOD.contains(from), "{from}");
        GOOD.replacen(from, to, 1)
    }

    /// The error of `text`, which must fail.
    fn error(text: &str) -> String {
        match parse(text) {
            Ok(config) => panic!("parsed: {config:?}"),
            Err(e) => e,
        }
    }

    fn assert_names(text: &str, field: &str) {
        let e = error(text);
        assert!(
            e.starts_with(&format!("{FILE}: {field}: ")),
            "expected the error to name `{field}`: {e}"
        );
    }

    #[test]
    fn a_good_file_reads_every_field() {
        let config = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            config,
            Config {
                version: 1,
                commands: Commands {
                    items: "list".to_owned(),
                    items_none: Some("none".to_owned()),
                    footprint: "footprint {id}".to_owned(),
                    conflicts: "conflicts {ids}".to_owned(),
                    doubts: Some("doubt".to_owned()),
                    new_id: Some("next {block}".to_owned()),
                    resources: Some("resources".to_owned()),
                    checks: vec!["check a".to_owned(), "check b".to_owned()],
                },
                session: None,
            }
        );
    }

    /// `GOOD` with `session` set to `session`.
    fn with_session(session: &str) -> String {
        GOOD.replacen("\n)", &format!("\n    session: {session},\n)"), 1)
    }

    #[test]
    fn session_is_read_and_left_out_is_the_default() {
        assert_eq!(
            parse(GOOD).unwrap_or_else(|e| panic!("{e}")).session_need(),
            None
        );
        let need = |c, m, d| SessionNeed::new(c, m, d).ok();
        for (session, expected) in [
            (
                "Some((cores: 4, memory_mib: 8192, disk_mib: 20480))",
                need(4, 8192, 20480),
            ),
            ("Some((memory_mib: 1))", need(2, 1, 10 * 1024)),
            ("Some(())", Some(SessionNeed::DEFAULT)),
            ("None", None),
        ] {
            let config = parse(&with_session(session)).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(config.session_need(), expected, "{session}");
        }
    }

    #[test]
    fn a_zero_in_session_is_refused_by_name() {
        for field in ["cores", "memory_mib", "disk_mib"] {
            let text = with_session(&format!("Some(({field}: 0))"));
            assert_names(&text, &format!("session.{field}"));
            assert!(error(&text).ends_with("is 0; a session needs at least 1"));
        }
    }

    #[test]
    fn session_errors_name_session() {
        assert_names(&with_session("Some((cores: \"4\"))"), "session.cores");
        assert_names(&with_session("Some((cores: -1))"), "session.cores");
        let e = error(&with_session("Some((threads: 4))"));
        assert!(e.starts_with(&format!("{FILE}: session")), "{e}");
        assert!(e.contains("threads"), "{e}");
        // An option is written `Some(...)`.
        assert_names(&with_session("(cores: 4)"), "session");
    }

    #[test]
    fn the_optional_commands_may_be_none_or_left_out() {
        let none = with("Some(\"doubt\")", "None");
        assert_eq!(
            parse(&none)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .doubts,
            None
        );
        let left_out = with("        new_id: Some(\"next {block}\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .new_id,
            None
        );
    }

    #[test]
    fn items_none_is_read_and_may_be_left_out_but_not_blank() {
        let left_out = with("        items_none: Some(\"none\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .items_none,
            None
        );
        assert_names(
            &with("Some(\"none\")", "Some(\"  \")"),
            "commands.items_none",
        );
        assert!(error(&with("Some(\"none\")", "Some(\"\")")).contains("is blank"));
        assert_names(&with("Some(\"none\")", "\"none\""), "commands.items_none");
    }

    #[test]
    fn version_errors_name_version() {
        assert_names(&with("version: 1", "version: \"1\""), "version");
        assert_names(&with("version: 1", "version: 2"), "version");
        assert!(error(&with("version: 1", "version: 2")).contains("only 1"));
        // A field missing from the top level is named in the message.
        let e = error(&with("    version: 1,\n", ""));
        assert!(e.contains("`version`"), "{e}");
    }

    #[test]
    fn a_missing_field_is_named() {
        let e = error(&with("        items: \"list\",\n", ""));
        assert!(e.starts_with(&format!("{FILE}: commands: ")), "{e}");
        assert!(e.contains("items"), "{e}");
        let e = error(&with("        checks: [\"check a\", \"check b\"],\n", ""));
        assert!(e.contains("checks"), "{e}");
    }

    #[test]
    fn an_unknown_field_is_named() {
        let e = error(&with("items:", "itmes:"));
        assert!(e.starts_with(&format!("{FILE}: commands")), "{e}");
        assert!(e.contains("itmes"), "{e}");
    }

    #[test]
    fn items_errors_name_items() {
        assert_names(&with("items: \"list\"", "items: 3"), "commands.items");
        assert_names(&with("items: \"list\"", "items: \" \""), "commands.items");
    }

    #[test]
    fn footprint_errors_name_footprint() {
        assert_names(
            &with("footprint: \"footprint {id}\"", "footprint: [\"x\"]"),
            "commands.footprint",
        );
        let e = error(&with("footprint {id}", "footprint"));
        assert!(
            e.starts_with(&format!("{FILE}: commands.footprint: ")),
            "{e}"
        );
        assert!(e.contains("`{id}`"), "{e}");
    }

    #[test]
    fn conflicts_errors_name_conflicts() {
        assert_names(
            &with("conflicts: \"conflicts {ids}\"", "conflicts: None"),
            "commands.conflicts",
        );
        let e = error(&with("conflicts {ids}", "conflicts {id}"));
        assert!(
            e.starts_with(&format!("{FILE}: commands.conflicts: ")),
            "{e}"
        );
        assert!(e.contains("`{ids}`"), "{e}");
    }

    #[test]
    fn doubts_errors_name_doubts() {
        // An option is written `Some(...)`.
        assert_names(&with("Some(\"doubt\")", "\"doubt\""), "commands.doubts");
        assert_names(&with("Some(\"doubt\")", "Some(\"\")"), "commands.doubts");
    }

    #[test]
    fn new_id_errors_name_new_id() {
        assert_names(
            &with("Some(\"next {block}\")", "Some(1)"),
            "commands.new_id",
        );
        let e = error(&with("next {block}", "next"));
        assert!(e.starts_with(&format!("{FILE}: commands.new_id: ")), "{e}");
        assert!(e.contains("`{block}`"), "{e}");
    }

    #[test]
    fn resources_errors_name_resources() {
        assert_names(
            &with("Some(\"resources\")", "\"resources\""),
            "commands.resources",
        );
        assert_names(
            &with("Some(\"resources\")", "Some(\" \")"),
            "commands.resources",
        );
        let left_out = with("        resources: Some(\"resources\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .resources,
            None
        );
    }

    #[test]
    fn checks_errors_name_checks() {
        assert_names(
            &with("[\"check a\", \"check b\"]", "\"check a\""),
            "commands.checks",
        );
        assert_names(
            &with("[\"check a\", \"check b\"]", "[\"check a\", 2]"),
            "commands.checks[1]",
        );
        assert_names(
            &with("[\"check a\", \"check b\"]", "[\"check a\", \"\"]"),
            "commands.checks[1]",
        );
    }

    #[test]
    fn an_empty_check_list_is_allowed() {
        let config =
            parse(&with("[\"check a\", \"check b\"]", "[]")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.commands.checks, Vec::<String>::new());
    }

    #[test]
    fn bad_ron_says_where() {
        let e = error(&with("items: \"list\",", "items: \"list\""));
        // The comma is missing at the end of line 4: the next field, line
        // 5, is where it is found missing.
        assert!(e.starts_with(&format!("{FILE}: commands: 5:")), "{e}");
        assert!(e.contains("comma"), "{e}");
        let e = error(&format!("{GOOD} trailing"));
        assert!(e.starts_with(&format!("{FILE}: ")), "{e}");
    }

    #[test]
    fn a_missing_file_is_none_and_a_folder_in_its_place_an_error() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(load(&dir), Ok(None));
        std::fs::write(dir.join(FILE), GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert!(load(&dir).unwrap_or_else(|e| panic!("{e}")).is_some());
        std::fs::remove_file(dir.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir(dir.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            load(&dir)
                .err()
                .unwrap_or_else(|| panic!("no error"))
                .starts_with(FILE)
        );
        std::fs::remove_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    }

    /// The docs page's example is `docs/profiles/shuyi-engine.ron`, the
    /// file the nightly job writes as Shuyi Engine's `shuyi-crew.ron`, and
    /// this program reads it.
    #[test]
    fn the_engine_profile_is_the_docs_example_and_reads() {
        let page = include_str!("../../../docs/shuyi-crew-ron.md").replace("\r\n", "\n");
        let profile = include_str!("../../../docs/profiles/shuyi-engine.ron");
        let example = page
            .split_once("## Example: Shuyi Engine's profile")
            .and_then(|(_, rest)| rest.split_once("```ron\n"))
            .and_then(|(_, rest)| rest.split_once("```"))
            .map_or_else(
                || panic!("the docs page has the engine's profile in a ron block"),
                |(block, _)| block,
            );
        assert_eq!(
            example,
            profile.replace("\r\n", "\n"),
            "docs/shuyi-crew-ron.md's example and docs/profiles/shuyi-engine.ron differ"
        );
        let config = parse(profile).unwrap_or_else(|e| panic!("{e}"));
        // The engine's `tickets ready` on a day with none (ticket 0008).
        assert_eq!(
            config.commands.items_none.as_deref(),
            Some("No ticket is ready.")
        );
    }
}
