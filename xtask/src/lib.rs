//! Shuyi Crew's own repository checks, run with `cargo xtask <task>`.
//!
//! `ticket-lint` ([`ticket_lint`]) reads `tickets/open/` and
//! `tickets/done/` and fails on a ticket whose frontmatter or blockers are
//! wrong (ticket 0001), or, on a PR, whose new id isn't reserved for it
//! (ticket 0032). `next-id` ([`ids`]) gives and reserves the next ticket
//! id. Both run on Shuyi Crew's own allocator and guard,
//! `shuyi_crew::ids` (ticket 0034), with this repository's kind.
//! The lint also checks `CHANGELOG.md` ([`changelog`]): a released
//! section stays as it was released (ticket 0071), and each entry waits for
//! its release in its ticket's own `changelog/<NNNN>.md`, which `changelog
//! collect` turns into the section (ticket 0206); and the marketplace
//! ([`marketplace`]): it names Studio at the newest release (ticket 0117).
//! `answer-schema` ([`answer_schema`]) checks a project's JSON answer
//! against the schema version it names (ticket 0006). `tickets` ([`tickets`])
//! answers Shuyi Crew for this repository's own tickets (ticket 0022).
//! `crew` ([`crew`]) builds this checkout's own `shuyi-crew` and prints
//! its path or runs it (ticket 0064). `ticket` ([`ticket`]) starts,
//! claims and archives a ticket with the exact git steps (ticket 0027).
//! `copies` ([`copies`]) fails on a tracked file that is a copy of another
//! (ticket 0085). `test-touched` ([`touched`]) runs the tests a change
//! touches, before a push (ticket 0231).

pub mod answer_schema;
pub mod changelog;
pub mod copies;
pub mod crew;
pub mod ids;
pub mod looks;
pub mod marketplace;
pub mod ticket;
pub mod ticket_lint;
pub mod tickets;
pub mod touched;
