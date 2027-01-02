//! How big a pull request is (ticket 0273, `docs/pr-size.md`): the lines git
//! counts ([`Changed`]), counted by the `pr_size` section of the project's
//! `shuyi-crew.ron` and held to its limits.
//!
//! The numbers are git's own. Only the `Size:` line of the ticket a pull
//! request finishes is read, in a project with a `tickets` section, within
//! the limits Nick set (`docs/decisions.md`, 2026-12-30).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use shuyi_crew_plan::glob_matches;

use crate::changed::{Changed, File, all_but};
use crate::tickets::pull_request::{Base, Kind, finished};
use crate::tickets::{Rules, Ticket, lint, notes_line};

/// The `pr_size` section of `shuyi-crew.ron`. A list left out is empty, a
/// switch off, and a number none.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// Past this many counted lines, it warns.
    pub warn: Option<u64>,
    /// Past this many, [`Self::over_limit`] says what happens.
    pub limit: Option<u64>,
    /// What a pull request past the limit gets.
    pub over_limit: OverLimit,
    /// The files left out of the count, as globs.
    pub left_out: Vec<String>,
    /// Whether a file the attributes mark `linguist-generated` is left out.
    pub generated: bool,
    /// The files counted apart, as globs.
    pub apart: Vec<String>,
    /// Whether a moved block counts once.
    pub moved_once: bool,
    /// The branches with no limit, as globs.
    pub exempt: Vec<String>,
    /// The kinds the counted lines are shown by: each one's name and globs,
    /// as written. A file is of the first that names it.
    #[serde(deserialize_with = "as_written")]
    pub kinds: Vec<(String, Vec<String>)>,
}

/// `over_limit`.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub enum OverLimit {
    /// A warning.
    #[default]
    Warn,
    /// A failure with `--strict`, unless the ticket it finishes says why on
    /// its `Size:` line.
    NeedsReason,
}

/// A map's entries in the order they are written.
fn as_written<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<(String, Vec<String>)>, D::Error> {
    struct Entries;
    impl<'de> Visitor<'de> for Entries {
        type Value = Vec<(String, Vec<String>)>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of a kind's name to its globs")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries: Self::Value = Vec::new();
            while let Some((name, globs)) = map.next_entry::<String, Vec<String>>()? {
                if entries.iter().any(|(other, _)| *other == name) {
                    return Err(A::Error::custom(format!("`{name}` is given twice")));
                }
                entries.push((name, globs));
            }
            Ok(entries)
        }
    }
    from.deserialize_map(Entries)
}

/// The kind of a counted file that no kind of the project's names.
const OTHER: &str = "other";

/// How many of the largest files are shown.
const LARGEST: usize = 5;

impl Settings {
    /// What is wrong with the settings, `has_tickets` saying whether the
    /// project has a `tickets` section: the field, from `pr_size` on, and why.
    ///
    /// # Errors
    ///
    /// The first wrong field.
    pub fn check(&self, has_tickets: bool) -> Result<(), (String, String)> {
        let wrong = |field: &str, why: String| Err((format!("pr_size.{field}"), why));
        if let (Some(warn), Some(limit)) = (self.warn, self.limit)
            && limit < warn
        {
            return wrong("limit", format!("{limit} is below `warn`, {warn}"));
        }
        if self.over_limit == OverLimit::NeedsReason && !has_tickets {
            return wrong(
                "over_limit",
                "`NeedsReason` reads the `Size:` line of a ticket, and no ticket is read without \
                 a `tickets` section: add one, or take `Warn`"
                    .to_owned(),
            );
        }
        let lists = [
            ("left_out", &self.left_out),
            ("apart", &self.apart),
            ("exempt", &self.exempt),
        ];
        let kinds = self.kinds.iter().map(|(name, globs)| (name, globs));
        for (name, _) in kinds.clone() {
            if name.trim().is_empty() || name == OTHER {
                return wrong(
                    "kinds",
                    format!("{name:?} is no kind's name: `{OTHER}` is what no kind names"),
                );
            }
        }
        let lists = lists.map(|(field, globs)| (field.to_owned(), globs));
        let kinds = kinds.map(|(name, globs)| (format!("kinds.{name}"), globs));
        for (field, globs) in lists.into_iter().chain(kinds) {
            if globs.iter().any(|glob| glob.trim().is_empty()) {
                return wrong(&field, "has an empty glob, which names nothing".to_owned());
            }
        }
        Ok(())
    }

    /// The size of `changed`.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn measure(&self, changed: &Changed<'_>) -> Result<Size, String> {
        let files = changed.files()?;
        let generated = if self.generated {
            let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
            changed.generated(&paths)?
        } else {
            BTreeSet::new()
        };
        let moved = if self.moved_once {
            // A block that went to a file not counted isn't counted there.
            let (out, of): (Vec<&File>, Vec<&File>) = files.iter().partition(|file| {
                let path = &file.path;
                generated.contains(path) || any(&self.left_out, path) || any(&self.apart, path)
            });
            let out: Vec<&str> = out.iter().map(|file| file.path.as_str()).collect();
            // A renamed file is one only beside its old path.
            let of = of
                .iter()
                .flat_map(|file| file.was.iter().chain([&file.path]));
            let of: Vec<&str> = of.map(String::as_str).collect();
            match all_but(&out, &of) {
                Some(paths) => changed.moved(&paths)?,
                // Too many files to name: every line counts.
                None => BTreeMap::new(),
            }
        } else {
            BTreeMap::new()
        };
        Ok(self.count(files, &generated, &moved))
    }

    /// The size of `files`, of which `generated` are marked made, and `moved` says how many removed lines only moved.
    fn count(
        &self,
        files: Vec<File>,
        generated: &BTreeSet<String>,
        moved: &BTreeMap<String, u64>,
    ) -> Size {
        let mut size = Size::default();
        for File { path, was, lines } in files {
            size.paths.extend(was);
            size.paths.push(path.clone());
            let Some(lines) = lines else {
                continue;
            };
            if any(&self.left_out, &path) || generated.contains(&path) {
                size.left_out += lines;
            } else if any(&self.apart, &path) {
                size.apart += lines;
            } else {
                let moved = moved.get(&path).copied().unwrap_or_default().min(lines);
                size.moved += moved;
                let lines = lines - moved;
                size.counted += lines;
                let kind = self.kinds.iter().find(|(_, globs)| any(globs, &path));
                let kind = kind.map_or(OTHER, |(name, _)| name).to_owned();
                size.files.push(Counted { path, lines, kind });
            }
        }
        size.files
            .sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.path.cmp(&b.path)));
        size
    }

    /// What `counted` lines are past.
    pub fn level(&self, counted: u64) -> Level {
        let past = |number: Option<u64>| number.is_some_and(|number| counted > number);
        if past(self.limit) {
            Level::Over
        } else if past(self.warn) {
            Level::Warn
        } else {
            Level::Under
        }
    }

    /// Why a pull request titled `title`, from `branch`, that changes `paths`
    /// has no limit, by [`Self::exempt`] and by the kinds the project's
    /// `tickets` rules name; `None` when it has one.
    pub fn no_limit(
        &self,
        rules: Option<&Rules>,
        title: Option<&str>,
        branch: Option<&str>,
        paths: &[String],
    ) -> Option<String> {
        if let Some(branch) = branch.filter(|branch| any(&self.exempt, branch)) {
            return Some(format!("its branch, `{branch}`, is exempt"));
        }
        let forms = rules?.pull_requests.as_ref()?;
        let writes = || "it only writes tickets".to_owned();
        match forms.kind(title, branch) {
            Some(Kind::NoTicket) => Some("it has no ticket, by its kind".to_owned()),
            Some(Kind::Writes) => Some(writes()),
            Some(Kind::Works(_)) => None,
            // Its branch never says so, and what it changes does.
            None => (title.is_none()
                && !forms.writes.is_empty()
                && !paths.is_empty()
                && paths.iter().all(|path| forms.is_ticket_path(path)))
            .then(writes),
        }
    }
}

/// Whether one of `globs` names `path`.
fn any(globs: &[String], path: &str) -> bool {
    globs.iter().any(|glob| glob_matches(glob, path))
}

/// What a size is past.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Nothing.
    Under,
    /// `warn`.
    Warn,
    /// `limit`.
    Over,
}

impl Level {
    /// Its word in the JSON answer.
    pub fn word(self) -> &'static str {
        match self {
            Self::Under => "under",
            Self::Warn => "warn",
            Self::Over => "over",
        }
    }
}

/// A counted file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    /// Its path, from the project's root.
    pub path: String,
    /// Its changed lines.
    pub lines: u64,
    /// Its kind, [`Settings::kinds`]'s or `other`.
    pub kind: String,
}

/// A pull request's size, in lines added and removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Size {
    /// What the limits hold.
    pub counted: u64,
    /// The lines left out.
    pub left_out: u64,
    /// The lines counted apart.
    pub apart: u64,
    /// The removed lines not counted, as they only moved.
    pub moved: u64,
    /// The counted files, the largest first.
    pub files: Vec<Counted>,
    /// Every path it changes: a binary file's too, and a renamed one's both.
    pub paths: Vec<String>,
}

impl Size {
    /// The largest counted files.
    pub fn largest(&self) -> &[Counted] {
        &self.files[..self.files.len().min(LARGEST)]
    }

    /// The counted lines of each of `settings`' kinds, then of the rest; none
    /// where it names no kind.
    pub fn by_kind<'s>(&self, settings: &'s Settings) -> Vec<(&'s str, u64)> {
        if settings.kinds.is_empty() {
            return Vec::new();
        }
        let of = |name: &str| {
            let files = self.files.iter().filter(|file| file.kind == name);
            files.map(|file| file.lines).sum()
        };
        let names = settings.kinds.iter().map(|(name, _)| name.as_str());
        names.chain([OTHER]).map(|name| (name, of(name))).collect()
    }
}

/// Whether the ticket that the pull request finishes says why it has
/// `counted` lines, on its `Size:` line: an error says what to write, and
/// where. The pull request is titled `title`, from `branch`, and left its
/// base at `from`.
///
/// # Errors
///
/// It doesn't, or the tickets can't be told: why.
pub fn reason(
    root: &Path,
    rules: &Rules,
    from: &str,
    title: Option<&str>,
    branch: Option<&str>,
    counted: u64,
) -> Result<(), String> {
    let base = Base::at(root, from, rules)?;
    // What is wrong with a ticket is the ticket checker's to say.
    let read = lint::read(&rules.folder_in(root)?, &mut Vec::new());
    let forms = rules.pull_requests.as_ref();
    let id = match forms.and_then(|forms| forms.kind(title, branch)) {
        Some(Kind::Works(id)) => Some(id),
        _ => None,
    };
    let mine = |ticket: &&Ticket| id.is_none() || ticket.file_number == id;
    let tickets: Vec<&Ticket> = finished(&read, &base).filter(mine).collect();
    let Some(first) = tickets.first() else {
        let what = id.map_or("no ticket".to_owned(), |id| {
            format!("{id}, which isn't in done/ yet")
        });
        return Err(format!(
            "it finishes {what}: the ticket it finishes says why on a line of its notes, {}",
            size_line(counted)
        ));
    };
    let said = tickets
        .iter()
        .find_map(|ticket| Some((ticket, notes_line(&ticket.body, "Size:")?)));
    let Some((ticket, line)) = said else {
        return Err(format!(
            "the notes of {} have no `Size:` line: add {}",
            first.name,
            size_line(counted)
        ));
    };
    holds(&line, counted).map_err(|why| format!("the `Size:` line of {}: {why}", ticket.name))
}

/// The line that says why a pull request has `counted` lines.
pub fn size_line(counted: u64) -> String {
    format!("`Size: {counted} counted lines, <why it isn't split>`")
}

/// The fewest words of a reason.
const WORDS: usize = 3;

/// Whether `line`, the text after `Size:`, is a reason for `counted` lines.
fn holds(line: &str, counted: u64) -> Result<(), String> {
    // What is left of `**Size:**`.
    let line = line.trim_start_matches(['*', '_', ' ']);
    let read = || {
        let (number, rest) = line.split_once(" counted lines")?;
        let number: u64 = number.trim().replace(',', "").parse().ok()?;
        Some((number, rest))
    };
    let Some((number, why)) = read() else {
        return Err(format!("write it as {}", size_line(counted)));
    };
    if number.abs_diff(counted).saturating_mul(10) > counted {
        return Err(format!(
            "it says {}, and there are {}: write what `shuyi-crew pr-size` counts",
            thousands(number),
            thousands(counted)
        ));
    }
    let words = why
        .split_whitespace()
        .filter(|word| word.contains(char::is_alphanumeric));
    if words.count() < WORDS {
        return Err(format!("say why, in {WORDS} words or more"));
    }
    Ok(())
}

/// `n` with a comma every three digits.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Settings {
        ron::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    fn wrong(text: &str) -> String {
        match settings(text).check(false) {
            Err((field, _)) => field,
            Ok(()) => "none".to_owned(),
        }
    }

    #[test]
    fn everything_left_out_only_reports() {
        let all = settings("()");
        assert_eq!(all, Settings::default());
        assert_eq!(all.over_limit, OverLimit::Warn);
        assert_eq!(all.level(u64::MAX), Level::Under);
        assert_eq!(all.check(false), Ok(()));
    }

    #[test]
    fn a_wrong_setting_is_named() {
        assert_eq!(wrong("(warn: Some(2), limit: Some(1))"), "pr_size.limit");
        assert_eq!(wrong("(warn: Some(2), limit: Some(2))"), "none");
        assert_eq!(wrong("(over_limit: NeedsReason)"), "pr_size.over_limit");
        let reason = settings("(over_limit: NeedsReason)");
        assert_eq!(reason.check(true), Ok(()));
        assert_eq!(wrong("(apart: [\"\"])"), "pr_size.apart");
        assert_eq!(wrong("(kinds: {\"a\": [\" \"]})"), "pr_size.kinds.a");
        assert_eq!(wrong("(kinds: {\"other\": [\"x\"]})"), "pr_size.kinds");
        let twice = ron::from_str::<Settings>("(kinds: {\"a\": [], \"a\": []})");
        assert!(twice.is_err_and(|e| e.to_string().contains("`a` is given twice")));
    }

    #[test]
    fn a_level_starts_one_line_past_its_number() {
        let both = settings("(warn: Some(2000), limit: Some(3000))");
        let want = [
            (2000, Level::Under),
            (2001, Level::Warn),
            (3000, Level::Warn),
            (3001, Level::Over),
        ];
        for (counted, level) in want {
            assert_eq!(both.level(counted), level, "{counted}");
        }
    }

    #[test]
    fn a_file_is_of_the_first_kind_written_and_left_out_before_apart() {
        let settings = settings(
            "(left_out: [\"t/made/**\"], apart: [\"t/**\"], \
             kinds: {\"tests\": [\"**/tests/**\"], \"docs\": [\"**/*.md\"]})",
        );
        let files = [
            ("a/tests/x.md", 1),
            ("a/y.md", 2),
            ("a/z.rs", 4),
            ("t/1.md", 8),
            ("t/made/2.md", 16),
            ("g.rs", 32),
        ];
        let file = |path: &str, was: Option<&str>, lines| File {
            path: path.to_owned(),
            was: was.map(str::to_owned),
            lines,
        };
        let mut files = files
            .map(|(path, lines)| file(path, None, Some(lines)))
            .to_vec();
        files.push(file("b.png", Some("a.png"), None));
        let generated = BTreeSet::from(["g.rs".to_owned()]);
        let moved = BTreeMap::from([("a/z.rs".to_owned(), 3)]);
        let size = settings.count(files, &generated, &moved);
        assert_eq!((size.counted, size.apart, size.left_out), (4, 8, 48));
        assert_eq!(size.moved, 3);
        assert_eq!(size.paths[6..], ["a.png", "b.png"]);
        let kinds = [("tests", 1), ("docs", 2), ("other", 1)];
        assert_eq!(size.by_kind(&settings), kinds);
        let largest: Vec<&str> = size.largest().iter().map(|f| f.path.as_str()).collect();
        assert_eq!(largest, ["a/y.md", "a/tests/x.md", "a/z.rs"]);
    }

    #[test]
    fn a_reason_has_the_number_within_a_tenth_and_three_words() {
        for good in [
            "2000 counted lines, one generated table moved",
            "** 1,800 counted lines: it is one rename",
            "2,200 counted lines, can't be split",
        ] {
            assert_eq!(holds(good, 2000), Ok(()), "{good}");
        }
        for bad in [
            "",
            "big, as it is one rename",
            "2000 lines, as it is one rename",
            "1,799 counted lines, it is one rename",
            "2,201 counted lines, it is one rename",
            "2000 counted lines",
            "2000 counted lines, one rename",
            "2000 counted lines, - - one rename",
        ] {
            assert!(holds(bad, 2000).is_err(), "{bad}");
        }
    }

    #[test]
    fn thousands_are_parted() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
