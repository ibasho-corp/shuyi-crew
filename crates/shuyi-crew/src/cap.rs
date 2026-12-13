//! A run's agent cap: the lower of the user's agent count and how many
//! building sessions the machine fits.
//!
//! The two limits are counted apart. An agent is any session of the run,
//! read-only ones included; a building session is a worker with its own
//! worktree and `target/`, running the project's build, and the machine
//! bounds those by its cores, its free memory and its free disk. The
//! arithmetic is in integers only, so the numbers handed to the planner
//! (`shuyi-crew-plan`, which takes no float) are plain `u32`s.

use crate::machine::Measures;

/// What one building session needs. A project sets it under `session` in
/// its `shuyi-crew.ron` ([`SessionNeed::DEFAULT`] when it doesn't).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionNeed {
    /// Logical cores, at least 1.
    pub cores: u32,
    /// Memory, in MiB, at least 1.
    pub memory_mib: u64,
    /// Disk for its worktree and `target/`, in MiB, at least 1.
    pub disk_mib: u64,
}

impl SessionNeed {
    /// The need of a project that sets none: two cores, 4 GiB of memory,
    /// 10 GiB of disk (a mid-sized Rust workspace's `target/`).
    pub const DEFAULT: Self = Self {
        cores: 2,
        memory_mib: 4 * 1024,
        disk_mib: 10 * 1024,
    };

    /// The need, or an error naming the field that is 0 (a session that
    /// needs none of a resource would make that resource unbounded).
    pub fn new(cores: u32, memory_mib: u64, disk_mib: u64) -> Result<Self, ZeroNeed> {
        for (field, value) in [
            ("cores", u64::from(cores)),
            ("memory_mib", memory_mib),
            ("disk_mib", disk_mib),
        ] {
            if value == 0 {
                return Err(ZeroNeed { field });
            }
        }
        Ok(Self {
            cores,
            memory_mib,
            disk_mib,
        })
    }
}

/// A [`SessionNeed`] with a 0 in it: which field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZeroNeed {
    /// The field under `session` that is 0 (`memory_mib`).
    pub field: &'static str,
}

impl ZeroNeed {
    /// Why the field is refused, without its name.
    pub const WHY: &'static str = "is 0; a session needs at least 1";
}

impl std::fmt::Display for ZeroNeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "`session.{}` {}", self.field, Self::WHY)
    }
}

impl Default for SessionNeed {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A resource of the machine that bounds the building sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    /// Logical cores.
    Cores,
    /// Free memory.
    Memory,
    /// Free disk on the worktrees' volume.
    Disk,
}

impl Resource {
    /// The resource's name, as the program prints it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cores => "cores",
            Self::Memory => "memory",
            Self::Disk => "disk",
        }
    }
}

/// How many building sessions one resource fits: what the machine has of
/// it, what a session needs, and the quotient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    /// The resource.
    pub resource: Resource,
    /// What the machine has of it (cores, or MiB).
    pub has: u64,
    /// What one session needs of it.
    pub needs: u64,
    /// `has / needs`, rounded down.
    pub fits: u32,
}

/// How many building sessions the machine fits, and which resource binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    /// Each resource's share, cores, memory, disk in that order.
    pub shares: [Share; 3],
    /// The lowest share's count: the sessions that fit.
    pub sessions: u32,
    /// The resource that gives that count (the first, on a tie).
    pub bound: Resource,
}

/// How many building sessions `machine` fits at `need` each.
pub fn building_sessions(machine: Measures, need: SessionNeed) -> Fit {
    let share = |resource, has: u64, needs: u64| Share {
        resource,
        has,
        needs,
        fits: u32::try_from(has / needs.max(1)).unwrap_or(u32::MAX),
    };
    let shares = [
        share(
            Resource::Cores,
            u64::from(machine.cores),
            u64::from(need.cores),
        ),
        share(Resource::Memory, machine.memory_mib, need.memory_mib),
        share(Resource::Disk, machine.disk_mib, need.disk_mib),
    ];
    let lowest = shares
        .iter()
        .min_by_key(|s| s.fits)
        .copied()
        .unwrap_or(shares[0]);
    Fit {
        shares,
        sessions: lowest.fits,
        bound: lowest.resource,
    }
}

/// Which limit gives a run its cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// The user's agent count is the lower (or the two are equal).
    Agents,
    /// The machine's building sessions are the lower, bound by this
    /// resource.
    Machine(Resource),
}

/// A run's cap and where it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    /// The agent count the user gave, if any.
    pub agents: Option<u32>,
    /// The building sessions the machine fits.
    pub fit: Fit,
    /// The cap: the lower of the two.
    pub cap: u32,
    /// Which of the two it is.
    pub bound: Bound,
}

/// The run's cap: the lower of `agents` (the user's count; none means no
/// limit of the user's) and the building sessions the machine fits.
///
/// It is 0 only when the machine fits no building session or the user
/// gave 0 agents.
pub fn run_cap(agents: Option<u32>, fit: Fit) -> Cap {
    let (cap, bound) = match agents {
        Some(n) if n <= fit.sessions => (n, Bound::Agents),
        _ => (fit.sessions, Bound::Machine(fit.bound)),
    };
    Cap {
        agents,
        fit,
        cap,
        bound,
    }
}

/// The cores each building session's build gets when `sessions` build at
/// once: the machine's cores divided among them, rounded down, and never
/// less than 1. With one session (or none counted), all of them.
pub fn jobs_per_session(cores: u32, sessions: u32) -> u32 {
    (cores / sessions.max(1)).max(1)
}

/// `command` with its `{jobs}` placeholder replaced by `jobs`: how a
/// session's build command from `shuyi-crew.ron` gets its share of the
/// cores (`cargo build --jobs {jobs}` for a Rust project).
pub fn with_jobs(command: &str, jobs: u32) -> String {
    command.replace("{jobs}", &jobs.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16 cores, 64 GiB free, 200 GiB of disk: 8 sessions by cores, 16 by
    /// memory, 20 by disk at the default need.
    const BIG: Measures = Measures {
        cores: 16,
        memory_mib: 64 * 1024,
        disk_mib: 200 * 1024,
    };

    const NEED: SessionNeed = SessionNeed::DEFAULT;

    #[test]
    fn cores_bind() {
        let fit = building_sessions(BIG, NEED);
        assert_eq!((fit.sessions, fit.bound), (8, Resource::Cores));
        assert_eq!(fit.shares.map(|s| s.fits), [8, 16, 20]);
    }

    #[test]
    fn memory_binds() {
        let m = Measures {
            memory_mib: 12 * 1024,
            ..BIG
        };
        let fit = building_sessions(m, NEED);
        assert_eq!((fit.sessions, fit.bound), (3, Resource::Memory));
    }

    #[test]
    fn disk_binds() {
        let m = Measures {
            disk_mib: 25 * 1024,
            ..BIG
        };
        let fit = building_sessions(m, NEED);
        assert_eq!((fit.sessions, fit.bound), (2, Resource::Disk));
    }

    #[test]
    fn each_limit_at_its_edge() {
        // One MiB short of a second session, then exactly two.
        for (resource, short, exact) in [
            (
                Resource::Cores,
                Measures { cores: 3, ..BIG },
                Measures { cores: 4, ..BIG },
            ),
            (
                Resource::Memory,
                Measures {
                    memory_mib: 2 * 4096 - 1,
                    ..BIG
                },
                Measures {
                    memory_mib: 2 * 4096,
                    ..BIG
                },
            ),
            (
                Resource::Disk,
                Measures {
                    disk_mib: 2 * 10240 - 1,
                    ..BIG
                },
                Measures {
                    disk_mib: 2 * 10240,
                    ..BIG
                },
            ),
        ] {
            let fit = building_sessions(short, NEED);
            assert_eq!(
                (fit.sessions, fit.bound),
                (1, resource),
                "{resource:?} short"
            );
            let fit = building_sessions(exact, NEED);
            assert_eq!(
                (fit.sessions, fit.bound),
                (2, resource),
                "{resource:?} exact"
            );
        }
    }

    #[test]
    fn a_machine_below_one_session_fits_none() {
        for m in [
            Measures { cores: 1, ..BIG },
            Measures {
                memory_mib: 4095,
                ..BIG
            },
            Measures {
                disk_mib: 10239,
                ..BIG
            },
        ] {
            let cap = run_cap(Some(4), building_sessions(m, NEED));
            assert_eq!(cap.cap, 0, "{m:?}");
            assert!(matches!(cap.bound, Bound::Machine(_)));
        }
    }

    #[test]
    fn the_users_count_binds_when_lower_or_equal() {
        let fit = building_sessions(BIG, NEED);
        assert_eq!(run_cap(Some(3), fit).cap, 3);
        assert_eq!(run_cap(Some(3), fit).bound, Bound::Agents);
        assert_eq!(run_cap(Some(8), fit).bound, Bound::Agents);
        assert_eq!(run_cap(Some(9), fit).cap, 8);
        assert_eq!(run_cap(Some(9), fit).bound, Bound::Machine(Resource::Cores));
    }

    #[test]
    fn without_a_count_the_machine_binds() {
        let cap = run_cap(None, building_sessions(BIG, NEED));
        assert_eq!((cap.cap, cap.bound), (8, Bound::Machine(Resource::Cores)));
    }

    #[test]
    fn the_cap_is_never_zero_on_a_machine_that_builds_one_session() {
        let one = Measures {
            cores: 2,
            memory_mib: 4096,
            disk_mib: 10240,
        };
        let fit = building_sessions(one, NEED);
        assert_eq!(fit.sessions, 1);
        for agents in [None, Some(1), Some(2), Some(u32::MAX)] {
            assert_eq!(run_cap(agents, fit).cap, 1, "{agents:?}");
        }
    }

    #[test]
    fn huge_measures_saturate_instead_of_wrapping() {
        let m = Measures {
            cores: u32::MAX,
            memory_mib: u64::MAX,
            disk_mib: u64::MAX,
        };
        let need = SessionNeed::new(1, 1, 1).unwrap_or_else(|e| panic!("{e}"));
        let fit = building_sessions(m, need);
        assert_eq!(fit.sessions, u32::MAX);
    }

    #[test]
    fn a_need_of_zero_is_refused_by_name() {
        let e = SessionNeed::new(2, 0, 1)
            .err()
            .map_or_else(String::new, |e| e.to_string());
        assert!(e.contains("session.memory_mib"), "{e}");
        assert_eq!(
            SessionNeed::new(1, 1, 0),
            Err(ZeroNeed { field: "disk_mib" })
        );
        assert!(SessionNeed::new(0, 1, 1).is_err());
        assert!(SessionNeed::new(1, 1, 0).is_err());
        assert_eq!(SessionNeed::new(2, 4096, 10240), Ok(SessionNeed::DEFAULT));
    }

    #[test]
    fn the_cores_are_split_among_the_building_sessions() {
        assert_eq!(jobs_per_session(16, 1), 16);
        assert_eq!(jobs_per_session(16, 0), 16);
        assert_eq!(jobs_per_session(16, 4), 4);
        assert_eq!(jobs_per_session(16, 5), 3);
        assert_eq!(jobs_per_session(16, 10), 1);
        assert_eq!(jobs_per_session(4, 10), 1);
    }

    #[test]
    fn the_jobs_placeholder_is_filled() {
        assert_eq!(
            with_jobs("cargo build --jobs {jobs}", 3),
            "cargo build --jobs 3"
        );
        assert_eq!(with_jobs("make", 3), "make");
    }
}
