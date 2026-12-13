//! Shuyi Crew's own repository checks, run with `cargo xtask <task>`.
//!
//! `ticket-lint` ([`ticket_lint`]) reads `tickets/open/` and
//! `tickets/done/` and fails on a ticket whose frontmatter or blockers are
//! wrong (ticket 0001), or, on a PR, whose new id isn't reserved for it
//! (ticket 0032). `next-id` ([`ids`]) gives and reserves the next ticket
//! id.

pub mod ids;
pub mod ticket_lint;
