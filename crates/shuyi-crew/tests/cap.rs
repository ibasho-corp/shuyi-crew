//! The cap weighs committed memory against the commit limit beside resident
//! memory against free memory (ticket 0220), on given figures.

use shuyi_crew::cap::{Bound, Resource, SessionNeed, building_sessions, run_cap};
use shuyi_crew::cap_report;
use shuyi_crew::machine::Measures;

/// Ticket 0187's reading of 2026-12-24, no worker running
/// (`docs/research/0187-worker-memory.md`); the disk is made up.
const READ: Measures = Measures {
    cores: 24,
    memory_mib: 37098,
    disk_mib: 512_000,
    commit_mib: Some(56885),
};

/// What that record works out for one worker of this repository.
const NEED: SessionNeed = SessionNeed {
    cores: 2,
    memory_mib: 5888,
    disk_mib: 10240,
    commit_mib: Some(12288),
};

#[test]
fn six_fit_in_the_free_memory_and_four_under_the_commit_limit() {
    let fit = building_sessions(READ, NEED);
    assert_eq!(fit.shares[1].fits, 6, "{fit:?}");
    assert_eq!(fit.commit.map(|s| s.fits), Some(4), "{fit:?}");
    let cap = run_cap(None, fit);
    assert_eq!((cap.cap, cap.bound), (4, Bound::Machine(Resource::Commit)));
    assert_eq!(
        cap_report(&cap),
        "agents:   no count given (--agents <n>)
building: 4 sessions fit at once
  cores   24 / 2 a session = 12
  memory  37098 MiB free / 5888 MiB a session = 6
  disk    512000 MiB free / 10240 MiB a session = 50
  commit  56885 MiB free / 12288 MiB a session = 4
cap:      4: what the machine fits; commit binds
jobs:     6 a building session at the cap (24 cores / 4)
"
    );
}

/// Without `commit_mib`, whatever the room, and without a limit to read,
/// the cap and its report are what they were before the ticket.
#[test]
fn without_the_field_or_the_limit_the_cap_and_its_report_are_as_before() {
    let unset = SessionNeed {
        commit_mib: None,
        ..NEED
    };
    let no_room = Measures {
        commit_mib: Some(0),
        ..READ
    };
    let no_limit = Measures {
        commit_mib: None,
        ..READ
    };
    for (machine, need) in [(READ, unset), (no_room, unset), (no_limit, NEED)] {
        let cap = run_cap(None, building_sessions(machine, need));
        assert_eq!((cap.cap, cap.bound), (6, Bound::Machine(Resource::Memory)));
        assert_eq!(
            cap_report(&cap),
            "agents:   no count given (--agents <n>)
building: 6 sessions fit at once
  cores   24 / 2 a session = 12
  memory  37098 MiB free / 5888 MiB a session = 6
  disk    512000 MiB free / 10240 MiB a session = 50
cap:      6: what the machine fits; memory binds
jobs:     4 a building session at the cap (24 cores / 6)
"
        );
    }
}
