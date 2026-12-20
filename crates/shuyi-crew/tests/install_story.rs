//! One account of how Shuyi Studio and `shuyi-crew` are installed, updated
//! and run (ticket 0115, `AGENTS.md` rule 14). The pages, skills and code
//! that say it are read here: each install line of Studio is the one
//! `shuyi-crew studio install` prints, each auto-update pointer is the one
//! the mod's band draws, and none says an old way (`shuyi-crew` must be on
//! `PATH`, never a global install, `cargo xtask crew --run`, `claude plugin
//! update` as the way to update).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file that may say how Studio or `shuyi-crew` is installed,
/// updated or run: the docs, skills, READMEs and the code that prints or
/// draws it. History is left out: tickets, the changelog, decisions and
/// research say what was true when they were written.
fn sources() -> Vec<PathBuf> {
    let root = root();
    let mut found = Vec::new();
    for name in ["AGENTS.md", "README.md", "CLAUDE.md", "shuyi-crew.ron"] {
        found.push(root.join(name));
    }
    let walk = [
        ("docs", &["md"][..]),
        ("studio", &["md", "ts", "tsx", "json", "sh"][..]),
        (".claude/skills", &["md"][..]),
        ("crates/shuyi-crew/src", &["rs", "md"][..]),
        ("crates/shuyi-crew-plan/src", &["rs"][..]),
        ("xtask/src", &["rs"][..]),
    ];
    for (dir, extensions) in walk {
        collect(&root.join(dir), extensions, &mut found);
    }
    for name in [
        "crates/shuyi-crew/README.md",
        "crates/shuyi-crew-plan/README.md",
    ] {
        let path = root.join(name);
        if path.is_file() {
            found.push(path);
        }
    }
    found.retain(|p| {
        let text = p.to_string_lossy().replace('\\', "/");
        !text.contains("/docs/research/")
            && !text.ends_with("/docs/decisions.md")
            && !text.contains("/studio/tests/")
    });
    found
}

fn collect(dir: &Path, extensions: &[&str], found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, extensions, found);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| extensions.contains(&e))
        {
            found.push(path);
        }
    }
}

/// The ways no page may say any more, each with what to say instead.
const OLD_WAYS: [(&str, &str); 6] = [
    (
        "must be on `path`",
        "Studio installs shuyi-crew with one press in its band",
    ),
    (
        "must be on path",
        "Studio installs shuyi-crew with one press in its band",
    ),
    (
        "is it on path?",
        "the band offers the press that installs it",
    ),
    (
        "never a global install",
        "run plain `shuyi-crew`: `crew` hands it to the checkout's build",
    ),
    (
        "cargo xtask crew --run",
        "run plain `shuyi-crew`: `crew` hands it to the checkout's build",
    ),
    (
        "claude plugin update shuyi-studio",
        "the marketplace's auto-update updates the plugin",
    ),
];

/// What the account requires of one file's `text`: a line per problem.
/// `install` is Studio's install line for Claude Code, without its
/// `claude ` (`shuyi-crew studio install`); `where_` the auto-update
/// pointer the band draws.
fn problems(name: &str, text: &str, install: &str, where_: &str) -> Vec<String> {
    let mut found = Vec::new();
    // A line break may fall anywhere in prose: read the text as one line.
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = flat.to_lowercase();
    for (old, instead) in OLD_WAYS {
        if lower.contains(old) {
            found.push(format!("{name}: says `{old}`: {instead}"));
        }
    }
    // Claude Code's lines alone (`claude plugin install`, `/plugin
    // install`): Codex and Grok Build have their own.
    let mut from = 0;
    while let Some(at) = flat[from..].find("plugin install shuyi-studio") {
        let at = from + at;
        let before = &flat[..at];
        if before.ends_with("claude ") || before.ends_with('/') {
            let said = &flat[at..];
            if !said.starts_with(install) {
                let shown: String = said.chars().take(install.len() + 10).collect();
                found.push(format!(
                    "{name}: installs Studio as `{shown}`, not `{install}`"
                ));
            }
        }
        from = at + 1;
    }
    let mut rest = flat.as_str();
    while let Some(at) = rest.find("/plugin, Marketplaces") {
        // The band's own template, `${MARKETPLACE}` in it, is where the
        // pointer comes from.
        let said = &rest[at..];
        if !said.starts_with(where_) && !said.starts_with("/plugin, Marketplaces, ${") {
            found.push(format!(
                "{name}: points at auto-update otherwise than `{where_}`"
            ));
        }
        rest = &rest[at + 1..];
    }
    found
}

/// The install line `shuyi-crew studio install` prints for Claude Code,
/// without its `claude `.
fn install_line() -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["studio", "install", "--harness", "claude-code"])
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    line.strip_prefix("claude ")
        .unwrap_or_else(|| panic!("not a claude line: {line}"))
        .to_owned()
}

/// The auto-update pointer the band draws: `AUTO_UPDATE_WHERE` in the
/// mod's model, its `${MARKETPLACE}` filled in.
fn auto_update_where() -> String {
    let model =
        fs::read_to_string(root().join("studio/hooks/model.ts")).unwrap_or_else(|e| panic!("{e}"));
    let marketplace = model
        .split("export const MARKETPLACE = '")
        .nth(1)
        .and_then(|r| r.split('\'').next())
        .unwrap_or_else(|| panic!("no MARKETPLACE in model.ts"));
    let template = model
        .split("export const AUTO_UPDATE_WHERE = `")
        .nth(1)
        .and_then(|r| r.split('`').next())
        .unwrap_or_else(|| panic!("no AUTO_UPDATE_WHERE in model.ts"));
    template.replace("${MARKETPLACE}", marketplace)
}

#[test]
fn every_page_tells_one_story_of_installing_updating_and_running() {
    let install = install_line();
    let where_ = auto_update_where();
    assert!(
        where_.starts_with("/plugin, Marketplaces, shuyi-crew"),
        "{where_}"
    );
    let mut all = Vec::new();
    let files = sources();
    assert!(
        files.len() > 20,
        "the guard reads the docs and skills: {files:?}"
    );
    for path in files {
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let name = path
            .strip_prefix(root())
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        all.extend(problems(&name, &text, &install, &where_));
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
    // The pages that tell it say each part.
    for (page, says) in [
        ("studio/README.md", &install[..]),
        ("studio/README.md", &where_[..]),
        ("docs/studio-plugins.md", &install[..]),
        ("docs/studio-plugins.md", &where_[..]),
    ] {
        let text = fs::read_to_string(root().join(page)).unwrap_or_else(|e| panic!("{e}"));
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(says), "{page} doesn't say `{says}`");
    }
}

#[test]
fn the_guard_fails_each_old_way_and_a_stray_install_line() {
    let install = "plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew";
    let where_ = "/plugin, Marketplaces, shuyi-crew, Enable auto-update";
    let good = format!("Run `claude {install}`, then turn on {where_}.");
    assert_eq!(
        problems("good.md", &good, install, where_),
        Vec::<String>::new()
    );
    for planted in [
        "`shuyi-crew` must be on `PATH`: every hook is one call",
        "shuyi-crew must be\non PATH",
        "the checks are off (is it on PATH?)",
        "run as `cargo xtask crew --run <args>`",
        "its own build, never a global\ninstall",
        "and `claude plugin update shuyi-studio` updates it",
        "`claude plugin install shuyi-studio@shuyi-crew`",
        "`/plugin install shuyi-studio --marketplace someone/else`",
        "turn it on: /plugin, Marketplaces, another",
    ] {
        assert_eq!(
            problems("planted.md", planted, install, where_).len(),
            1,
            "{planted}"
        );
    }
}

/// The settings lines that offer Studio to every teammate (ticket 0116):
/// the page says them once, as `init studio` writes them, and they name
/// this repository's marketplace, its repository and the plugin as the
/// marketplace's manifest, the install line and the band do.
#[test]
fn the_teammate_settings_are_the_marketplace_s_and_the_page_says_them_once() {
    use shuyi_crew::claude_settings::{self, MARKETPLACE, PLUGIN, REPO};

    let written = claude_settings::merge(None)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_default();
    let page = fs::read_to_string(root().join("docs/studio-plugins.md"))
        .unwrap_or_else(|e| panic!("{e}"))
        .replace("\r\n", "\n");
    let blocks: Vec<&str> = page
        .split("```json\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .filter(|block| block.contains("extraKnownMarketplaces"))
        .collect();
    assert_eq!(
        blocks,
        [written.as_str()],
        "docs/studio-plugins.md says the lines once, as `init studio` writes them"
    );
    // No other page spells the lines out: they point at that one.
    for path in sources() {
        let name = path.to_string_lossy().replace('\\', "/");
        if name.ends_with("docs/studio-plugins.md") || name.ends_with("claude_settings.rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains("\"autoUpdate\": true"),
            "{name} spells out the teammate settings: point at docs/studio-plugins.md"
        );
    }

    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root().join(".claude-plugin/marketplace.json"))
            .unwrap_or_else(|e| panic!("{e}")),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(manifest["name"], MARKETPLACE);
    let plugins = manifest["plugins"].as_array().cloned().unwrap_or_default();
    assert!(plugins.iter().any(|p| p["name"] == PLUGIN), "{manifest}");
    assert_eq!(
        install_line(),
        format!("plugin install {PLUGIN} --marketplace {REPO}")
    );
    assert!(auto_update_where().starts_with(&format!("/plugin, Marketplaces, {MARKETPLACE},")));
}
