//! What a command that looks again and again says once (ticket 0265): a
//! note is told from another by what it is about, never by the words git
//! has for why it failed. git words one refusal in more than one way (a
//! fetch of a commit `origin` lacks: `remote error: upload-pack: not our
//! ref`, or `git upload-pack: not our ref`, as a race goes).

use std::collections::BTreeSet;
use std::fmt;

/// Something to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    text: String,
    /// The text without git's reason: two notes with one `about` are one.
    about: String,
}

impl Note {
    /// The note `text` makes of `why`, git's reason for a failure: the same
    /// note whatever `why` is.
    pub fn because(why: &str, text: impl Fn(&str) -> String) -> Self {
        Self {
            text: text(why),
            about: text(""),
        }
    }

    /// This note inside the sentence `text` makes of it.
    pub fn within(&self, text: impl Fn(&str) -> String) -> Self {
        Self {
            text: text(&self.text),
            about: text(&self.about),
        }
    }
}

impl From<String> for Note {
    /// A note in this program's words alone.
    fn from(text: String) -> Self {
        Self {
            about: text.clone(),
            text,
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// What was said on standard error, each thing once.
#[derive(Debug, Default)]
pub struct Said(BTreeSet<String>);

impl Said {
    /// Says `note`, unless it was said already.
    pub fn say(&mut self, note: impl Into<Note>) {
        let note = note.into();
        if self.is_new(&note) {
            eprintln!("shuyi-crew: {note}");
        }
    }

    /// Whether `note` wasn't said yet; it counts as said from now on.
    #[must_use]
    fn is_new(&mut self, note: &Note) -> bool {
        self.0.insert(note.about.clone())
    }

    /// How many things were said.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_new_once_whatever_the_reason_says() {
        let refused = |commit: &str, why: &str| {
            Note::because(why, |why| format!("{commit} can't be read: {why}"))
                .within(|what| format!("merged, but {what}: the lock is kept"))
        };
        let mut said = Said::default();
        let first = refused("1111", "remote error: upload-pack: not our ref");
        assert_eq!(
            first.to_string(),
            "merged, but 1111 can't be read: remote error: upload-pack: not our ref: \
             the lock is kept"
        );
        assert!(said.is_new(&first));
        assert!(!said.is_new(&refused("1111", "git upload-pack: not our ref")));
        // Another commit is another thing to say, and so are other words of
        // this program's.
        assert!(said.is_new(&refused("2222", "git upload-pack: not our ref")));
        assert!(said.is_new(&"it exited with 1".to_owned().into()));
        assert!(said.is_new(&"it printed `x`".to_owned().into()));
        assert!(!said.is_new(&"it printed `x`".to_owned().into()));
    }
}
