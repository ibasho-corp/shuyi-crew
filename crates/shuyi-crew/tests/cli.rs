//! The program answers `--help` and `--version`, and refuses the rest.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

#[test]
fn help_exits_zero_and_names_the_program() {
    let out = run(&["--help"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("shuyi-crew: "));
}

#[test]
fn version_prints_the_crates_version() {
    let out = run(&["--version"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("shuyi-crew {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn an_unknown_argument_exits_two() {
    let out = run(&["plan"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}
