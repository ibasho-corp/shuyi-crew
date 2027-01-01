//! `cargo xtask test-touched` (ticket 0231): before a push, a session runs
//! the tests its change touches, and CI runs them all.
//!
//! A full run costs about half an hour of CPU, and CI repeats it on three
//! systems for the same pull request. [`choose`] turns the changed paths
//! into the tests to run, without I/O; [`changed`] and [`packages`] read
//! what it needs, and [`Choice::nextest_args`] is what nextest is given.
//!
//! The choice follows names, never a map of which source a test runs
//! through: a change in a package runs its unit tests, `src/<name>.rs` or
//! `src/<name>/` the `tests/<name>*.rs` beside it, and a changed
//! `tests/<name>.rs` itself. A path it doesn't know in a package runs that
//! package's every test, and one it knows nowhere runs everything, so a
//! gap here costs time, never a test.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

/// A workspace package: a folder with a `Cargo.toml`, named as its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// Its folder, from the root, with `/`: `crates/shuyi-crew`.
    pub dir: String,
    /// Its integration tests: `land` for `tests/land.rs` or
    /// `tests/land/main.rs`.
    pub tests: Vec<String>,
}

impl Package {
    /// The package's name: its folder's.
    #[must_use]
    pub fn name(&self) -> &str {
        self.dir.rsplit('/').next().unwrap_or(&self.dir)
    }
}

/// Files outside the packages: a prefix (a folder, ending in `/`) or a whole
/// path; the tests of other packages than `xtask` that read them, a package
/// and a test each; and the packages whose unit tests do. `xtask`'s own
/// integration tests are [`READERS`], for each of them.
type Outside = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

/// The first that fits a path is its rule.
const OUTSIDE: &[Outside] = &[
    ("tickets/", &[], &[]),
    ("changelog/", &[], &[]),
    ("docs/schemas/", SCHEMA_READERS, &["shuyi-crew"]),
    ("docs/profiles/", &[], &["shuyi-crew"]),
    ("docs/", &[], &[]),
    (".claude/", SKILL_READERS, &[]),
    (".claude-plugin/", STUDIO_READERS, &["xtask"]),
    ("studio/", STUDIO_READERS, &["xtask"]),
    (".github/", &[], &[]),
    (".gitignore", &[], &[]),
    ("AGENTS.md", &[], &[]),
    ("CHANGELOG.md", &[], &[]),
    ("CLAUDE.md", &[], &[]),
    ("LICENSE-APACHE", &[], &[]),
    ("LICENSE-MIT", &[], &[]),
    ("README.md", &[], &[]),
    ("deny.toml", &[], &[]),
    (
        "shuyi-crew.ron",
        &[("shuyi-crew", "install_story")],
        &["xtask"],
    ),
];

/// The tests that read this repository's own skills.
const SKILL_READERS: &[(&str, &str)] =
    &[("shuyi-crew", "conduct"), ("shuyi-crew", "install_story")];

/// The tests that check an answer against a schema of `docs/schemas/`.
const SCHEMA_READERS: &[(&str, &str)] = &[
    ("shuyi-crew", "announce"),
    ("shuyi-crew", "plan"),
    ("shuyi-crew", "refused"),
    ("shuyi-crew", "schemas"),
];

/// The tests that read Shuyi Studio's files.
const STUDIO_READERS: &[(&str, &str)] = &[
    ("shuyi-crew", "conduct"),
    ("shuyi-crew", "handoff"),
    ("shuyi-crew", "hook"),
    ("shuyi-crew", "install_story"),
    ("shuyi-crew", "wake"),
];

/// `xtask`'s tests that read this repository's own tickets, docs, skills,
/// workflows and settings (`xtask/tests/touched.rs` keeps the list whole).
pub const READERS: &[&str] = &[
    "ci_profile",
    "copies",
    "published",
    "reserve_git",
    "sessions",
    "skills",
    "taken",
    "tickets",
    "touched",
    "workflows",
];

/// Whether a change of `path` can reach every test: the dependencies, the
/// toolchain, and how cargo and nextest run.
fn reaches_all(path: &str) -> bool {
    matches!(path, "Cargo.lock" | "rust-toolchain.toml")
        || path.rsplit('/').next() == Some("Cargo.toml")
        || path.starts_with(".config/")
        || path.starts_with(".cargo/")
}

/// The tests to run, each path with why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// The whole suite: the path that asks for it, and why.
    Everything {
        /// The first path that reaches every test.
        path: String,
        /// Why it does.
        why: &'static str,
    },
    /// The tests the change touches; none when nothing changed.
    Some {
        /// The packages whose unit tests run.
        units: BTreeSet<String>,
        /// The integration tests that run, by package.
        tests: BTreeMap<String, BTreeSet<String>>,
        /// Each changed path, with what it chose.
        why: Vec<(String, String)>,
    },
}

/// Which tests a change of `paths` (from the root, with `/`) runs, in a
/// workspace of `packages`. A deleted file's path counts as any other; a
/// deleted test is no longer among its package's, so its unit tests run.
#[must_use]
pub fn choose(paths: &[String], packages: &[Package]) -> Choice {
    let everything = |path: &str, why| Choice::Everything {
        path: path.to_owned(),
        why,
    };
    if let Some(path) = paths.iter().find(|p| reaches_all(p)) {
        return everything(path, "it can reach every test");
    }
    let mut units = BTreeSet::new();
    let mut tests: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut why = Vec::new();
    for path in paths {
        let inside = packages.iter().find_map(|p| {
            path.strip_prefix(p.dir.as_str())?
                .strip_prefix('/')
                .map(|rest| (p, rest))
        });
        let said = if let Some((package, rest)) = inside {
            let name = package.name();
            units.insert(name.to_owned());
            let (chosen, note) = beside(package, rest);
            let said = format!("{name}'s unit tests{note}");
            if !chosen.is_empty() {
                tests.entry(name.to_owned()).or_default().extend(chosen);
            }
            said
        } else {
            let Some((_, others, own)) = OUTSIDE.iter().find(|(known, _, _)| {
                *known == path || (known.ends_with('/') && path.starts_with(known))
            }) else {
                return everything(path, "no rule here knows it");
            };
            units.extend(own.iter().map(|package| (*package).to_owned()));
            let readers = READERS.iter().map(|test| ("xtask", *test));
            for (package, test) in readers.chain(others.iter().copied()) {
                tests
                    .entry(package.to_owned())
                    .or_default()
                    .insert(test.to_owned());
            }
            let named: Vec<String> = ["xtask's tests that read the repository".to_owned()]
                .into_iter()
                .chain(
                    others
                        .iter()
                        .map(|(package, test)| format!("{package}'s tests/{test}.rs")),
                )
                .chain(own.iter().map(|package| format!("{package}'s unit tests")))
                .collect();
            named.join(", ")
        };
        why.push((path.clone(), said));
    }
    Choice::Some { units, tests, why }
}

/// The integration tests of `package` that a change of its file `rest`
/// runs beside its unit tests, and the words for them.
fn beside(package: &Package, rest: &str) -> (Vec<String>, String) {
    if let Some(test) = rest
        .strip_prefix("tests/")
        .and_then(|t| t.strip_suffix(".rs"))
        .filter(|t| !t.contains('/'))
    {
        return if package.tests.iter().any(|t| t == test) {
            (vec![test.to_owned()], format!(" and tests/{test}.rs"))
        } else {
            (Vec::new(), " (the test is gone)".to_owned())
        };
    }
    let module = rest.strip_prefix("src/").and_then(|source| {
        source
            .split_once('/')
            .map(|(folder, _)| folder)
            .or_else(|| source.strip_suffix(".rs"))
    });
    let Some(module) = module else {
        return (
            package.tests.clone(),
            " and its every other test: no rule here knows the file".to_owned(),
        );
    };
    let named: Vec<String> = package
        .tests
        .iter()
        .filter(|t| t.starts_with(module))
        .cloned()
        .collect();
    let note = if named.is_empty() {
        format!("; it has no tests/{module}*.rs")
    } else {
        format!(" and tests/{}.rs", named.join(".rs, tests/"))
    };
    (named, note)
}

impl Choice {
    /// The words after `cargo` that run the choice; `None` when it chose no
    /// test. The workspace is always built as a whole, so its dependencies
    /// keep the features the other checks built them with; the targets
    /// named spare the build of the test programs that don't run.
    #[must_use]
    pub fn nextest_args(&self) -> Option<Vec<String>> {
        let mut args = ["nextest", "run", "--workspace"]
            .map(str::to_owned)
            .to_vec();
        let Self::Some { units, tests, .. } = self else {
            return Some(args);
        };
        if units.is_empty() && tests.is_empty() {
            return None;
        }
        let mut filter = Vec::new();
        if !units.is_empty() {
            args.extend(["--lib", "--bins"].map(str::to_owned));
        }
        for package in units {
            filter.push(format!("(package(={package}) & (kind(lib) | kind(bin)))"));
        }
        for (package, tests) in tests {
            for test in tests {
                args.extend(["--test".to_owned(), test.clone()]);
                filter.push(format!("binary_id(={package}::{test})"));
            }
        }
        args.extend(["-E".to_owned(), filter.join(" | ")]);
        Some(args)
    }

    /// What was chosen and why, for the session, one line each.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        match self {
            Self::Everything { path, why } => {
                vec![format!("test-touched: every test, for {path}: {why}")]
            }
            Self::Some { why, .. } if why.is_empty() => {
                vec!["test-touched: nothing changed, so no test runs".to_owned()]
            }
            Self::Some { why, .. } => why
                .iter()
                .map(|(path, said)| format!("test-touched: {path}: {said}"))
                .chain(["test-touched: CI runs the rest on the pull request".to_owned()])
                .collect(),
        }
    }
}

/// The workspace's packages under `root`: `crates/*` and `xtask`.
///
/// # Errors
///
/// When a folder can't be read.
pub fn packages(root: &Path) -> Result<Vec<Package>, String> {
    let mut dirs: Vec<String> = names(&root.join("crates"))?
        .into_iter()
        .map(|name| format!("crates/{name}"))
        .collect();
    dirs.push("xtask".to_owned());
    dirs.retain(|dir| root.join(dir).join("Cargo.toml").is_file());
    dirs.into_iter()
        .map(|dir| {
            let folder = root.join(&dir).join("tests");
            let files = if folder.is_dir() {
                names(&folder)?
            } else {
                Vec::new()
            };
            let tests = files
                .iter()
                .filter_map(|f| {
                    f.strip_suffix(".rs")
                        .or_else(|| folder.join(f).join("main.rs").is_file().then_some(f))
                })
                .map(str::to_owned)
                .collect();
            Ok(Package { dir, tests })
        })
        .collect()
}

/// The names in the folder `dir`, sorted.
fn names(dir: &Path) -> Result<Vec<String>, String> {
    let failed = |e: std::io::Error| format!("{} can't be read: {e}", dir.display());
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(failed)? {
        names.push(
            entry
                .map_err(failed)?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    names.sort();
    Ok(names)
}

/// The paths changed in the worktree at `root` since its merge base with
/// `base`: committed, uncommitted and untracked. A rename is both its
/// paths, and a commit counts even where the worktree undoes it, as a push
/// takes the commit.
///
/// # Errors
///
/// When git can't answer, as for a `base` it doesn't know.
pub fn changed(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let from = git(root, &["merge-base", "HEAD", base])?;
    let mut paths = BTreeSet::new();
    for args in [
        &["diff", "--name-only", "--no-renames", "-z", from.trim()][..],
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            from.trim(),
            "HEAD",
        ][..],
        &["ls-files", "--others", "--exclude-standard", "-z"][..],
    ] {
        let out = git(root, args)?;
        paths.extend(out.split('\0').filter(|p| !p.is_empty()).map(str::to_owned));
    }
    Ok(paths.into_iter().collect())
}

/// What git prints for `args` in `root`.
pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git didn't run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
