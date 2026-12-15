//! The charter's read ids (ticket 3705, Shuyi Engine's ADR-0187 §4):
//! whether a state-changing call's `--ack R<n>` is accepted.
//!
//! `shuyi-crew charter` prints the standing rules and journals a read,
//! `E<n>`, whose id `R<n>` the call quotes. The program reads the journal
//! and the charter's digest now; this module only decides, so every case
//! is a unit test. A read id is refused when it is missing, names no read,
//! was issued to another worker, came before a `compacted` event of the
//! same worker, came before the charter changed, or has made its
//! `uses` calls already.

use alloc::format;
use alloc::string::String;

/// The error code of every refusal, Shuyi Crew's own.
pub const ACK_REFUSED: &str = "ack-refused";

/// What the journal says, as far as read ids go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact<'a> {
    /// `E<n>`: `worker` read the charter, whose digest was `digest`.
    Read {
        /// The event's number.
        n: u64,
        /// The worker the read id is issued to.
        worker: &'a str,
        /// The charter's digest then.
        digest: &'a str,
    },
    /// `E<n>`: `worker`'s chat was compacted.
    Compacted {
        /// The event's number.
        n: u64,
        /// The worker.
        worker: &'a str,
    },
    /// `E<n>`: a state-changing call used the read id `R<read>`.
    Ack {
        /// The event's number.
        n: u64,
        /// The read's number.
        read: u64,
    },
}

/// An accepted `--ack`: the read it names, and its uses left after this
/// call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accepted {
    /// The read's number, `R<read>`.
    pub read: u64,
    /// Uses left after this call.
    pub left: u32,
    /// Uses a read id has.
    pub uses: u32,
}

/// Why an `--ack` is refused, with its evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No `--ack` was given.
    Missing,
    /// `R<read>` is no charter read.
    Unknown {
        /// The number quoted.
        read: u64,
    },
    /// `R<read>` was issued to another worker.
    OtherWorker {
        /// The read.
        read: u64,
        /// The worker it was issued to.
        issued_to: String,
        /// The worker that quoted it.
        caller: String,
    },
    /// The caller's chat was compacted at `E<at>`, after `R<read>`.
    Compacted {
        /// The read.
        read: u64,
        /// The `compacted` event.
        at: u64,
    },
    /// The charter's digest is `now`, not the `was` of `R<read>`.
    CharterChanged {
        /// The read.
        read: u64,
        /// The digest it read.
        was: String,
        /// The digest now.
        now: String,
    },
    /// `R<read>` has made all its `uses` calls.
    UsedUp {
        /// The read.
        read: u64,
        /// The calls it made.
        used: u32,
        /// The calls it may make.
        uses: u32,
    },
}

impl Refusal {
    /// The cause, one word, as `--json` names it.
    pub const fn cause(&self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unknown { .. } => "unknown",
            Self::OtherWorker { .. } => "other-worker",
            Self::Compacted { .. } => "compacted",
            Self::CharterChanged { .. } => "charter-changed",
            Self::UsedUp { .. } => "used-up",
        }
    }

    /// The cause and its evidence, then the one next step.
    pub fn message(&self) -> String {
        self.message_as(None)
    }

    /// [`message`](Self::message) for a call made `--as <worker>`: the
    /// next step reads the charter as that worker too, or its new id would
    /// be issued to this branch's worker and refused again.
    pub fn message_as(&self, worker: Option<&str>) -> String {
        let why = match self {
            Self::Missing => String::from("no --ack given"),
            Self::Unknown { read } => format!("R{read} is no charter read"),
            Self::OtherWorker {
                read,
                issued_to,
                caller,
            } => format!("R{read} was issued to worker {issued_to}, not to {caller}"),
            Self::Compacted { read, at } => format!("compacted at E{at} after R{read}"),
            Self::CharterChanged { read, was, now } => format!(
                "charter changed since R{read} (digest {} to {})",
                short(was),
                short(now)
            ),
            Self::UsedUp { read, used, uses } => format!("R{read} is used: {used} of {uses}"),
        };
        match worker {
            Some(w) => format!("{why}: read `shuyi-crew charter --as {w}` for a new id"),
            None => format!("{why}: read `shuyi-crew charter` for a new id"),
        }
    }
}

/// A digest's first 12 hex digits, without its `sha256:`.
fn short(digest: &str) -> &str {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    hex.get(..12).unwrap_or(hex)
}

/// Whether `worker`'s call quoting `ack` (`R<n>`'s number, `None` when
/// none was given) is accepted, against the journal's `facts`, the
/// charter's digest `now`, and the `uses` a read id has (at least 1: a
/// setting may change the number, never remove the check).
pub fn ack(
    facts: &[Fact<'_>],
    ack: Option<u64>,
    worker: &str,
    now: &str,
    uses: u32,
) -> Result<Accepted, Refusal> {
    let uses = uses.max(1);
    let read = ack.ok_or(Refusal::Missing)?;
    let Some((issued_to, digest)) = facts.iter().find_map(|f| match *f {
        Fact::Read { n, worker, digest } if n == read => Some((worker, digest)),
        _ => None,
    }) else {
        return Err(Refusal::Unknown { read });
    };
    if issued_to != worker {
        return Err(Refusal::OtherWorker {
            read,
            issued_to: issued_to.into(),
            caller: worker.into(),
        });
    }
    if let Some(at) = facts.iter().find_map(|f| match *f {
        Fact::Compacted { n, worker: w } if n > read && w == worker => Some(n),
        _ => None,
    }) {
        return Err(Refusal::Compacted { read, at });
    }
    if digest != now {
        return Err(Refusal::CharterChanged {
            read,
            was: digest.into(),
            now: now.into(),
        });
    }
    let acks = facts
        .iter()
        .filter(|f| matches!(**f, Fact::Ack { read: r, .. } if r == read))
        .count();
    let made = u32::try_from(acks).unwrap_or(u32::MAX);
    if made >= uses {
        return Err(Refusal::UsedUp {
            read,
            used: made,
            uses,
        });
    }
    Ok(Accepted {
        read,
        left: uses - made - 1,
        uses,
    })
}

/// `R<n>`'s number, or `None` when `text` isn't one.
pub fn read_number(text: &str) -> Option<u64> {
    let digits = text.strip_prefix('R')?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    const D: &str = "sha256:aaaaaaaaaaaaaaaaaaaa";
    const D2: &str = "sha256:bbbbbbbbbbbbbbbbbbbb";

    fn read(n: u64, worker: &str) -> Fact<'_> {
        Fact::Read {
            n,
            worker,
            digest: D,
        }
    }

    /// The refusal `ack` gives, failing the test when it accepts.
    fn refused(facts: &[Fact<'_>], quoted: Option<u64>, worker: &str, now: &str) -> Refusal {
        match ack(facts, quoted, worker, now, 25) {
            Ok(a) => panic!("accepted: {a:?}"),
            Err(r) => r,
        }
    }

    /// One refusal case: the journal, the id quoted, the caller, the
    /// digest now, then the cause and the message's evidence.
    type Case<'a> = (
        Vec<Fact<'a>>,
        Option<u64>,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
    );

    #[test]
    fn a_fresh_read_is_accepted_and_counts_down() {
        let facts = [read(3, "w1")];
        assert_eq!(
            ack(&facts, Some(3), "w1", D, 25),
            Ok(Accepted {
                read: 3,
                left: 24,
                uses: 25
            })
        );
        let mut facts = vec![read(3, "w1")];
        facts.extend((0..24).map(|i| Fact::Ack { n: 4 + i, read: 3 }));
        assert_eq!(ack(&facts, Some(3), "w1", D, 25).map(|a| a.left), Ok(0));
    }

    #[test]
    fn the_26th_call_is_refused() {
        let mut facts: Vec<Fact<'_>> = vec![read(1, "w1")];
        facts.extend((0..25).map(|i| Fact::Ack { n: 2 + i, read: 1 }));
        let refusal = refused(&facts, Some(1), "w1", D);
        assert_eq!(
            refusal,
            Refusal::UsedUp {
                read: 1,
                used: 25,
                uses: 25
            }
        );
        assert_eq!(
            refusal.message(),
            "R1 is used: 25 of 25: read `shuyi-crew charter` for a new id"
        );
        assert_eq!(refusal.cause(), "used-up");
        // Another read's uses count nothing against this one.
        let other: Vec<Fact<'_>> = (0..30).map(|i| Fact::Ack { n: 9 + i, read: 8 }).collect();
        let mut facts = vec![read(1, "w1"), read(8, "w1")];
        facts.extend(other);
        assert!(ack(&facts, Some(1), "w1", D, 25).is_ok());
    }

    #[test]
    fn each_cause_has_its_own_message() {
        let cases: [Case<'_>; 5] = [
            (vec![], None, "w1", D, "missing", "no --ack given"),
            (
                vec![read(1, "w1")],
                Some(2),
                "w1",
                D,
                "unknown",
                "R2 is no charter read",
            ),
            (
                vec![read(1, "w2")],
                Some(1),
                "w1",
                D,
                "other-worker",
                "R1 was issued to worker w2, not to w1",
            ),
            (
                vec![read(1, "w1"), Fact::Compacted { n: 4, worker: "w1" }],
                Some(1),
                "w1",
                D,
                "compacted",
                "compacted at E4 after R1",
            ),
            (
                vec![read(1, "w1")],
                Some(1),
                "w1",
                D2,
                "charter-changed",
                "charter changed since R1 (digest aaaaaaaaaaaa to bbbbbbbbbbbb)",
            ),
        ];
        for (facts, quoted, worker, now, cause, why) in cases {
            let refusal = refused(&facts, quoted, worker, now);
            assert_eq!(refusal.cause(), cause);
            assert_eq!(
                refusal.message(),
                format!("{why}: read `shuyi-crew charter` for a new id")
            );
        }
    }

    #[test]
    fn a_call_made_as_a_worker_is_told_to_read_as_it() {
        let refusal = Refusal::Compacted { read: 3, at: 7 };
        assert_eq!(
            refusal.message_as(Some("w1")),
            "compacted at E7 after R3: read `shuyi-crew charter --as w1` for a new id"
        );
        assert_eq!(refusal.message_as(None), refusal.message());
    }

    #[test]
    fn another_workers_compaction_or_an_earlier_one_expires_nothing() {
        let facts = [
            Fact::Compacted { n: 1, worker: "w1" },
            read(2, "w1"),
            Fact::Compacted { n: 3, worker: "w2" },
        ];
        assert!(ack(&facts, Some(2), "w1", D, 25).is_ok());
    }

    #[test]
    fn a_setting_of_zero_still_checks() {
        let facts = [read(1, "w1"), Fact::Ack { n: 2, read: 1 }];
        assert!(ack(&facts, Some(1), "w1", D, 0).is_err());
        assert_eq!(
            ack(&[read(1, "w1")], Some(1), "w1", D, 0).map(|a| a.left),
            Ok(0)
        );
    }

    #[test]
    fn a_read_id_is_r_and_a_number() {
        assert_eq!(read_number("R12"), Some(12));
        for bad in ["", "R", "R0", "R012", "E12", "R1x", "r12"] {
            assert_eq!(read_number(bad), None, "{bad}");
        }
    }
}
