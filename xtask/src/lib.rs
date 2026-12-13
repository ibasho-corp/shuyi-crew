//! Shuyi Crew's own repository checks, run with `cargo xtask <task>`.
//!
//! The one task so far is `ticket-lint` ([`ticket_lint`]): it reads
//! `tickets/open/` and `tickets/done/` and fails on a ticket whose
//! frontmatter or blockers are wrong (ticket 0001).

pub mod ticket_lint;
