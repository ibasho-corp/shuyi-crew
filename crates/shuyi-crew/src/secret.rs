//! Free text refuses a credential (ticket 0028). Every writer of free
//! text into the journal, the store or a committed file passes it through
//! [`refuse`] before it writes anything: a problem report about a broken
//! credential, or a note pasting an environment dump, would otherwise carry
//! the credential to the journal, a PR body or the repository's history.
//!
//! The shapes are the known ones, and only those: a GitHub token (`ghp_`,
//! `github_pat_`), an Anthropic API key (`sk-ant-`), an AWS access key id
//! (`AKIA`) and a PEM private-key block. A new shape is added when a
//! ticket shows the need. The refusal names the field and the shape, and
//! never repeats the value.
//!
//! A writer added later calls [`refuse`] for each of its free-text fields,
//! and its help says what [`HELP_LINE`] says.

/// What the help of each free-text writer says: name what is broken,
/// never a secret value or a file's contents.
pub const HELP_LINE: &str = "never a secret value or a file's contents";

/// A credential shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// The shape, as a refusal names it.
    pub pattern: &'static str,
    /// What it is.
    pub what: &'static str,
}

/// The fewest characters after a token's prefix for it to count: the
/// real ones are longer (a classic GitHub token has 36), so a cut one is
/// caught too, and a prefix named alone in prose is not.
const TAIL: usize = 30;

const GITHUB: Shape = Shape {
    pattern: "`ghp_` and 30 or more letters or digits",
    what: "a GitHub token",
};
const GITHUB_PAT: Shape = Shape {
    pattern: "`github_pat_` and 30 or more letters, digits or `_`",
    what: "a GitHub fine-grained token",
};
const ANTHROPIC: Shape = Shape {
    pattern: "`sk-ant-` and 30 or more letters, digits, `-` or `_`",
    what: "an Anthropic API key",
};
const AWS: Shape = Shape {
    pattern: "`AKIA` and 16 capitals or digits",
    what: "an AWS access key id",
};
const PEM: Shape = Shape {
    pattern: "`-----BEGIN ... PRIVATE KEY-----`",
    what: "a PEM private key",
};

/// Every shape, in the order they are looked for.
pub const SHAPES: [Shape; 5] = [GITHUB, GITHUB_PAT, ANTHROPIC, AWS, PEM];

/// `Ok` when `text` holds no credential shape; else a refusal naming
/// `field` and the shape, which never contains the value.
pub fn refuse(field: &str, text: &str) -> Result<(), String> {
    match find(text) {
        None => Ok(()),
        Some(shape) => Err(format!(
            "{field} holds what looks like {} ({}): nothing is written. Name what is broken, \
             {HELP_LINE}; the value isn't repeated here",
            shape.what, shape.pattern
        )),
    }
}

/// The first credential shape in `text`, if any.
pub fn find(text: &str) -> Option<Shape> {
    let b = text.as_bytes();
    let token = |prefix: &str, tail: fn(u8) -> bool| {
        starts(b, prefix).any(|at| run(b, at + prefix.len(), tail) >= TAIL)
    };
    if token("ghp_", |c| c.is_ascii_alphanumeric()) {
        return Some(GITHUB);
    }
    if token("github_pat_", |c| c.is_ascii_alphanumeric() || c == b'_') {
        return Some(GITHUB_PAT);
    }
    if token("sk-ant-", |c| {
        c.is_ascii_alphanumeric() || c == b'-' || c == b'_'
    }) {
        return Some(ANTHROPIC);
    }
    let upper = |c: u8| c.is_ascii_uppercase() || c.is_ascii_digit();
    if starts(b, "AKIA").any(|at| {
        let rest = at + 4;
        run(b, rest, upper) == 16 && !b.get(rest + 16).is_some_and(u8::is_ascii_alphanumeric)
    }) {
        return Some(AWS);
    }
    if pem(text) {
        return Some(PEM);
    }
    None
}

/// Where `prefix` starts in `b` at a word's start: not right after a
/// letter or a digit.
fn starts<'a>(b: &'a [u8], prefix: &'a str) -> impl Iterator<Item = usize> + 'a {
    let p = prefix.as_bytes();
    (0..b.len().saturating_sub(p.len() - 1)).filter(move |&at| {
        b[at..].starts_with(p) && (at == 0 || !b[at - 1].is_ascii_alphanumeric())
    })
}

/// How many bytes from `at` on are `ok`.
fn run(b: &[u8], at: usize, ok: fn(u8) -> bool) -> usize {
    b.get(at..)
        .map_or(0, |rest| rest.iter().take_while(|&&c| ok(c)).count())
}

/// Whether `text` holds a PEM private-key header: `-----BEGIN `, words
/// in capitals, then `PRIVATE KEY-----` (RSA, EC, OPENSSH, ENCRYPTED or
/// none).
fn pem(text: &str) -> bool {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "PRIVATE KEY";
    text.match_indices(BEGIN).any(|(at, _)| {
        let rest = &text[at + BEGIN.len()..];
        let label = rest
            .bytes()
            .take_while(|c| c.is_ascii_uppercase() || *c == b' ')
            .count();
        rest[..label].ends_with(END) && rest[label..].starts_with("-----")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixture token: `prefix` and `n` of `c`. Built at run time, so no
    /// whole token is in the source for a scanner to flag.
    fn token(prefix: &[&str], c: char, n: usize) -> String {
        prefix.concat() + &c.to_string().repeat(n)
    }

    fn pem_block(label: &str) -> String {
        format!(
            "{}BEGIN {label}-----\nMIIB\n{}END {label}-----",
            "-".repeat(5),
            "-".repeat(5)
        )
    }

    #[test]
    fn each_shape_is_found() {
        let cases = [
            (token(&["gh", "p_"], 'a', 36), GITHUB),
            (token(&["github", "_pat_"], 'B', 82), GITHUB_PAT),
            (token(&["sk-", "ant-api03-"], 'c', 90), ANTHROPIC),
            (token(&["AK", "IA"], 'Z', 16), AWS),
            (pem_block("RSA PRIVATE KEY"), PEM),
            (pem_block("PRIVATE KEY"), PEM),
            (pem_block("OPENSSH PRIVATE KEY"), PEM),
            (pem_block("ENCRYPTED PRIVATE KEY"), PEM),
        ];
        for (text, shape) in cases {
            assert_eq!(find(&text), Some(shape), "{}", shape.what);
            // Inside prose, after a `=` or a quote, on a later line.
            let around = format!("the env had\nGH_TOKEN=\"{text}\" in it");
            assert_eq!(find(&around), Some(shape), "{}", shape.what);
        }
    }

    #[test]
    fn near_misses_are_not_credentials() {
        let misses = [
            // A prefix named alone, or with a short tail.
            "a token starts `ghp_`, a key `sk-ant-`, an id `AKIA`".to_owned(),
            token(&["gh", "p_"], 'a', 29),
            token(&["github", "_pat_"], 'b', 29),
            token(&["sk-", "ant-"], 'c', 29),
            // Inside a word.
            token(&["xgh", "p_"], 'a', 36),
            token(&["xAK", "IA"], 'Z', 16),
            // An AWS id one short, one long, or in lower case.
            token(&["AK", "IA"], 'Z', 15),
            token(&["AK", "IA"], 'Z', 17),
            token(&["AK", "IA"], 'z', 16),
            // Another prefix's case.
            token(&["GH", "P_"], 'a', 36),
            // A public key, a certificate.
            pem_block("PUBLIC KEY"),
            pem_block("CERTIFICATE"),
            "-----BEGIN PRIVATE KEY".to_owned(),
            // Plain words.
            "the deploy key on the runner expired".to_owned(),
            String::new(),
        ];
        for text in misses {
            assert_eq!(find(&text), None, "{text:?}");
            assert!(refuse("`--what`", &text).is_ok());
        }
    }

    #[test]
    fn a_refusal_names_the_field_and_the_shape_and_not_the_value() {
        for shape in SHAPES {
            let value = match shape {
                GITHUB => token(&["gh", "p_"], 'q', 40),
                GITHUB_PAT => token(&["github", "_pat_"], 'q', 40),
                ANTHROPIC => token(&["sk-", "ant-"], 'q', 40),
                AWS => token(&["AK", "IA"], 'Q', 16),
                _ => pem_block("EC PRIVATE KEY"),
            };
            let e = refuse("`--why`", &format!("see {value}"))
                .err()
                .unwrap_or_default();
            assert!(e.contains("`--why`") && e.contains(shape.pattern), "{e}");
            assert!(e.contains(HELP_LINE), "{e}");
            assert!(
                !e.contains("qqqq") && !e.contains("QQQQ") && !e.contains("MIIB"),
                "{e}"
            );
        }
    }
}
