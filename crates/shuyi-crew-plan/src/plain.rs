//! What a user reads (ticket 0045): a string Shuyi Studio's pane draws
//! holds no item id, no branch, no file path and no hold code.
//!
//! The pane's words are the conductor's (a course's title, a group's name,
//! a line for a group or an item) and the project's (an item's title).
//! [`check`] is the one rule they all pass: `groups` and `course` refuse a
//! string it refuses, naming it, and the pane's snapshot drops a title it
//! refuses. A user reads the conductor's words or nothing.
//!
//! It is a rule of tokens, deterministic and without a dictionary:
//!
//! - **an item id**: one of the store's ids ([`Known::ids`]) that holds a
//!   digit or a `#`; four digits in a row (`0045`, `2100`); `<word>#<n>`
//!   (`engine#3701`); or an event or read id (`E12`, `R3`);
//! - **a branch**: one of the store's run branches ([`Known::branches`])
//!   that holds a digit or one of `-/_.` (a one-word branch reads as a
//!   word); `refs/…` or `origin/…`;
//! - **a path**: a word with a `\`, or a `/` but for `word/word` of
//!   letters ("and/or"); a word ending in a file's extension
//!   ([`EXTENSIONS`]); a dot-file (`.github`);
//! - **a hold code**: a code with a `-` (`no-footprint`, `hands-off`,
//!   `off-course`) anywhere; a one-word code (`blocked`, `cap`, …) where it
//!   reads as a code: the whole string, in backticks or brackets, before a
//!   `:`, or after `code:`/`code=`; and the planner's own line, `<item>
//!   waits: …`. "after your question" passes; "`question`" doesn't.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::model::Code;
use crate::status::code_word;

/// Every hold code, in the order `Code` declares them.
pub const CODES: [Code; 16] = [
    Code::Blocked,
    Code::Exclusive,
    Code::Lift,
    Code::Score,
    Code::Cap,
    Code::Question,
    Code::Discovered,
    Code::Cycle,
    Code::Problem,
    Code::NoFootprint,
    Code::Human,
    Code::HandsOff,
    Code::Parked,
    Code::Failed,
    Code::OffCourse,
    Code::FollowUpDepth,
];

/// The code whose word (`plan --json`'s) is `word`.
pub fn code_of(word: &str) -> Option<Code> {
    CODES.iter().copied().find(|c| code_word(*c) == word)
}

/// A file's extensions a word ending in reads as a path.
pub const EXTENSIONS: [&str; 34] = [
    "rs", "md", "ron", "json", "jsonl", "toml", "yml", "yaml", "txt", "lock", "png", "jpg", "jpeg",
    "gif", "svg", "wav", "ogg", "mp3", "mp4", "glb", "gltf", "wgsl", "html", "css", "js", "ts",
    "py", "sh", "ps1", "cfg", "ini", "csv", "log", "patch",
];

/// What the store knows by name: the ids and the run branches a string is
/// checked against, beside the patterns.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known<'a> {
    /// The item ids.
    pub ids: &'a [String],
    /// The run branches.
    pub branches: &'a [String],
}

/// Why a string isn't plain: the token that isn't, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unplain {
    /// An item, event or read id.
    Id(String),
    /// A branch.
    Branch(String),
    /// A file path.
    Path(String),
    /// A hold code, or the planner's own line.
    Code(String),
}

impl Unplain {
    /// What it names, for a refusal: "the item id `0045`".
    pub fn what(&self) -> String {
        match self {
            Self::Id(t) => format!("the item id `{t}`"),
            Self::Branch(t) => format!("the branch `{t}`"),
            Self::Path(t) => format!("the file path `{t}`"),
            Self::Code(t) => format!("the hold code `{t}`"),
        }
    }
}

/// `Ok` when `text` holds no item id, branch, path or hold code, as the
/// module's rule reads them; else the first it finds.
pub fn check(text: &str, known: Known<'_>) -> Result<(), Unplain> {
    for b in known.branches.iter().filter(|b| marked(b, "-/_.")) {
        if bounded(text, b, |c| c.is_alphanumeric() || "-_/.".contains(c)) {
            return Err(Unplain::Branch(b.clone()));
        }
    }
    for id in known.ids.iter().filter(|i| marked(i, "#")) {
        if bounded(text, id, |c| c.is_alphanumeric() || "_#".contains(c)) {
            return Err(Unplain::Id(id.clone()));
        }
    }
    if let Some(at) = text.find("waits:") {
        let before = text[..at].chars().next_back();
        if before.is_none_or(char::is_whitespace) {
            return Err(Unplain::Code("waits:".to_owned()));
        }
    }
    let whole = trim(text.trim()).to_ascii_lowercase();
    if code_of(&whole).is_some() {
        return Err(Unplain::Code(whole));
    }
    let mut after_code = false;
    for raw in text.split_whitespace() {
        let word = trim(raw);
        if let Some(found) = branch(word)
            .or_else(|| path(word))
            .or_else(|| id(word))
            .or_else(|| code(raw, word, after_code))
        {
            return Err(found);
        }
        let lower = raw.to_ascii_lowercase();
        after_code = lower == "code:" || lower == "code=";
    }
    Ok(())
}

/// Whether `name` holds a digit or one of `marks`: one that can't read as
/// a plain word.
fn marked(name: &str, marks: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .any(|c| c.is_ascii_digit() || marks.contains(c))
}

/// Whether `needle` stands in `text` with no `part` character on either
/// side of it.
fn bounded(text: &str, needle: &str, part: impl Fn(char) -> bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    text.match_indices(needle).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + needle.len()..].chars().next();
        !before.is_some_and(&part) && !after.is_some_and(&part)
    })
}

/// `raw` without the quotes and brackets around it, nor the punctuation
/// after it.
fn trim(raw: &str) -> &str {
    raw.trim_start_matches(|c| "\"'`([{<\u{201c}\u{2018}".contains(c))
        .trim_end_matches(|c| "\"'`)]}>,;:!?.\u{201d}\u{2019}".contains(c))
}

fn branch(word: &str) -> Option<Unplain> {
    (word.starts_with("refs/") || word.starts_with("origin/"))
        .then(|| Unplain::Branch(word.to_owned()))
}

fn path(word: &str) -> Option<Unplain> {
    let found = || Some(Unplain::Path(word.to_owned()));
    if word.contains('\\') {
        return found();
    }
    if word.contains('/') && word.len() > 1 {
        let parts: Vec<&str> = word.split('/').collect();
        let words = parts.len() == 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(char::is_alphabetic));
        if !words {
            return found();
        }
    }
    if let Some((stem, ext)) = word.rsplit_once('.')
        && !stem.is_empty()
        && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
    {
        return found();
    }
    let mut chars = word.chars();
    if chars.next() == Some('.') && word.len() >= 3 && chars.all(char::is_alphanumeric) {
        return found();
    }
    None
}

fn id(word: &str) -> Option<Unplain> {
    let found = || Some(Unplain::Id(word.to_owned()));
    let mut run = 0;
    for c in word.chars() {
        run = if c.is_ascii_digit() { run + 1 } else { 0 };
        if run >= 4 {
            return found();
        }
    }
    if let Some((repo, n)) = word.split_once('#')
        && !repo.is_empty()
        && repo
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        && n.starts_with(|c: char| c.is_ascii_digit())
    {
        return found();
    }
    for part in word.split(|c: char| !c.is_alphanumeric()) {
        let mut chars = part.chars();
        if matches!(chars.next(), Some('E' | 'R'))
            && part.len() > 1
            && chars.all(|c| c.is_ascii_digit())
        {
            return found();
        }
    }
    None
}

fn code(raw: &str, word: &str, after_code: bool) -> Option<Unplain> {
    let lower = word.to_ascii_lowercase();
    let (lower, prefixed) = match lower
        .strip_prefix("code:")
        .or_else(|| lower.strip_prefix("code="))
    {
        Some(rest) => (rest.to_string(), true),
        None => (lower.clone(), false),
    };
    let c = code_of(&lower)?;
    let closed = raw.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    let wrapped = [('`', '`'), ('(', ')'), ('[', ']'), ('<', '>'), ('{', '}')]
        .iter()
        .any(|(a, b)| raw.starts_with(*a) && closed.ends_with(*b));
    let coded = lower.contains('-') || wrapped || raw.ends_with(':') || after_code || prefixed;
    coded.then(|| Unplain::Code(code_word(c).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn known() -> (Vec<String>, Vec<String>) {
        (
            vec!["0045".to_owned(), "fog-1".to_owned(), "intro".to_owned()],
            vec![
                "t0045-the-panes".to_owned(),
                "claude/sharp".to_owned(),
                "shadows".to_owned(),
            ],
        )
    }

    /// The golden table: each string, and what `check` finds in it.
    const TABLE: &[(&str, Option<&str>)] = &[
        // Plain words pass.
        ("after your answer", None),
        ("after lighting", None),
        ("2 shadow pieces", None),
        (
            "Shadows is waiting for lighting to finish the shared shader.",
            None,
        ),
        ("after your question", None),
        ("blocked by the lighting work", None),
        ("cap and gown", None),
        ("lighting and/or shadows", None),
        ("3D rendering", None),
        ("e.g. the sky", None),
        ("intro scene", None),
        ("shadows", None),
        // Ids.
        ("after 0045", Some("id")),
        ("fix 3732 first", Some("id")),
        ("see engine#3701", Some("id")),
        ("after fog-1 lands", Some("id")),
        ("journal E12 says so", Some("id")),
        ("read R3 again", Some("id")),
        ("t0099-other", Some("id")),
        // Branches.
        ("on t0045-the-panes now", Some("branch")),
        ("on claude/sharp", Some("branch")),
        ("refs/heads/x", Some("branch")),
        ("origin/main", Some("branch")),
        // Paths.
        ("edit src/main.rs", Some("path")),
        ("the shuyi-crew.ron file", Some("path")),
        ("in crates/shuyi-crew/src", Some("path")),
        ("C:\\work\\x", Some("path")),
        ("the .github folder", Some("path")),
        ("notes.MD", Some("path")),
        // Hold codes.
        ("blocked", Some("code")),
        ("  Cap. ", Some("code")),
        ("held: `cap`", Some("code")),
        ("(question)", Some("code")),
        ("[parked] for now", Some("code")),
        ("blocked: waiting", Some("code")),
        ("code: score", Some("code")),
        ("code=lift", Some("code")),
        ("it is hands-off now", Some("code")),
        ("no-footprint", Some("code")),
        ("off-course items", Some("code")),
        ("x waits: blocked by y", Some("code")),
    ];

    fn kind(u: &Unplain) -> &'static str {
        match u {
            Unplain::Id(_) => "id",
            Unplain::Branch(_) => "branch",
            Unplain::Path(_) => "path",
            Unplain::Code(_) => "code",
        }
    }

    #[test]
    fn each_string_checks_as_the_table_says() {
        let (ids, branches) = known();
        let known = Known {
            ids: &ids,
            branches: &branches,
        };
        let mut wrong = Vec::new();
        for (text, want) in TABLE {
            let got = check(text, known).err();
            if got.as_ref().map(kind) != *want {
                wrong.push(format!("{text:?}: want {want:?}, got {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_hold_code_is_refused_as_a_whole_string_and_in_backticks() {
        for c in CODES {
            let word = code_word(c);
            assert_eq!(code_of(word), Some(c));
            assert!(check(word, Known::default()).is_err(), "{word}");
            let ticked = format!("held by `{word}`");
            assert!(check(&ticked, Known::default()).is_err(), "{ticked}");
        }
    }

    /// `CODES` holds every code: a code added to `Code` fails to compile
    /// here until it is listed.
    #[test]
    fn codes_lists_every_code() {
        let index = |c: Code| match c {
            Code::Blocked => 0,
            Code::Exclusive => 1,
            Code::Lift => 2,
            Code::Score => 3,
            Code::Cap => 4,
            Code::Question => 5,
            Code::Discovered => 6,
            Code::Cycle => 7,
            Code::Problem => 8,
            Code::NoFootprint => 9,
            Code::Human => 10,
            Code::HandsOff => 11,
            Code::Parked => 12,
            Code::Failed => 13,
            Code::OffCourse => 14,
            Code::FollowUpDepth => 15,
        };
        for (i, c) in CODES.iter().enumerate() {
            assert_eq!(index(*c), i);
        }
    }

    #[test]
    fn a_refusal_names_the_token() {
        let e = check("after src/a.rs", Known::default()).err();
        assert_eq!(e, Some(Unplain::Path("src/a.rs".to_owned())));
        assert_eq!(
            e.map(|e| e.what()).as_deref(),
            Some("the file path `src/a.rs`")
        );
    }
}
