//! Shuyi Crew's program side: what reads the machine and the project. The
//! `shuyi-crew` binary is its command line; the planner, which only
//! decides, is `shuyi-crew-plan`.

pub mod allowlist;
pub mod announce;
pub mod answers;
pub mod cap;
pub mod changed;
pub mod claude_settings;
pub mod conduct;
pub mod deadline;
pub mod fix;
pub mod game;
pub mod gates;
pub mod git;
pub mod harness;
pub mod ids;
pub mod machine;
pub mod need;
pub mod pinned;
pub mod pr_size;
pub mod process;
pub mod refs;
pub mod roles;
pub mod secret;
pub mod tickets;
pub mod usage;
pub mod wave;

use cap::{Bound, Cap, jobs_per_session, reset_words, window_words};
use std::fmt::Write as _;

/// `shuyi-crew cap`'s report: both limits, the cap, why the lower one is
/// lower, and each building session's share of the cores at the cap.
pub fn cap_report(cap: &Cap) -> String {
    let mut out = String::new();
    let fit = &cap.fit;
    let _ = match cap.agents {
        Some(n) => writeln!(out, "agents:   {n} (the count you gave)"),
        None => writeln!(out, "agents:   no count given (--agents <n>)"),
    };
    let _ = writeln!(out, "building: {} sessions fit at once", fit.sessions);
    for s in fit.all() {
        let (has, unit) = if s.resource == cap::Resource::Cores {
            ("", "")
        } else {
            (" free", " MiB")
        };
        let held = match s.held {
            0 => String::new(),
            n => format!(" + {n}{unit} the running workers hold"),
        };
        let _ = writeln!(
            out,
            "  {:<7} {}{unit}{has}{held} / {}{unit} a session = {}",
            s.resource.name(),
            s.has - s.held.min(s.has),
            s.needs,
            s.fits
        );
    }
    if let Some(usage) = &cap.usage {
        for w in usage.windows.iter().flatten() {
            let _ = writeln!(
                out,
                "usage:    {} (read {} ago)",
                window_words(usage, w),
                reset_words(usage.age())
            );
        }
    }
    let _ = match (cap.bound, cap.agents) {
        _ if cap.cap == 0 && fit.sessions == 0 => writeln!(
            out,
            "cap:      0: the machine can't build one session; {} is short",
            fit.bound.name()
        ),
        (Bound::Agents, Some(n)) if n == fit.sessions => writeln!(
            out,
            "cap:      {}: your count and the machine's are equal",
            cap.cap
        ),
        (Bound::Agents, _) => writeln!(
            out,
            "cap:      {}: your count is lower than the {} sessions the machine fits",
            cap.cap, fit.sessions
        ),
        (Bound::Machine(r), Some(n)) => writeln!(
            out,
            "cap:      {}: the machine fits fewer building sessions than your {n} agents; {} binds",
            cap.cap,
            r.name()
        ),
        (Bound::Usage(_), _) => writeln!(
            out,
            "cap:      {}: {}",
            cap.cap,
            cap::why(cap).unwrap_or_default()
        ),
        (Bound::Machine(r), None) => writeln!(
            out,
            "cap:      {}: what the machine fits; {} binds",
            cap.cap,
            r.name()
        ),
    };
    if cap.cap > 0 {
        let cores = fit.shares[0].has;
        let cores = u32::try_from(cores).unwrap_or(u32::MAX);
        let _ = writeln!(
            out,
            "jobs:     {} a building session at the cap ({cores} cores / {})",
            jobs_per_session(cores, cap.cap),
            cap.cap
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cap::{SessionNeed, building_sessions, run_cap};
    use machine::Measures;

    const M: Measures = Measures {
        cores: 16,
        memory_mib: 64 * 1024,
        disk_mib: 25 * 1024,
        commit_mib: None,
    };

    #[test]
    fn the_report_names_the_binding_limit() {
        let fit = building_sessions(M, SessionNeed::DEFAULT);
        let r = cap_report(&run_cap(Some(5), fit));
        assert!(r.contains("cap:      2:"), "{r}");
        assert!(r.contains("disk binds"), "{r}");
        assert!(r.contains("jobs:     8 "), "{r}");

        let r = cap_report(&run_cap(Some(1), fit));
        assert!(r.contains("cap:      1: your count is lower"), "{r}");
    }

    #[test]
    fn the_report_says_what_the_running_workers_hold_beside_what_is_free() {
        let held = cap::Held {
            memory_mib: 1024,
            ..cap::Held::default()
        };
        let fit = cap::building_sessions_beside(M, &[held], SessionNeed::DEFAULT);
        let r = cap_report(&run_cap(None, fit));
        assert!(
            r.contains(
                "  memory  65536 MiB free + 1024 MiB the running workers hold / \
                 4096 MiB a session = 16\n"
            ),
            "{r}"
        );
        assert!(r.contains("  disk    25600 MiB free / 10240 MiB"), "{r}");
    }

    #[test]
    fn the_report_says_when_nothing_fits() {
        let m = Measures { cores: 1, ..M };
        let r = cap_report(&run_cap(
            Some(3),
            building_sessions(m, SessionNeed::DEFAULT),
        ));
        assert!(r.contains("can't build one session; cores is short"), "{r}");
        assert!(!r.contains("jobs:"), "{r}");
    }
}
