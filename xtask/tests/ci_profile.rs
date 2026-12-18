//! CI's nextest profile ends a hung test (ticket 0082): without a
//! `terminate-after`, a `land` that never ended ran three hours on CI,
//! until it ran out of memory.

use std::path::Path;

/// The `ci` profile's `slow-timeout` line of `.config/nextest.toml`.
fn ci_slow_timeout() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(".config")
        .join("nextest.toml");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} reads: {e}", path.display()));
    let mut in_ci = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_ci = line == "[profile.ci]";
        } else if in_ci && line.starts_with("slow-timeout") {
            return line.to_owned();
        }
    }
    panic!("{} has no `slow-timeout` in `[profile.ci]`", path.display());
}

/// The whole number after `key` in `line`, its quotes and an `s` unit
/// dropped.
fn number(line: &str, key: &str) -> Option<u64> {
    let rest = &line[line.find(key)? + key.len()..];
    let rest = rest.trim_start_matches([' ', '=', '"']);
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    rest[..digits].parse().ok()
}

#[test]
fn ci_ends_a_test_past_a_bound_above_the_slowest_honest_one() {
    let line = ci_slow_timeout();
    let period =
        number(&line, "period").unwrap_or_else(|| panic!("no `period` in whole seconds: {line}"));
    let periods = number(&line, "terminate-after")
        .unwrap_or_else(|| panic!("CI's nextest profile ends no hung test (ticket 0082): {line}"));
    let bound = period * periods;
    // Above the most an honest test can take (`land`'s `pr_state` reruns,
    // about 10 minutes of waits), and far below a CI job's 6 hours.
    assert!(
        (660..=1800).contains(&bound),
        "a hung test is ended after {bound}s, not in 11 to 30 minutes: {line}"
    );
}
