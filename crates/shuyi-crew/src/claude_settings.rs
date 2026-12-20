//! The lines of a project's Claude Code settings (`.claude/settings.json`)
//! that offer Shuyi Studio to everyone who trusts the folder and keep it up
//! to date: this repository's marketplace with its auto-update on, and the
//! plugin turned on (ticket 0116, `docs/studio-plugins.md`).
//!
//! [`plan`] reads the file and says what to write; [`Plan::write`] writes
//! it. Only the two keys' Shuyi Crew entries are added: every other key and
//! value is kept as its text was, in its place. A file that isn't a JSON
//! object, or whose entries already say otherwise, is refused, and nothing
//! is written.

use std::path::{Path, PathBuf};

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;
use serde_json::value::RawValue;

/// The settings file, from the project's root.
pub const FILE: &str = ".claude/settings.json";
/// This repository's marketplace, as its `.claude-plugin/marketplace.json`
/// names it.
pub const MARKETPLACE: &str = "shuyi-crew";
/// The repository the marketplace is read from.
pub const REPO: &str = "ibasho-corp/shuyi-crew";
/// Shuyi Studio's plugin name.
pub const PLUGIN: &str = "shuyi-studio";

/// The entries, in the file's order: the top-level key, the entry's key
/// under it, and its value.
#[must_use]
pub fn entries() -> [(&'static str, String, Value); 2] {
    [
        (
            "extraKnownMarketplaces",
            MARKETPLACE.to_owned(),
            serde_json::json!({
                "source": { "source": "github", "repo": REPO },
                "autoUpdate": true
            }),
        ),
        (
            "enabledPlugins",
            format!("{PLUGIN}@{MARKETPLACE}"),
            Value::Bool(true),
        ),
    ]
}

/// What [`plan`] found to do.
#[derive(Debug)]
pub struct Plan {
    path: PathBuf,
    /// The file's new text, or `None` where it says it all already.
    text: Option<String>,
}

impl Plan {
    /// Whether the file needs writing.
    #[must_use]
    pub fn changes(&self) -> bool {
        self.text.is_some()
    }

    /// Writes the file where it needs writing (a temporary file renamed
    /// over it, so a reader never sees half of it); `true` where it wrote.
    ///
    /// # Errors
    ///
    /// The folder or the file can't be written.
    pub fn write(&self) -> Result<bool, String> {
        let Some(text) = &self.text else {
            return Ok(false);
        };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("`.claude/` can't be made: {e}"))?;
        }
        let temp = self.path.with_extension("json.shuyi-crew-tmp");
        std::fs::write(&temp, text).map_err(|e| format!("`{FILE}` can't be written: {e}"))?;
        std::fs::rename(&temp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("`{FILE}` can't be written: {e}")
        })?;
        Ok(true)
    }
}

/// Reads `root`'s settings file and plans the entries' addition.
///
/// # Errors
///
/// The file can't be read, isn't a JSON object, or already says otherwise
/// in an entry (the message names it): nothing is to be written.
pub fn plan(root: &Path) -> Result<Plan, String> {
    let path = root.join(FILE);
    let existing = match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("`{FILE}` can't be read: {e}: nothing is written")),
    };
    let text = merge(existing.as_deref())?;
    Ok(Plan { path, text })
}

/// The settings text with the entries added to `existing` (`None`: no
/// file), or `None` where `existing` says them all already.
///
/// # Errors
///
/// `existing` isn't a JSON object with no key twice, one of the two keys
/// holds anything but an object, or an entry says otherwise.
pub fn merge(existing: Option<&str>) -> Result<Option<String>, String> {
    let Some(existing) = existing else {
        let top = entries()
            .into_iter()
            .map(|(key, entry, value)| (key.to_owned(), object(&[(entry, text(&value, 2))], 1)))
            .collect::<Vec<_>>();
        return Ok(Some(object(&top, 0) + "\n"));
    };
    let unreadable = |e: serde_json::Error| {
        format!(
            "`{FILE}` isn't JSON Claude Code reads ({e}): nothing is written; mend it, \
             then run this again"
        )
    };
    let Ordered(top) = serde_json::from_str::<Ordered>(existing).map_err(unreadable)?;
    let mut top: Vec<(String, String)> = top
        .into_iter()
        .map(|(k, v)| (k, v.get().to_owned()))
        .collect();
    let mut changed = false;
    for (key, entry, value) in entries() {
        let Some(at) = top.iter().position(|(k, _)| k == key) else {
            top.push((key.to_owned(), object(&[(entry, text(&value, 2))], 1)));
            changed = true;
            continue;
        };
        let Ordered(inner) = serde_json::from_str::<Ordered>(&top[at].1).map_err(|e| {
            format!(
                "`{FILE}`'s `{key}` isn't an object Claude Code reads ({e}): nothing is \
                 written; mend it, then run this again"
            )
        })?;
        if let Some((_, said)) = inner.iter().find(|(k, _)| *k == entry) {
            let said: Value = serde_json::from_str(said.get()).map_err(unreadable)?;
            if said != value {
                return Err(format!(
                    "`{FILE}` already says otherwise in `{key}`.`{entry}`: nothing is written; \
                     make it say {} (or take it out), then run this again",
                    serde_json::to_string(&value).unwrap_or_default()
                ));
            }
            continue;
        }
        let mut inner: Vec<(String, String)> = inner
            .into_iter()
            .map(|(k, v)| (k, v.get().to_owned()))
            .collect();
        inner.push((entry, text(&value, 2)));
        top[at].1 = object(&inner, 1);
        changed = true;
    }
    Ok(changed.then(|| object(&top, 0) + "\n"))
}

/// A JSON object's members in their order, each value's text as it was.
struct Ordered(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> Visitor<'de> for Members {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut members: Vec<(String, Box<RawValue>)> = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    if members.iter().any(|(k, _)| *k == key) {
                        return Err(serde::de::Error::custom(format!("`{key}` is there twice")));
                    }
                    members.push((key, value));
                }
                Ok(Ordered(members))
            }
        }
        deserializer.deserialize_map(Members)
    }
}

/// An object of `members` (each value's text as given), written as
/// `serde_json` writes one pretty at `depth` (two spaces a level).
fn object(members: &[(String, String)], depth: usize) -> String {
    if members.is_empty() {
        return "{}".to_owned();
    }
    let pad = "  ".repeat(depth + 1);
    let lines: Vec<String> = members
        .iter()
        .map(|(k, v)| {
            let key = serde_json::to_string(k).unwrap_or_default();
            format!("{pad}{key}: {v}")
        })
        .collect();
    format!("{{\n{}\n{}}}", lines.join(",\n"), "  ".repeat(depth))
}

/// `value` written as [`object`] writes it at `depth`, an object's members
/// in their order in [`entries`] (`serde_json`'s map would sort them).
fn text(value: &Value, depth: usize) -> String {
    match value {
        Value::Object(_) => {
            let order: &[&str] = if value.get("autoUpdate").is_some() {
                &["source", "autoUpdate"]
            } else {
                &["source", "repo"]
            };
            let members: Vec<(String, String)> = order
                .iter()
                .filter_map(|k| value.get(*k).map(|v| ((*k).to_owned(), text(v, depth + 1))))
                .collect();
            object(&members, depth)
        }
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Value {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    fn holds_the_entries(text: &str) {
        let v = said(text);
        for (key, entry, value) in entries() {
            assert_eq!(v[key][&entry], value, "{text}");
        }
    }

    #[test]
    fn no_file_gets_both_entries_and_a_second_run_changes_nothing() {
        let text = merge(None)
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_default();
        holds_the_entries(&text);
        // Every member of the entries written, none lost to the order.
        let lines = text.lines().count();
        assert_eq!(lines, 14, "{text}");
        assert!(text.starts_with("{\n  \"extraKnownMarketplaces\": {\n    \"shuyi-crew\": {"));
        assert!(text.ends_with("}\n"), "{text}");
        assert_eq!(merge(Some(&text)), Ok(None));
    }

    #[test]
    fn every_other_key_and_value_stays_as_its_text_was() {
        let before = r#"{"permissions": {"allow": ["Bash(ls)"], "deny": []},
  "enabledPlugins": {"other@else": false, "x@y": true},
  "env": {"A": "1"}
}"#;
        let after = merge(Some(before))
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_default();
        holds_the_entries(&after);
        let v = said(&after);
        assert_eq!(
            v["permissions"],
            said(r#"{"allow": ["Bash(ls)"], "deny": []}"#)
        );
        assert_eq!(v["env"], said(r#"{"A": "1"}"#));
        assert_eq!(v["enabledPlugins"]["other@else"], Value::Bool(false));
        // In its place, its text as it was.
        assert!(after.contains(r#""permissions": {"allow": ["Bash(ls)"], "deny": []}"#));
        let order: Vec<usize> = [
            "\"permissions\"",
            "\"enabledPlugins\"",
            "\"env\"",
            "\"extraKnownMarketplaces\"",
        ]
        .iter()
        .map(|k| after.find(k).unwrap_or(usize::MAX))
        .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{after}");
        let plugins = after.find("\"other@else\"").unwrap_or(0);
        let ours = after.find("\"shuyi-studio@shuyi-crew\"").unwrap_or(0);
        assert!(plugins < ours, "{after}");
        assert_eq!(merge(Some(&after)), Ok(None));
    }

    #[test]
    fn an_entry_already_there_in_any_order_or_spacing_is_left_alone() {
        let text = r#"{ "enabledPlugins": { "shuyi-studio@shuyi-crew": true },
  "extraKnownMarketplaces": { "shuyi-crew": { "autoUpdate": true,
    "source": { "repo": "ibasho-corp/shuyi-crew", "source": "github" } } } }"#;
        assert_eq!(merge(Some(text)), Ok(None));
    }

    #[test]
    fn a_file_it_cant_read_is_refused() {
        for bad in [
            "",
            "// a comment\n{}",
            r#"{"a": 1,}"#,
            "[]",
            r#"{"a": 1, "a": 2}"#,
            r#"{"enabledPlugins": []}"#,
            r#"{"extraKnownMarketplaces": "shuyi-crew"}"#,
            r#"{"enabledPlugins": {"x": true, "x": false}}"#,
        ] {
            let e = merge(Some(bad)).err().unwrap_or_default();
            assert!(e.contains("nothing is written"), "{bad}: {e}");
        }
    }

    #[test]
    fn an_entry_that_says_otherwise_is_refused() {
        for other in [
            r#"{"enabledPlugins": {"shuyi-studio@shuyi-crew": false}}"#,
            r#"{"extraKnownMarketplaces": {"shuyi-crew": {"source": {"source": "github",
                "repo": "ibasho-corp/shuyi-crew"}}}}"#,
            r#"{"extraKnownMarketplaces": {"shuyi-crew": {"source": {"source": "github",
                "repo": "someone/fork"}, "autoUpdate": true}}}"#,
        ] {
            let e = merge(Some(other)).err().unwrap_or_default();
            assert!(e.contains("already says otherwise"), "{other}: {e}");
        }
    }

    #[test]
    fn plan_writes_the_file_and_then_nothing() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = plan(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert!(first.changes());
        assert_eq!(first.write(), Ok(true));
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
        holds_the_entries(&text);
        let second = plan(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert!(!second.changes());
        assert_eq!(second.write(), Ok(false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
