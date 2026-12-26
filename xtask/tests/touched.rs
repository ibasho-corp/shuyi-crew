//! `cargo xtask test-touched` chooses the tests a change touches, and
//! never none for a change it doesn't know (ticket 0231); CI still runs
//! them all, on three systems.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::touched::{Choice, Package, READERS, changed, choose, packages};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// This repository's packages.
fn ours() -> Vec<Package> {
    packages(&root()).unwrap_or_else(|e| panic!("{e}"))
}

fn chosen(paths: &[&str]) -> Choice {
    let paths: Vec<String> = paths.iter().map(|p| (*p).to_owned()).collect();
    choose(&paths, &ours())
}

/// The packages whose unit tests run, and the integration tests, each
/// `package::test`.
fn names(choice: &Choice) -> (Vec<String>, Vec<String>) {
    let Choice::Some { units, tests, .. } = choice else {
        panic!("every test: {choice:?}");
    };
    let tests = tests
        .iter()
        .flat_map(|(p, tests)| tests.iter().map(move |t| format!("{p}::{t}")))
        .collect();
    (units.iter().cloned().collect(), tests)
}

fn every_test_of(package: &str) -> Vec<String> {
    let all: Vec<String> = ours()
        .iter()
        .filter(|p| p.name() == package)
        .flat_map(|p| p.tests.iter().map(|t| format!("{package}::{t}")))
        .collect();
    assert!(all.len() > 2, "{package}: {all:?}");
    all
}

#[test]
fn a_source_file_runs_its_packages_unit_tests_and_the_tests_of_its_name() {
    let choice = chosen(&["crates/shuyi-crew/src/land.rs"]);
    let (units, tests) = names(&choice);
    assert_eq!(units, ["shuyi-crew"]);
    assert_eq!(tests, ["shuyi-crew::land", "shuyi-crew::landed"]);
    let args = choice.nextest_args().unwrap_or_default();
    assert_eq!(
        args,
        [
            "nextest",
            "run",
            "--workspace",
            "--lib",
            "--bins",
            "--test",
            "land",
            "--test",
            "landed",
            "-E",
            "(package(=shuyi-crew) & (kind(lib) | kind(bin))) | binary_id(=shuyi-crew::land) \
             | binary_id(=shuyi-crew::landed)",
        ]
    );
    let lines = choice.lines().join("\n");
    assert!(lines.contains("tests/land.rs"), "{lines}");
    assert!(lines.contains("CI runs the rest"), "{lines}");
}

#[test]
fn a_modules_folder_counts_as_the_module() {
    let (units, tests) = names(&chosen(&["xtask/src/tickets/wait.rs"]));
    assert_eq!(units, ["xtask"]);
    assert_eq!(tests, ["xtask::tickets", "xtask::tickets_plan"]);
}

#[test]
fn a_changed_test_runs_itself() {
    let (units, tests) = names(&chosen(&["crates/shuyi-crew/tests/watch.rs"]));
    assert_eq!(units, ["shuyi-crew"]);
    assert_eq!(tests, ["shuyi-crew::watch"]);
}

#[test]
fn what_can_reach_every_test_runs_every_test() {
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "crates/shuyi-crew/Cargo.toml",
        "rust-toolchain.toml",
        ".config/nextest.toml",
        ".cargo/config.toml",
        "a-folder-nobody-named/x.rs",
    ] {
        let choice = chosen(&["AGENTS.md", path]);
        assert!(
            matches!(&choice, Choice::Everything { path: p, .. } if p == path),
            "{path}: {choice:?}"
        );
        assert_eq!(
            choice.nextest_args().unwrap_or_default(),
            ["nextest", "run", "--workspace"]
        );
    }
}

#[test]
fn an_unknown_file_of_a_package_runs_its_every_test() {
    for path in [
        "crates/shuyi-crew/harnesses.ron",
        "crates/shuyi-crew/schemas/step.v1.json",
        "crates/shuyi-crew/src/announce_step.md",
        "crates/shuyi-crew/tests/golden/context-0001.txt",
        "crates/shuyi-crew/a-new-kind-of-file",
    ] {
        let (units, tests) = names(&chosen(&[path]));
        assert_eq!(units, ["shuyi-crew"], "{path}");
        assert_eq!(tests, every_test_of("shuyi-crew"), "{path}");
    }
}

#[test]
fn a_deleted_file_runs_what_is_left() {
    // A deleted test: git names it, the folder no longer has it.
    let choice = chosen(&["crates/shuyi-crew/tests/a_test_long_gone.rs"]);
    let (units, tests) = names(&choice);
    assert_eq!(units, ["shuyi-crew"]);
    assert_eq!(tests, Vec::<String>::new());
    let args = choice.nextest_args().unwrap_or_default().join(" ");
    assert!(!args.contains("a_test_long_gone"), "{args}");
    // A deleted source file: the test of its name still runs.
    let packages = [Package {
        dir: "crates/a".to_owned(),
        tests: vec!["gone".to_owned(), "other".to_owned()],
    }];
    let (units, tests) = names(&choose(&["crates/a/src/gone.rs".to_owned()], &packages));
    assert_eq!((units, tests), (vec!["a".into()], vec!["a::gone".into()]));
}

#[test]
fn tickets_and_docs_run_only_xtasks_tests_that_read_them() {
    let choice = chosen(&["tickets/open/0001-x.md", "docs/land.md", "AGENTS.md"]);
    let (units, tests) = names(&choice);
    assert_eq!(units, Vec::<String>::new());
    let readers: Vec<String> = READERS.iter().map(|t| format!("xtask::{t}")).collect();
    assert_eq!(tests, readers);
    let args = choice.nextest_args().unwrap_or_default();
    assert!(!args.contains(&"--lib".to_owned()), "{args:?}");
}

/// A skill, a schema and a profile run the tests of the other packages that
/// read them, their unit tests too.
#[test]
fn a_file_another_package_reads_runs_that_packages_readers() {
    let (units, tests) = names(&chosen(&[".claude/skills/write-ticket/SKILL.md"]));
    assert_eq!(units, Vec::<String>::new());
    for test in ["shuyi-crew::conduct", "shuyi-crew::install_story"] {
        assert!(tests.contains(&test.to_owned()), "{test}: {tests:?}");
    }
    let (units, tests) = names(&chosen(&["docs/schemas/plan.v1.json"]));
    assert_eq!(units, ["shuyi-crew"]);
    assert!(tests.contains(&"shuyi-crew::plan".to_owned()), "{tests:?}");
    let (units, _) = names(&chosen(&["docs/profiles/shuyi-engine.ron"]));
    assert_eq!(units, ["shuyi-crew"]);
}

/// `tests/<name>/main.rs` is a test too, as cargo has it.
#[test]
fn a_test_in_a_folder_of_its_own_is_among_its_packages() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("touched-packages");
    let _ = fs::remove_dir_all(&root);
    for file in [
        "xtask/Cargo.toml",
        "crates/a/Cargo.toml",
        "crates/a/tests/one.rs",
        "crates/a/tests/two/main.rs",
        "crates/a/tests/golden/x.txt",
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap_or(&root)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, "").unwrap_or_else(|e| panic!("{e}"));
    }
    let found = packages(&root).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found[0].tests, ["one", "two"]);
    let choice = choose(&["crates/a/tests/two/main.rs".to_owned()], &found);
    assert_eq!(names(&choice).1, ["a::one", "a::two"]);
}

#[test]
fn no_change_runs_no_test() {
    let choice = chosen(&[]);
    assert_eq!(choice.nextest_args(), None);
    assert!(choice.lines()[0].contains("nothing changed"));
}

/// Every tracked file is known: one that isn't runs the whole suite, so a
/// new folder at the root gets a rule on purpose. And each test a rule
/// names exists, or cargo would refuse the run.
#[test]
fn every_tracked_file_is_known_and_every_chosen_test_exists() {
    let packages = ours();
    let every: Vec<String> = packages
        .iter()
        .flat_map(|p| p.tests.iter().map(|t| format!("{}::{t}", p.name())))
        .collect();
    let out = git(&root(), &["ls-files", "-z"]);
    for path in out.split('\0').filter(|p| !p.is_empty()) {
        match choose(&[path.to_owned()], &packages) {
            Choice::Everything { why, .. } => {
                assert_eq!(why, "it can reach every test", "{path}");
            }
            choice @ Choice::Some { .. } => {
                assert!(choice.nextest_args().is_some(), "{path} runs no test");
                for test in names(&choice).1 {
                    assert!(every.contains(&test), "{path} chooses {test}, no test");
                }
            }
        }
    }
}

/// The choice names a package by its folder.
#[test]
fn each_package_is_named_as_its_folder() {
    let packages = ours();
    assert_eq!(packages.len(), 3, "{packages:?}");
    for package in packages {
        let path = root().join(&package.dir).join("Cargo.toml");
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        let line = format!("name = \"{}\"", package.name());
        assert!(text.lines().any(|l| l == line), "{}", path.display());
    }
}

/// A test of xtask that reads a file above its own folder is one of
/// [`READERS`], so a change of tickets and docs alone runs it.
#[test]
fn xtasks_tests_that_read_the_repository_are_all_named() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let above = [concat!("join(\"", ".."), concat!(".pare", "nt()")];
    for package in ours().iter().filter(|p| p.name() == "xtask") {
        for test in &package.tests {
            let text = fs::read_to_string(tests.join(format!("{test}.rs")))
                .unwrap_or_else(|e| panic!("{test}: {e}"));
            // Reading above starts from this package's own folder.
            let squashed: String = text.split_whitespace().collect();
            let reads = squashed.split("CARGO_MANIFEST_DIR\")").skip(1).any(|rest| {
                let start: String = rest.chars().take(20).collect();
                above.iter().any(|a| start.contains(a))
            });
            assert!(
                !reads || READERS.contains(&test.as_str()),
                "tests/{test}.rs reads this repository's files: name it in READERS \
                 (xtask/src/touched.rs)"
            );
        }
    }
}

/// The string literals of `text`, one line each.
fn literals(text: &str) -> Vec<&str> {
    text.lines()
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        .collect()
}

/// The files and folders of the repository outside its packages that a
/// Rust source reads by name: each literal that climbs out of its package
/// (`"../../docs/x"`), and, where it names the root itself (`"../.."`),
/// each literal that is a path there.
fn reads(text: &str, packages: &[Package]) -> Vec<String> {
    let literals = literals(text);
    // `.join("../..")` with a further `.join` names one path under the root.
    let squashed: String = text.split_whitespace().collect();
    let whole = squashed
        .split("join(\"../..\")")
        .skip(1)
        .any(|rest| !rest.starts_with(".join("));
    let mut found = Vec::new();
    for literal in literals {
        let path = literal.trim_start_matches("../");
        if (path.len() == literal.len() && !whole)
            || !path.starts_with(|c: char| c == '.' || c.is_ascii_alphanumeric())
            || path.trim_matches('.').is_empty()
        {
            continue;
        }
        let at = root().join(path);
        if packages.iter().any(|p| path.starts_with(&p.dir)) || !at.exists() {
            continue;
        }
        found.push(if at.is_dir() {
            format!("{}/any", path.trim_end_matches('/'))
        } else {
            path.to_owned()
        });
    }
    found
}

/// Every Rust file under `dir`.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found
}

/// A test that names a file outside its package runs when that file
/// changes: a reader the table lacks fails here, not in silence. Tickets
/// and prose alone run only `xtask`'s tests, on purpose (ticket 0231).
#[test]
fn each_reader_of_a_file_outside_its_package_is_chosen_for_it() {
    let packages = ours();
    let prose = |path: &str| {
        path.starts_with("tickets/")
            || (Path::new(path).extension().is_some_and(|e| e == "md") && !path.contains('/'))
            || (path.starts_with("docs/")
                && !path.starts_with("docs/schemas/")
                && !path.starts_with("docs/profiles/"))
    };
    let mut seen = 0;
    let mut missed = Vec::new();
    for package in &packages {
        let dir = root().join(&package.dir);
        let in_src = sources(&dir.join("src")).into_iter().map(|f| (f, None));
        let in_tests = package
            .tests
            .iter()
            .map(|t| (dir.join(format!("tests/{t}.rs")), Some(t)));
        for (file, test) in in_src.chain(in_tests) {
            let source = fs::read_to_string(&file).unwrap_or_default();
            for path in reads(&source, &packages) {
                if package.name() != "xtask" && prose(&path) {
                    continue;
                }
                seen += 1;
                let runs = match (choose(std::slice::from_ref(&path), &packages), test) {
                    (Choice::Everything { .. }, _) => true,
                    (Choice::Some { tests, .. }, Some(test)) => tests
                        .get(package.name())
                        .is_some_and(|tests| tests.contains(test)),
                    (Choice::Some { units, .. }, None) => units.contains(package.name()),
                };
                if !runs {
                    missed.push(format!("{} reads {path}", file.display()));
                }
            }
        }
    }
    assert!(seen > 15, "only {seen} readers found");
    assert!(
        missed.is_empty(),
        "a change of the file doesn't run its reader: name it in OUTSIDE \
         (xtask/src/touched.rs)\n{}",
        missed.join("\n")
    );
}

/// What a session no longer runs, CI does: the whole suite, on Windows,
/// Linux and macOS.
#[test]
fn ci_runs_the_whole_suite_on_three_systems() {
    let text = fs::read_to_string(root().join(".github/workflows/ci.yml"))
        .unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let run = lines
        .iter()
        .position(|l| *l == "run: cargo nextest run --workspace --locked --profile ci")
        .unwrap_or_else(|| panic!("ci.yml no longer runs the whole suite (ticket 0231)"));
    let systems = lines[..run].iter().rev().find(|l| l.starts_with("os: "));
    assert_eq!(
        systems,
        Some(&"os: [windows-latest, ubuntu-latest, macos-latest]")
    );
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Commits, edits and new files count, a rename as both its paths, and
/// what `main` did since the branch left it doesn't.
#[test]
fn the_change_is_everything_since_the_merge_base() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("touched-changed");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let write = |name: &str, text: &str| {
        fs::write(dir.join(name), text).unwrap_or_else(|e| panic!("{e}"));
    };
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    for name in ["kept", "edited", "deleted", "old-name"] {
        write(name, &format!("{name}\n"));
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "base"]);
    git(&dir, &["switch", "--quiet", "-c", "work"]);
    git(&dir, &["mv", "old-name", "new-name"]);
    git(&dir, &["rm", "--quiet", "deleted"]);
    write("undone", "x\n");
    git(&dir, &["add", "undone"]);
    git(&dir, &["commit", "--quiet", "-m", "work"]);
    git(&dir, &["switch", "--quiet", "main"]);
    write("mains-own", "x\n");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "main moves on"]);
    git(&dir, &["switch", "--quiet", "work"]);
    write("edited", "again\n");
    write("untracked", "x\n");
    // Committed, then gone from the worktree: the push still takes it.
    fs::remove_file(dir.join("undone")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        changed(&dir, "main"),
        Ok([
            "deleted",
            "edited",
            "new-name",
            "old-name",
            "undone",
            "untracked"
        ]
        .map(str::to_owned)
        .to_vec())
    );
    assert!(changed(&dir, "no-such-base").is_err());
}
