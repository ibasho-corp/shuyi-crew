//! How many lines of shipping code a change has, by `AGENTS.md` rule 10,
//! which gives a big one a `CodeRabbit` review: `pr-ready` ([`super::ready`],
//! ticket 0132) says when one is due that nobody asked for.
//!
//! Shipping code is Rust under `crates/*/src/` and `xtask/src/` without its
//! test modules, `.github/workflows/` and `deny.toml`. The count is read
//! from one diff with each file whole, so a line of an inline test module is
//! known by what is around it.

use std::path::Path;

use super::ready::ok;
use super::sessions::Runner;

/// From how many lines of shipping code a pull request gets a review.
const REVIEWED: usize = 300;

/// The same, for the code that writes git state.
const STATE_REVIEWED: usize = 100;

const CREW: &str = "crates/shuyi-crew/src/";

/// The code that writes git refs, pushes, merges or writes files under the
/// git common dir, under [`CREW`].
const STATE: [&str; 6] = [
    "git.rs", "refs.rs", "ids.rs", "land.rs", "land/", "store.rs",
];

/// The lines a change adds and removes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Size {
    code: usize,
    /// Those of [`STATE`].
    state: usize,
}

impl Size {
    /// Why the change gets a review, `None` when rule 10 gives it none.
    pub(super) fn reviewed(self) -> Option<String> {
        if self.code >= REVIEWED {
            Some(format!("{} lines of shipping code", self.code))
        } else if self.state >= STATE_REVIEWED {
            Some(format!(
                "{} lines of code that writes git state",
                self.state
            ))
        } else {
            None
        }
    }
}

/// The size of what `head` changes since it left `base`, both commits here.
///
/// # Errors
///
/// `git` failed: why.
pub(super) fn size(
    runner: &dyn Runner,
    root: &Path,
    base: &str,
    head: &str,
) -> Result<Size, String> {
    let range = format!("{base}...{head}");
    let args = [
        "-c",
        "core.quotePath=false",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--find-renames",
        "--unified=1000000",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        &range,
        "--",
        "crates",
        "xtask/src",
        ".github/workflows",
        "deny.toml",
    ];
    Ok(counted(&ok(runner, root, "git", &args)?))
}

/// Whether `path` is shipping code.
fn ships(path: &str) -> bool {
    if path == "deny.toml" || path.starts_with(".github/workflows/") {
        return true;
    }
    let inside = path.strip_prefix("xtask/src/").or_else(|| {
        let (_, inside) = path.strip_prefix("crates/")?.split_once('/')?;
        inside.strip_prefix("src/")
    });
    inside.is_some_and(|p| {
        p.strip_suffix(".rs")
            .is_some_and(|p| p.split('/').all(|part| part != "tests"))
    })
}

fn writes_state(path: &str) -> bool {
    path.strip_prefix(CREW).is_some_and(|p| {
        STATE
            .iter()
            .any(|s| p == *s || (s.ends_with('/') && p.starts_with(s)))
    })
}

/// Where one side of a file is, line by line.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum At {
    #[default]
    Code,
    /// After a `#[cfg(test)]` indented so far.
    Marked(usize),
    /// In the module it marks, which ends at a `}` indented as far.
    Tests(usize),
}

impl At {
    /// Takes `line` in; whether it is a test module's.
    fn is_test(&mut self, line: &str) -> bool {
        let text = line.trim();
        let indent = line.len() - line.trim_start().len();
        match *self {
            Self::Code if text == "#[cfg(test)]" => *self = Self::Marked(indent),
            Self::Code => return false,
            // Another attribute of the module.
            Self::Marked(_) if text.starts_with("#[") => {}
            Self::Marked(at) if text.contains("mod ") && text.ends_with('{') => {
                *self = Self::Tests(at);
            }
            Self::Marked(_) => *self = Self::Code,
            Self::Tests(at) if text == "}" && indent == at => *self = Self::Code,
            Self::Tests(_) => {}
        }
        true
    }
}

/// Counts `diff`, each of its files whole.
fn counted(diff: &str) -> Size {
    let mut size = Size::default();
    let (mut from, mut path) = ("", "");
    let (mut old, mut new) = (At::Code, At::Code);
    // In a hunk, a line that starts with `--- ` is a removed one.
    let mut in_hunk = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            (from, path) = ("", "");
            (old, new) = (At::Code, At::Code);
            in_hunk = false;
            continue;
        }
        if !in_hunk {
            if let Some(p) = line.strip_prefix("--- ") {
                from = p.strip_prefix("a/").unwrap_or_default();
            } else if let Some(p) = line.strip_prefix("+++ ") {
                // A deleted file has only its old path.
                path = p.strip_prefix("b/").unwrap_or(from);
            }
            in_hunk = line.starts_with("@@ ");
            continue;
        }
        let Some((sign, text)) = line.split_at_checked(1) else {
            continue;
        };
        let in_tests = match sign {
            "+" => new.is_test(text),
            "-" => old.is_test(text),
            " " => {
                old.is_test(text);
                new.is_test(text);
                continue;
            }
            _ => continue,
        };
        if !in_tests && ships(path) {
            size.code += 1;
            size.state += usize::from(writes_state(path));
        }
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diff of `path`, its hunk `lines`.
    fn diff(path: &str, lines: &str) -> String {
        format!(
            "diff --git a/{path} b/{path}\nindex 1..2 100644\n--- a/{path}\n+++ b/{path}\n@@ -1,9 +1,9 @@\n{lines}"
        )
    }

    fn code(path: &str) -> usize {
        counted(&diff(path, "+one\n-two\n same\n")).code
    }

    #[test]
    fn only_shipping_code_counts() {
        for ships in [
            "crates/shuyi-crew/src/land.rs",
            "crates/shuyi-crew-plan/src/a/b.rs",
            "xtask/src/tickets/ready.rs",
            ".github/workflows/ci.yml",
            "deny.toml",
        ] {
            assert_eq!(code(ships), 2, "{ships}");
        }
        for not in [
            "crates/shuyi-crew/tests/land.rs",
            "crates/shuyi-crew/src/fix/tests.rs",
            "crates/shuyi-crew/src/tests/a.rs",
            "crates/shuyi-crew/src/step.md",
            "crates/shuyi-crew/Cargo.toml",
            "xtask/tests/skills.rs",
            "docs/land.md",
        ] {
            assert_eq!(code(not), 0, "{not}");
        }
    }

    #[test]
    fn a_test_modules_lines_dont_count_and_the_code_around_it_does() {
        let lines = " fn a() {}\n+fn b() {}\n #[cfg(test)]\n mod tests {\n+    fn t() {}\n-    fn u() {}\n }\n+fn c() {}\n+#[cfg(test)]\n+mod more;\n-fn d() {}\n";
        assert_eq!(counted(&diff("xtask/src/a.rs", lines)).code, 3);
        let nested = " mod a {\n     #[cfg(test)]\n     mod tests {\n+        fn t() {\n+        }\n     }\n+    fn b() {}\n }\n";
        assert_eq!(counted(&diff("xtask/src/a.rs", nested)).code, 1);
    }

    #[test]
    fn a_removed_line_that_looks_like_a_header_and_a_deleted_file_count() {
        assert_eq!(
            counted(&diff("xtask/src/a.rs", "--- a/x\n+++ b/x\n")).code,
            2
        );
        let gone = "diff --git a/xtask/src/a.rs b/xtask/src/a.rs\ndeleted file mode 100644\n--- a/xtask/src/a.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-fn a() {}\n";
        assert_eq!(counted(gone).code, 1);
    }

    #[test]
    fn a_review_is_for_300_lines_or_100_that_write_git_state() {
        let lines = |n: usize| "+x\n".repeat(n);
        let reviewed = |path: &str, n: usize| counted(&diff(path, &lines(n))).reviewed();
        assert_eq!(reviewed("xtask/src/a.rs", 299), None);
        assert_eq!(
            reviewed("xtask/src/a.rs", 300).as_deref(),
            Some("300 lines of shipping code")
        );
        for state in ["land.rs", "land/merge.rs", "store.rs"] {
            let path = format!("{CREW}{state}");
            assert_eq!(reviewed(&path, 99), None);
            assert_eq!(
                reviewed(&path, 100).as_deref(),
                Some("100 lines of code that writes git state")
            );
        }
        assert_eq!(reviewed(&format!("{CREW}landed.rs"), 100), None);
    }
}
