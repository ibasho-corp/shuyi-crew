//! `shuyi-crew studio install`: the one line that installs Shuyi Studio in
//! each harness found on `PATH` (ticket 0044). It runs nothing: it looks
//! for each harness's program in `PATH`'s folders, and prints the line
//! for the user to run.

use std::process::ExitCode;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew studio install [--harness <name>]
                                  print the one line that installs Shuyi
                                  Studio, per harness found on PATH (or
                                  <name>'s: claude-code, codex, grok-build);
                                  it runs nothing
";

/// Each harness: its name, its program, and its install line (each
/// harness's docs, 2026-12-17; `grok`'s re-read 2026-12-20, whose CLI
/// reference lists no `--trust` for `plugin install`: a plugin's hooks run
/// once it is enabled, and `/hooks-trust` is for a project's own hooks).
pub const LINES: [(&str, &str, &str); 3] = [
    (
        "claude-code",
        "claude",
        "claude plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew",
    ),
    (
        "codex",
        "codex",
        "codex plugin marketplace add ibasho-corp/shuyi-crew && codex plugin add shuyi-studio@shuyi-crew",
    ),
    (
        "grok-build",
        "grok",
        "grok plugin marketplace add ibasho-corp/shuyi-crew && grok plugin install shuyi-studio",
    ),
];

/// `words` as `studio`'s arguments, the harness asked for if any: `None`
/// when they are another subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Option<String>, String>> {
    Some(match words {
        ["studio", "install"] => Ok(None),
        ["studio", "install", "--harness", name] => {
            if LINES.iter().any(|(h, ..)| h == name) {
                Ok(Some((*name).to_owned()))
            } else {
                Err(format!(
                    "`--harness` takes claude-code, codex or grok-build, not `{name}`"
                ))
            }
        }
        ["studio", ..] => Err("`studio` takes `install [--harness <name>]`".to_owned()),
        _ => return None,
    })
}

/// Prints the install line of `only`, or of each harness on `PATH`.
pub fn run(only: Option<&str>) -> ExitCode {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let lines = lines(only, |program| on_path(&path, program));
    if lines.is_empty() {
        eprintln!(
            "shuyi-crew: no harness found on PATH (claude, codex, grok): \
             `studio install --harness <name>` prints its line anyway"
        );
    }
    for line in lines {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

/// The lines to print: `only`'s, or each whose program `found` says is
/// there.
pub fn lines(only: Option<&str>, found: impl Fn(&str) -> bool) -> Vec<&'static str> {
    LINES
        .iter()
        .filter(|(name, program, _)| only.map_or_else(|| found(program), |o| o == *name))
        .map(|(.., line)| *line)
        .collect()
}

/// Whether `program` is in one of `path`'s folders (with `PATHEXT`'s
/// endings on Windows), found by looking, never by running it.
fn on_path(path: &std::ffi::OsStr, program: &str) -> bool {
    let endings: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_owned)
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(path).any(|dir| {
        endings
            .iter()
            .any(|e| dir.join(format!("{program}{e}")).is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_per_harness_found_and_the_one_asked_for_anyway() {
        assert_eq!(lines(None, |p| p == "codex"), [LINES[1].2]);
        assert_eq!(lines(None, |_| true).len(), 3);
        assert_eq!(lines(None, |_| false), Vec::<&str>::new());
        assert_eq!(lines(Some("grok-build"), |_| false), [LINES[2].2]);
        assert!(matches!(
            parse(&["studio", "install", "--harness", "x"]),
            Some(Err(_))
        ));
        assert!(matches!(parse(&["studio", "install"]), Some(Ok(None))));
    }

    #[test]
    fn a_program_is_found_by_looking_in_the_path() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-studio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let name = if cfg!(windows) { "codex.exe" } else { "codex" };
        std::fs::write(dir.join(name), "").unwrap_or_else(|e| panic!("{e}"));
        let path = std::env::join_paths([&dir]).unwrap_or_else(|e| panic!("{e}"));
        assert!(on_path(&path, "codex"));
        assert!(!on_path(&path, "claude"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
