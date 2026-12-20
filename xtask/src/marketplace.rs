//! Teammates get only released versions of Shuyi Studio (ticket 0117),
//! run by `cargo xtask ticket-lint`.
//!
//! The marketplace (`.claude-plugin/marketplace.json`) names Studio at the
//! newest release tag `vX.Y.Z` whose tree holds the plugin
//! (`studio/.claude-plugin/plugin.json`), as a `git-subdir` source, so a
//! merge to `main` reaches nobody until the next release moves the
//! pointer (`docs/releasing.md`, step 5). Before any release holds the
//! plugin, there is nothing released to name, and the entry is the
//! marketplace's own folder, `./studio`.
//!
//! The pointer is checked against the tags, not the changelog: the
//! changelog names a version before its tag exists (`docs/releasing.md`,
//! step 1), and a pointer at a tag that doesn't exist yet would break
//! every teammate's update. Once a tag is pushed, the lint fails until the
//! pointer names it.

use std::path::Path;

use serde_json::Value;
use shuyi_crew::claude_settings::{PLUGIN, REPO};
use shuyi_crew::git;

/// The marketplace's manifest, from the repository's root.
pub const FILE: &str = ".claude-plugin/marketplace.json";
/// The plugin's folder in the repository.
pub const FOLDER: &str = "studio";
/// The file whose presence at a tag says the release holds the plugin.
const MANIFEST: &str = "studio/.claude-plugin/plugin.json";

/// Where the release tags are read.
pub trait Releases {
    /// The versions `X.Y.Z` tagged `vX.Y.Z`.
    ///
    /// # Errors
    ///
    /// The tags can't be read.
    fn versions(&self) -> Result<Vec<String>, String>;
    /// Whether the tag `tag` holds the plugin.
    ///
    /// # Errors
    ///
    /// The tag's tree can't be read.
    fn holds_plugin(&self, tag: &str) -> Result<bool, String>;
}

/// The tags of the git repository at a folder.
pub struct GitReleases<'r>(pub &'r Path);

impl Releases for GitReleases<'_> {
    fn versions(&self) -> Result<Vec<String>, String> {
        let list = git::text(self.0, &["tag", "--list", "v*"])?;
        Ok(list
            .lines()
            .filter_map(|tag| tag.trim().strip_prefix('v'))
            .filter(|v| number(v).is_some())
            .map(str::to_owned)
            .collect())
    }

    fn holds_plugin(&self, tag: &str) -> Result<bool, String> {
        let tree = format!("{tag}^{{tree}}");
        let listed = git::text(self.0, &["ls-tree", "--name-only", &tree, "--", MANIFEST])?;
        Ok(!listed.trim().is_empty())
    }
}

/// Reads the marketplace at `root` and checks it against the tags there.
pub fn check_repository(root: &Path) -> Vec<String> {
    match std::fs::read_to_string(root.join(FILE)) {
        Ok(text) => check(&text, &GitReleases(root)),
        Err(e) => vec![format!("{FILE} can't be read: {e}")],
    }
}

/// The source the marketplace must give Studio, given the newest release
/// holding the plugin (`None`: none does yet).
#[must_use]
pub fn expected(release: Option<&str>) -> Value {
    match release {
        None => Value::String(format!("./{FOLDER}")),
        Some(version) => serde_json::json!({
            "source": "git-subdir",
            "url": format!("https://github.com/{REPO}.git"),
            "path": FOLDER,
            "ref": format!("v{version}"),
        }),
    }
}

/// The errors of the marketplace `text` against `releases`; none when it
/// passes.
pub fn check(text: &str, releases: &impl Releases) -> Vec<String> {
    let manifest: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return vec![format!("{FILE} isn't JSON: {e}")],
    };
    let Some(entry) = manifest["plugins"]
        .as_array()
        .and_then(|plugins| plugins.iter().find(|p| p["name"] == PLUGIN))
    else {
        return vec![format!("{FILE} has no plugin `{PLUGIN}`")];
    };
    let mut versions = match releases.versions() {
        Ok(versions) => versions,
        Err(e) => return vec![format!("{FILE}: the release tags can't be read: {e}")],
    };
    versions.sort_by_key(|v| number(v));
    let mut newest = None;
    for version in versions.iter().rev() {
        match releases.holds_plugin(&format!("v{version}")) {
            Ok(true) => {
                newest = Some(version.as_str());
                break;
            }
            Ok(false) => {}
            Err(e) => return vec![format!("{FILE}: tag `v{version}` can't be read: {e}")],
        }
    }
    let want = expected(newest);
    if entry["source"] == want {
        return Vec::new();
    }
    let why = match newest {
        Some(v) => format!(
            "teammates get only released versions of Studio, and the newest release holding \
             it is `v{v}`"
        ),
        None => "no release holds Studio yet, so the marketplace serves its own folder".to_owned(),
    };
    vec![format!(
        "{FILE}: `{PLUGIN}`'s source must be {want} ({why}; docs/releasing.md, step 5)"
    )]
}

/// `X.Y.Z` as three numbers, for ordering.
fn number(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    let n = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tags, each with whether it holds the plugin.
    struct Fake(Vec<(&'static str, bool)>);

    impl Releases for Fake {
        fn versions(&self) -> Result<Vec<String>, String> {
            Ok(self.0.iter().map(|(v, _)| (*v).to_owned()).collect())
        }
        fn holds_plugin(&self, tag: &str) -> Result<bool, String> {
            Ok(self
                .0
                .iter()
                .any(|(v, holds)| *holds && tag == format!("v{v}")))
        }
    }

    fn manifest(source: &Value) -> String {
        serde_json::json!({
            "name": "shuyi-crew",
            "plugins": [{ "name": "shuyi-studio", "source": source }],
        })
        .to_string()
    }

    #[test]
    fn before_any_release_holds_studio_the_marketplace_serves_its_own_folder() {
        let tags = Fake(vec![("0.1.0", false), ("0.2.0", false)]);
        assert_eq!(
            check(&manifest(&expected(None)), &tags),
            Vec::<String>::new()
        );
        let early = manifest(&expected(Some("0.2.0")));
        assert_eq!(check(&early, &tags).len(), 1);
    }

    #[test]
    fn once_a_release_holds_it_the_marketplace_names_the_newest_such_tag() {
        // 0.10.0 sorts after 0.9.0 as a number, not as text.
        let tags = Fake(vec![("0.2.0", false), ("0.9.0", true), ("0.10.0", true)]);
        let pointed = expected(Some("0.10.0"));
        assert_eq!(pointed["ref"], "v0.10.0");
        assert_eq!(pointed["path"], "studio");
        assert_eq!(check(&manifest(&pointed), &tags), Vec::<String>::new());
        for wrong in [expected(None), expected(Some("0.9.0"))] {
            let errors = check(&manifest(&wrong), &tags);
            assert_eq!(errors.len(), 1, "{wrong}");
            assert!(errors[0].contains("v0.10.0"), "{errors:?}");
        }
    }

    #[test]
    fn a_marketplace_without_studio_or_unreadable_fails() {
        let tags = Fake(Vec::new());
        assert_eq!(check("{", &tags).len(), 1);
        assert_eq!(check(r#"{"plugins": []}"#, &tags).len(), 1);
    }

    #[test]
    fn this_repository_s_marketplace_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert_eq!(check_repository(&root), Vec::<String>::new());
    }
}
