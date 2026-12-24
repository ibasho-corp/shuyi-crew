//! No published page names Nick's game (ticket 0221): his decision of
//! 2026-12-24. A published page is any tracked file but the tickets,
//! which are history, and test code and its fixtures; a crate's sources
//! count, as their doc comments are pages too.

use std::fs;
use std::path::Path;
use std::process::Command;

/// The game's name, as [`words`] writes it.
const GAME: &str = "visions of shuyi";

/// `text`'s words in lower case, one space apart, so that a line break, a
/// comment's marker or a repository name's hyphens never hide the name.
fn words(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn is_published(path: &str) -> bool {
    !path.starts_with("tickets/")
        && !path.starts_with("xtask/")
        && !path
            .split('/')
            .any(|part| matches!(part, "tests" | "tests.rs"))
}

#[test]
fn no_published_page_names_the_game() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(&root)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git ls-files: {out:?}");
    let files = String::from_utf8_lossy(&out.stdout);
    let pages: Vec<&str> = files
        .split('\0')
        .filter(|p| !p.is_empty() && is_published(p))
        .collect();
    assert!(pages.contains(&"README.md"), "README.md isn't read");
    let naming: Vec<&str> = pages
        .into_iter()
        .filter(|page| {
            let text = fs::read(root.join(page)).unwrap_or_else(|e| panic!("{page}: {e}"));
            words(&String::from_utf8_lossy(&text)).contains(GAME)
        })
        .collect();
    assert!(
        naming.is_empty(),
        "{naming:?} name Nick's game; say \"a game\" (ticket 0221)"
    );
}

#[test]
fn the_name_is_found_however_it_is_written() {
    for text in [
        "the game Visions of Shuyi stays",
        "makes Visions\n//! of Shuyi, for",
        "`ibasho-corp/visions-of-shuyi`",
    ] {
        assert!(words(text).contains(GAME), "{text}");
    }
    assert!(!words("Shuyi Crew and Shuyi Studio").contains(GAME));
}

#[test]
fn tickets_and_test_code_are_not_published_pages() {
    for path in ["README.md", "docs/ids.md", "crates/shuyi-crew/src/ids.rs"] {
        assert!(is_published(path), "{path}");
    }
    for path in [
        "tickets/done/0001-x.md",
        "xtask/tests/published.rs",
        "crates/shuyi-crew/src/announce/tests.rs",
        "crates/shuyi-crew/tests/ids.rs",
    ] {
        assert!(!is_published(path), "{path}");
    }
}
