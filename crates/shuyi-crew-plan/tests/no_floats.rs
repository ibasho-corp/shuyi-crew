//! The planner holds no float (`src/lib.rs`): this test reads every file of
//! `src/` and fails on a float literal (`1.5`, `1e3`, `2f64`, `1.`) or an
//! `f32` or `f64` token outside comments, strings and characters.
//!
//! It catches what clippy can't: a float whose type is inferred and never
//! used in arithmetic (`let w = 1.5; w > 1.0`), which neither
//! `clippy::float_arithmetic` nor `disallowed-types` sees.

use std::fs;
use std::path::{Path, PathBuf};

/// A float found: the file, its line, and the token.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    line: usize,
    token: String,
}

#[test]
fn no_float_in_the_planners_sources() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    assert!(!files.is_empty(), "no source under {}", src.display());
    let mut found = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        for f in floats_in(&text) {
            found.push(format!("{}:{}: `{}`", file.display(), f.line, f.token));
        }
    }
    assert!(
        found.is_empty(),
        "the planner holds no float (src/lib.rs); found:\n{}",
        found.join("\n")
    );
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// Every float literal and `f32` or `f64` token of `text`, with its line.
fn floats_in(text: &str) -> Vec<Found> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i = skip_block_comment(&chars, i, &mut line);
        } else if c == '"' || (c == 'r' && matches!(next, Some('"' | '#'))) {
            i = skip_string(&chars, i, &mut line);
        } else if c == '\'' {
            i = skip_char_or_lifetime(&chars, i);
        } else if c.is_ascii_digit() {
            let after_dot = i > 0 && chars[i - 1] == '.';
            let (end, is_float) = number(&chars, i);
            if is_float && !after_dot {
                found.push(Found {
                    line,
                    token: chars[i..end].iter().collect(),
                });
            }
            i = end;
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if word == "f32" || word == "f64" {
                found.push(Found { line, token: word });
            }
        } else {
            i += 1;
        }
    }
    found
}

/// Past a `/* … */` comment, nested as Rust nests them.
fn skip_block_comment(chars: &[char], mut i: usize, line: &mut usize) -> usize {
    let mut depth = 0;
    while i < chars.len() {
        if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            depth += 1;
            i += 2;
        } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            if chars[i] == '\n' {
                *line += 1;
            }
            i += 1;
        }
    }
    i
}

/// Past a string: `"…"` with escapes, or a raw `r#"…"#`.
fn skip_string(chars: &[char], mut i: usize, line: &mut usize) -> usize {
    if chars[i] == 'r' {
        i += 1;
        let mut hashes = 0;
        while chars.get(i) == Some(&'#') {
            hashes += 1;
            i += 1;
        }
        if chars.get(i) != Some(&'"') {
            // `r#ident`, a raw identifier: no string.
            return i;
        }
        i += 1;
        while i < chars.len() {
            if chars[i] == '\n' {
                *line += 1;
            }
            if chars[i] == '"' && (0..hashes).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                return i + 1 + hashes;
            }
            i += 1;
        }
        return i;
    }
    i += 1;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '"' => return i + 1,
            '\n' => {
                *line += 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    i
}

/// Past a character literal (`'a'`, `'\n'`), or past a lifetime's quote.
fn skip_char_or_lifetime(chars: &[char], i: usize) -> usize {
    if chars.get(i + 1) == Some(&'\\') {
        let mut j = i + 2;
        while j < chars.len() && chars[j] != '\'' {
            j += 1;
        }
        return j + 1;
    }
    if chars.get(i + 2) == Some(&'\'') {
        return i + 3;
    }
    i + 1
}

/// The end of the number starting at `i`, and whether it is a float.
fn number(chars: &[char], start: usize) -> (usize, bool) {
    let mut i = start;
    let radix_prefix = chars[i] == '0' && matches!(chars.get(i + 1), Some('x' | 'o' | 'b'));
    if radix_prefix {
        i += 2;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        return (i, false);
    }
    let digits = |i: &mut usize| {
        while *i < chars.len() && (chars[*i].is_ascii_digit() || chars[*i] == '_') {
            *i += 1;
        }
    };
    digits(&mut i);
    let mut is_float = false;
    if chars.get(i) == Some(&'.') {
        match chars.get(i + 1) {
            // `1..2`, a range; `1.max(2)`, a method.
            Some(c) if *c == '.' || c.is_alphabetic() || *c == '_' => {}
            Some(c) if c.is_ascii_digit() => {
                is_float = true;
                i += 1;
                digits(&mut i);
            }
            // `1.` alone is a float.
            _ => {
                is_float = true;
                i += 1;
            }
        }
    }
    if matches!(chars.get(i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(chars.get(j), Some('+' | '-')) {
            j += 1;
        }
        if chars.get(j).is_some_and(char::is_ascii_digit) {
            is_float = true;
            i = j;
            digits(&mut i);
        }
    }
    let suffix_start = i;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    let suffix: String = chars[suffix_start..i].iter().collect();
    if suffix == "f32" || suffix == "f64" {
        is_float = true;
    }
    (i, is_float)
}

#[test]
fn the_scan_finds_each_kind_of_float() {
    let tokens =
        |text: &str| -> Vec<String> { floats_in(text).into_iter().map(|f| f.token).collect() };
    assert_eq!(tokens("let w = 1.5; w > 1.0"), ["1.5", "1.0"]);
    assert_eq!(tokens("let a = 1e3; let b = 2E-4;"), ["1e3", "2E-4"]);
    assert_eq!(tokens("let c = 2f64; let d = 3_f32;"), ["2f64", "3_f32"]);
    assert_eq!(tokens("let e = 1.;"), ["1."]);
    assert_eq!(tokens("struct S { w: f64 }"), ["f64"]);
    assert_eq!(tokens("fn f() -> f32 {}\nlet x = 0.5;")[1], "0.5");
    assert_eq!(floats_in("\n\nlet x = 0.5;")[0].line, 3);
}

#[test]
fn the_scan_leaves_what_is_no_float() {
    let none = |text: &str| assert_eq!(floats_in(text), [], "{text}");
    none("// 1.5 and f64 in a comment");
    none("/* 1.5 /* nested f64 */ 2.0 */");
    none("let s = \"1.5 f64\"; let r = r\"2.5\"; let q = r#\"f32 \"3.0\"\"#;");
    none("let c = '1'; let n = '\\n'; fn f<'a>(x: &'a u8) {}");
    none("for i in 0..10 {} let r = 1..=2;");
    none("let m = 1.max(2); let t = x.0.1;");
    none("let h = 0x1e3; let b = 0b1010; let u = 10u64; let i = 1_000i32;");
    none("let my_f64_count = 3; let f64s = 2;");
}
