//! A refusal and its exit code (ticket 0029). A refusal is a call that
//! did nothing because the state says no (another run holds a resource,
//! a run is live, a start is open elsewhere, a read id is stale), not
//! because something broke: it exits [`CODE`], apart from an error's 1
//! and bad usage's 2, and its last line names the recovery, so an agent
//! tells "refused, here is what to do" from "broken".

use std::process::ExitCode;

/// What a refusal's text starts with.
pub const PREFIX: &str = "refused: ";

/// A refusal's exit code.
pub const CODE: u8 = 3;

/// The text of a refusal: `why`, with the recovery on its last line.
pub fn text(why: &str) -> String {
    format!("{PREFIX}{why}")
}

/// Whether the error `why` is a refusal.
pub fn is(why: &str) -> bool {
    why.starts_with(PREFIX)
}

/// The exit code of a call that failed with `why`: [`CODE`] for a
/// refusal, 1 for an error.
pub fn exit_of(why: &str) -> ExitCode {
    if is(why) {
        ExitCode::from(CODE)
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_exits_apart_from_an_error_and_bad_usage() {
        assert!(is(&text("held")));
        assert!(!is("can't read the journal"));
        assert!(!is("not refused: an error"));
        assert_eq!(exit_of(&text("held")), ExitCode::from(CODE));
        assert_eq!(exit_of("broken"), ExitCode::FAILURE);
        assert!(![0, 1, 2].contains(&CODE));
    }
}
