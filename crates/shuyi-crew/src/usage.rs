//! The harness's usage window (ticket 0050): read from a harness's own
//! JSON, kept as the last reading in `<git common dir>/shuyi-crew/
//! usage-window.json`, and read back for the cap ([`crate::cap::with_usage`]).
//!
//! A harness's format is read here, never a project's file (`AGENTS.md`,
//! rule 4). The percentages are read from the JSON number's text, without
//! a float ([`crate::cap::percent`]).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::cap::{UsageReading, Window, WindowKind, percent};

/// The store file's name, in the store's folder.
pub const FILE: &str = "usage-window.json";

/// The tag of the store file.
pub const SCHEMA: &str = "shuyi-crew/usage-window/v1";

/// The most input `usage record` reads: more is refused.
pub const MAX_INPUT: usize = 64 * 1024;

/// A window resets at most this long after it is read: a later reset is
/// not a window's (milliseconds, or a wrong field), and is skipped.
const LONGEST_WINDOW: u64 = 8 * 86_400;

/// A harness whose usage format `usage record` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harness {
    /// Claude Code: the status line's input, `rate_limits`, or the mod's
    /// `$.session.usage()` answer.
    ClaudeCode,
    /// Codex: no hook input of it carries a window (its hooks docs,
    /// 2026-12-15), so nothing is read.
    Codex,
}

impl Harness {
    /// The harness by its name in `harnesses.ron`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "claude-code" => Some(Self::ClaudeCode),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    /// Its name in `harnesses.ron`.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
        }
    }
}

/// Claude Code's windows, wherever they are in its JSON: under
/// `rate_limits` (the status line's input) or at the top (the mod's
/// answer), snake or camel case.
#[derive(Deserialize, Default)]
struct Input<'a> {
    #[serde(borrow, default, alias = "rateLimits")]
    rate_limits: Option<&'a RawValue>,
    #[serde(borrow, default, alias = "fiveHour")]
    five_hour: Option<&'a RawValue>,
    #[serde(borrow, default, alias = "sevenDay")]
    seven_day: Option<&'a RawValue>,
}

/// One window, its numbers as their text.
#[derive(Deserialize)]
struct WindowIn<'a> {
    #[serde(borrow, default, alias = "usedPercentage")]
    used_percentage: Option<&'a RawValue>,
    #[serde(borrow, default, alias = "resetsAt")]
    resets_at: Option<&'a RawValue>,
}

/// The windows `harness`'s JSON `text` reports, read at `now` (seconds
/// since the Unix epoch), and a warning for each window it skipped. Input
/// with no window gives none; text that isn't a JSON object is an error.
pub fn read_windows(
    harness: Harness,
    text: &str,
    now: u64,
) -> Result<(Vec<Window>, Vec<String>), String> {
    if text.len() > MAX_INPUT {
        return Err(format!(
            "the input is over {} KiB: refused",
            MAX_INPUT / 1024
        ));
    }
    let top: Input<'_> = match serde_json::from_str::<&RawValue>(text) {
        Ok(raw) if raw.get().trim_start().starts_with('{') => {
            serde_json::from_str(raw.get()).map_err(|e| format!("the input: {e}"))?
        }
        Ok(_) => return Err("the input isn't a JSON object".to_owned()),
        Err(e) => return Err(format!("the input isn't JSON: {e}")),
    };
    if harness == Harness::Codex {
        return Ok((Vec::new(), Vec::new()));
    }
    let limits = match top.rate_limits {
        Some(raw) if raw.get().trim_start().starts_with('{') => {
            serde_json::from_str(raw.get()).map_err(|e| format!("`rate_limits`: {e}"))?
        }
        Some(_) => Input::default(),
        None => top,
    };
    let mut windows = Vec::new();
    let mut warnings = Vec::new();
    for (kind, raw) in [
        (WindowKind::FiveHour, limits.five_hour),
        (WindowKind::SevenDay, limits.seven_day),
    ] {
        let Some(raw) = raw.filter(|r| r.get().trim_start().starts_with('{')) else {
            continue;
        };
        match window(kind, raw.get(), now) {
            Ok(Some(w)) => windows.push(w),
            Ok(None) => {}
            Err(why) => warnings.push(format!("`{}` skipped: {why}", kind.key())),
        }
    }
    Ok((windows, warnings))
}

/// One window's JSON object `text`: `None` when it has neither field.
fn window(kind: WindowKind, text: &str, now: u64) -> Result<Option<Window>, String> {
    let w: WindowIn<'_> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let (used, resets_at) = match (w.used_percentage, w.resets_at) {
        (None, None) => return Ok(None),
        (Some(u), Some(r)) => (u.get(), r.get()),
        _ => return Err("it needs both `used_percentage` and `resets_at`".to_owned()),
    };
    let used = percent(used).ok_or_else(|| format!("`used_percentage` `{used}` isn't a number"))?;
    let resets_at = epoch_seconds(resets_at)
        .ok_or_else(|| format!("`resets_at` `{resets_at}` isn't a time"))?;
    if resets_at > now.saturating_add(LONGEST_WINDOW) {
        return Err(format!(
            "`resets_at` {resets_at} is more than {} days away",
            LONGEST_WINDOW / 86_400
        ));
    }
    Ok(Some(Window {
        kind,
        used,
        resets_at,
    }))
}

/// A JSON time's text as seconds since the Unix epoch: a whole number of
/// seconds (a fraction dropped), or an RFC 3339 string.
pub fn epoch_seconds(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.starts_with('"') {
        let s: String = serde_json::from_str(text).ok()?;
        return rfc3339(&s);
    }
    let int = text.split_once('.').map_or(text, |(int, frac)| {
        if frac.bytes().all(|b| b.is_ascii_digit()) && !frac.is_empty() {
            int
        } else {
            ""
        }
    });
    if int.is_empty() || !int.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    int.parse().ok()
}

/// `2026-12-15T10:00:00Z`, `…T10:00:00.5+01:00` as seconds since the Unix
/// epoch.
pub fn rfc3339(s: &str) -> Option<u64> {
    let bytes = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from + len)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
    {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let (year, month, day) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (hour, minute, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || sec > 60
    {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        rest = &frac[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ if rest.len() == 6 && matches!(rest.as_bytes()[0], b'+' | b'-') => {
            let offset_bytes = rest.as_bytes();
            if offset_bytes[3] != b':' {
                return None;
            }
            let hh: i64 = rest.get(1..3)?.parse().ok()?;
            let mm: i64 = rest.get(4..6)?.parse().ok()?;
            let off = hh * 3_600 + mm * 60;
            if offset_bytes[0] == b'-' { -off } else { off }
        }
        _ => return None,
    };
    // Howard Hinnant's days-from-civil.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + sec - offset;
    u64::try_from(seconds).ok()
}

/// The store file, as written.
#[derive(Serialize, Deserialize)]
struct Stored {
    schema: String,
    harness: String,
    recorded_at: u64,
    windows: Vec<StoredWindow>,
}

#[derive(Serialize, Deserialize)]
struct StoredWindow {
    window: String,
    used: u32,
    resets_at: u64,
}

/// Writes `windows`, read from `harness` at `now`, to the file `path`
/// whole: beside it first, then renamed over it.
pub fn write(path: &Path, harness: Harness, windows: &[Window], now: u64) -> Result<(), String> {
    let stored = Stored {
        schema: SCHEMA.to_owned(),
        harness: harness.name().to_owned(),
        recorded_at: now,
        windows: windows
            .iter()
            .map(|w| StoredWindow {
                window: w.kind.key().to_owned(),
                used: w.used,
                resets_at: w.resets_at,
            })
            .collect(),
    };
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let mut text = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    text.push('\n');
    let new = path.with_extension("json.new");
    fs::write(&new, text).map_err(|e| format!("{}: {e}", new.display()))?;
    fs::rename(&new, path).map_err(err)
}

/// The reading in the file `path`: `Ok(None)` when there is none.
pub fn read(path: &Path) -> Result<Option<UsageReading>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let stored: Stored =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if stored.schema != SCHEMA {
        return Err(format!(
            "{}: its schema is `{}`, not `{SCHEMA}`",
            path.display(),
            stored.schema
        ));
    }
    let mut windows = Vec::new();
    for w in stored.windows {
        let kind = WindowKind::from_key(&w.window)
            .ok_or_else(|| format!("{}: `{}` is no window", path.display(), w.window))?;
        windows.push(Window {
            kind,
            used: w.used.min(100),
            resets_at: w.resets_at,
        });
    }
    Ok(Some(UsageReading {
        recorded_at: stored.recorded_at,
        windows,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_738_400_000;

    /// Claude Code's status line input, as its docs show it.
    const STATUS_LINE: &str = r#"{
      "hook_event_name": "Status",
      "session_id": "abc",
      "model": {"id": "claude-opus-5-5", "display_name": "Opus"},
      "rate_limits": {
        "five_hour": {"used_percentage": 23.5, "resets_at": 1738425600},
        "seven_day": {"used_percentage": 79.2, "resets_at": 1738857600},
        "spend_limit": {"used_percentage": 62.8, "resets_at": 1740787200, "used_usd": 314.12}
      }
    }"#;

    #[test]
    fn claude_codes_status_line_input_is_read() {
        let (windows, warnings) =
            read_windows(Harness::ClaudeCode, STATUS_LINE, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(
            windows,
            [
                Window {
                    kind: WindowKind::FiveHour,
                    used: 24,
                    resets_at: 1_738_425_600
                },
                Window {
                    kind: WindowKind::SevenDay,
                    used: 80,
                    resets_at: 1_738_857_600
                },
            ]
        );
    }

    #[test]
    fn the_mods_answer_is_read_at_the_top_too() {
        let text = r#"{"fiveHour": {"usedPercentage": 50, "resetsAt": "2025-02-01T16:00:00Z"}}"#;
        let (windows, _) =
            read_windows(Harness::ClaudeCode, text, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].used, 50);
        assert_eq!(windows[0].resets_at, 1_738_425_600);
    }

    #[test]
    fn input_without_a_window_gives_none() {
        for text in [
            r#"{"session_id": "abc"}"#,
            r#"{"rate_limits": null}"#,
            r#"{"rate_limits": {}}"#,
            r#"{"rate_limits": {"five_hour": null}}"#,
            r#"{"rate_limits": {"five_hour": {}}}"#,
        ] {
            let (windows, warnings) =
                read_windows(Harness::ClaudeCode, text, NOW).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!((windows, warnings), (Vec::new(), Vec::new()), "{text}");
        }
        let (windows, _) =
            read_windows(Harness::Codex, STATUS_LINE, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(windows, Vec::new());
    }

    #[test]
    fn a_bad_window_is_skipped_with_a_warning() {
        let text = r#"{"rate_limits": {
            "five_hour": {"used_percentage": "lots", "resets_at": 1738425600},
            "seven_day": {"used_percentage": 10, "resets_at": 1738857600000}
        }}"#;
        let (windows, warnings) =
            read_windows(Harness::ClaudeCode, text, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(windows, Vec::new());
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        let text = r#"{"rate_limits": {"five_hour": {"used_percentage": 10}}}"#;
        let (_, warnings) =
            read_windows(Harness::ClaudeCode, text, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn input_over_64_kib_or_not_json_is_refused() {
        let pad = " ".repeat(MAX_INPUT);
        let big = format!("{{{pad}}}");
        let e = read_windows(Harness::ClaudeCode, &big, NOW)
            .err()
            .unwrap_or_default();
        assert!(e.contains("64 KiB"), "{e}");
        assert!(read_windows(Harness::ClaudeCode, "nope", NOW).is_err());
        assert!(read_windows(Harness::ClaudeCode, "[1]", NOW).is_err());
    }

    #[test]
    fn times_are_read() {
        assert_eq!(epoch_seconds("1738425600"), Some(1_738_425_600));
        assert_eq!(epoch_seconds("1738425600.75"), Some(1_738_425_600));
        assert_eq!(epoch_seconds("\"1970-01-01T00:00:00Z\""), Some(0));
        assert_eq!(
            epoch_seconds("\"2025-02-01T17:00:00.123+01:00\""),
            Some(1_738_425_600)
        );
        assert_eq!(epoch_seconds("\"2000-03-01T00:00:00Z\""), Some(951_868_800));
        for bad in [
            "-1",
            "1e9",
            "\"soon\"",
            "\"2025-13-01T00:00:00Z\"",
            "",
            "1.",
        ] {
            assert_eq!(epoch_seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_store_file_round_trips() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-usage-{}", std::process::id()));
        let path = dir.join(FILE);
        let _ = fs::remove_file(&path);
        assert_eq!(read(&path), Ok(None));
        let windows = [Window {
            kind: WindowKind::SevenDay,
            used: 80,
            resets_at: NOW + 100,
        }];
        write(&path, Harness::ClaudeCode, &windows, NOW).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            read(&path),
            Ok(Some(UsageReading {
                recorded_at: NOW,
                windows: windows.to_vec(),
            }))
        );
        fs::write(&path, "{}").unwrap_or_else(|e| panic!("{e}"));
        assert!(read(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_float_reads_the_usage_window() {
        // The words are built, so this test's own text doesn't hold them.
        let floats = [["f", "32"].concat(), ["f", "64"].concat()];
        for (file, text) in [
            ("usage.rs", include_str!("usage.rs")),
            ("cap.rs", include_str!("cap.rs")),
            ("usage_cmd.rs", include_str!("usage_cmd.rs")),
        ] {
            for float in &floats {
                assert!(!text.contains(float.as_str()), "{file} holds {float}");
            }
        }
    }
}
