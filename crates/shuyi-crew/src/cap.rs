//! A run's agent cap: the lowest of the user's agent count, how many
//! building sessions the machine fits, and the share the harness's usage
//! window leaves (ticket 0050).
//!
//! The two limits are counted apart. An agent is any session of the run,
//! read-only ones included; a building session is a worker with its own
//! worktree and `target/`, running the project's build, and the machine
//! bounds those by its cores, its free memory, its free disk and, where a
//! project says what a session commits, the room under Windows' commit
//! limit (ticket 0220). The arithmetic is in integers only, so the numbers
//! handed to the planner (`shuyi-crew-plan`, which takes no float) are plain
//! `u32`s.

use crate::machine::Measures;
use crate::need::MemoryNeed;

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
    /// Committed memory, in MiB, at least 1 (ticket 0220); `None` when the
    /// project doesn't say, and the commit limit then bounds nothing.
    pub commit_mib: Option<u64>,
}

impl SessionNeed {
    /// The need of a project that sets none: two cores, 4 GiB of memory,
    /// 10 GiB of disk (a mid-sized Rust workspace's `target/`).
    pub const DEFAULT: Self = Self {
        cores: 2,
        memory_mib: 4 * 1024,
        disk_mib: 10 * 1024,
        commit_mib: None,
    };

    /// The need, or an error naming the field that is 0 (a session that
    /// needs none of a resource would make that resource unbounded).
    pub fn new(
        cores: u32,
        memory_mib: u64,
        disk_mib: u64,
        commit_mib: Option<u64>,
    ) -> Result<Self, ZeroNeed> {
        for (field, value) in [
            ("cores", u64::from(cores)),
            ("memory_mib", memory_mib),
            ("disk_mib", disk_mib),
            ("commit_mib", commit_mib.unwrap_or(1)),
        ] {
            if value == 0 {
                return Err(ZeroNeed { field });
            }
        }
        Ok(Self {
            cores,
            memory_mib,
            disk_mib,
            commit_mib,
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
    /// The room under Windows' commit limit (ticket 0220).
    Commit,
}

impl Resource {
    /// The resource's name, as the program prints it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cores => "cores",
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Commit => "commit",
        }
    }

    /// The resource in plain words, for a reader of no table.
    fn words(self) -> &'static str {
        match self {
            Self::Commit => "room for committed memory",
            _ => self.name(),
        }
    }
}

/// How many building sessions one resource fits: what the machine has of
/// it, what a session needs, and the quotient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    /// The resource.
    pub resource: Resource,
    /// What the machine has of it for the run's sessions (cores, or MiB):
    /// what is free, and `held`.
    pub has: u64,
    /// The part of `has` the running workers hold already, each counted up
    /// to one session's need (ticket 0188). None of the cores.
    pub held: u64,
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
    /// The commit limit's share, when the need says what a session commits
    /// and the system has such a limit (ticket 0220).
    pub commit: Option<Share>,
    /// The lowest share's count: the sessions that fit.
    pub sessions: u32,
    /// The resource that gives that count (the first, on a tie).
    pub bound: Resource,
}

impl Fit {
    /// Every share, the commit limit's last when there is one.
    pub fn all(&self) -> impl Iterator<Item = &Share> {
        self.shares.iter().chain(&self.commit)
    }
}

/// What a run that takes a slot holds of the machine already (ticket 0188).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// The resident memory of its processes, in MiB.
    pub memory_mib: u64,
    /// Its worktree's size, in MiB.
    pub disk_mib: u64,
    /// The committed memory of its processes, in MiB: 0 where the system
    /// has no commit limit.
    pub commit_mib: u64,
}

/// How many building sessions `machine` fits at `need` each, with none
/// running.
pub fn building_sessions(machine: Measures, need: SessionNeed) -> Fit {
    building_sessions_beside(machine, &[], need)
}

/// How many building sessions `machine` fits at `need` each, the running
/// ones among them. `machine` is what is free now, which what they hold
/// (`held`, one a run that takes a slot) has lowered already: it is added
/// back, or a running worker would count twice, by its slot and by its
/// memory (ticket 0188). Each adds at most its need: one that holds less
/// keeps the rest set aside, and what one holds past it is no session's.
pub fn building_sessions_beside(machine: Measures, held: &[Held], need: SessionNeed) -> Fit {
    let share = |resource, free: u64, held: u64, needs: u64| {
        let has = free.saturating_add(held);
        Share {
            resource,
            has,
            held,
            needs,
            fits: u32::try_from(has / needs.max(1)).unwrap_or(u32::MAX),
        }
    };
    let back = |of: fn(&Held) -> u64, needs: u64| {
        held.iter()
            .fold(0u64, |sum, h| sum.saturating_add(of(h).min(needs)))
    };
    let shares = [
        share(
            Resource::Cores,
            u64::from(machine.cores),
            0,
            u64::from(need.cores),
        ),
        share(
            Resource::Memory,
            machine.memory_mib,
            back(|h| h.memory_mib, need.memory_mib),
            need.memory_mib,
        ),
        share(
            Resource::Disk,
            machine.disk_mib,
            back(|h| h.disk_mib, need.disk_mib),
            need.disk_mib,
        ),
    ];
    let commit = machine
        .commit_mib
        .zip(need.commit_mib)
        .map(|(room, needs)| {
            let held = back(|h| h.commit_mib, needs);
            share(Resource::Commit, room, held, needs)
        });
    let lowest = shares
        .iter()
        .chain(&commit)
        .min_by_key(|s| s.fits)
        .copied()
        .unwrap_or(shares[0]);
    Fit {
        shares,
        commit,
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
    /// The share a usage window leaves is lower than both (ticket 0050).
    Usage(Window),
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
    /// Which of them it is.
    pub bound: Bound,
    /// The usage reading in force, if one ([`with_usage`]).
    pub usage: Option<Usage>,
    /// The memory a session needs, and whose number that is (ticket 0189),
    /// where the caller chose it.
    pub memory: Option<MemoryNeed>,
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
        usage: None,
        memory: None,
    }
}

/// A harness's usage window (ticket 0050).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowKind {
    /// The five-hour window.
    FiveHour,
    /// The seven-day window: the week's.
    SevenDay,
}

impl WindowKind {
    /// Both, in the order they are read and printed.
    pub const ALL: [Self; 2] = [Self::FiveHour, Self::SevenDay];

    /// Its key in the harness's JSON and in the store's file.
    pub fn key(self) -> &'static str {
        match self {
            Self::FiveHour => "five_hour",
            Self::SevenDay => "seven_day",
        }
    }

    /// The window by its key.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// The window in plain words.
    pub fn words(self) -> &'static str {
        match self {
            Self::FiveHour => "the five-hour usage",
            Self::SevenDay => "this week's usage",
        }
    }
}

/// One window as a harness reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// Which window.
    pub kind: WindowKind,
    /// The percentage used, a whole number from 0 to 100 ([`percent`]).
    pub used: u32,
    /// When the window resets, in seconds since the Unix epoch.
    pub resets_at: u64,
}

/// The last reading of the harness's usage windows: what `shuyi-crew usage
/// record` keeps (ticket 0050).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageReading {
    /// When it was recorded, in seconds since the Unix epoch.
    pub recorded_at: u64,
    /// The windows read, at most one of each kind.
    pub windows: Vec<Window>,
}

/// A reading under 100% counts for this long after it was recorded.
pub const FRESH_SECONDS: u64 = 30 * 60;

/// The usage reading in force when a cap was made: its windows that
/// count, by kind, and the times to word them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// When the cap was made, in seconds since the Unix epoch.
    pub now: u64,
    /// When the reading was recorded.
    pub recorded_at: u64,
    /// The five-hour window and the seven-day one, each when it counts.
    pub windows: [Option<Window>; 2],
}

impl Usage {
    /// The reading's age, in seconds.
    pub fn age(&self) -> u64 {
        self.now.saturating_sub(self.recorded_at)
    }

    /// The seconds until `window` resets.
    pub fn resets_in(&self, window: &Window) -> u64 {
        window.resets_at.saturating_sub(self.now)
    }
}

impl UsageReading {
    /// Whether `window` of this reading counts at `now`: only before it
    /// resets; then always when it is at 100%, and otherwise while the
    /// reading is under [`FRESH_SECONDS`] old.
    pub fn counts(&self, window: &Window, now: u64) -> bool {
        now < window.resets_at
            && (window.used >= 100 || now.saturating_sub(self.recorded_at) < FRESH_SECONDS)
    }

    /// The reading in force at `now`, or `None` when no window counts.
    pub fn in_force(&self, now: u64) -> Option<Usage> {
        let mut windows = [None, None];
        for w in &self.windows {
            if self.counts(w, now) {
                let slot = usize::from(w.kind == WindowKind::SevenDay);
                windows[slot] = Some(*w);
            }
        }
        windows.iter().any(Option::is_some).then_some(Usage {
            now,
            recorded_at: self.recorded_at,
            windows,
        })
    }
}

/// The building sessions a window at `used` percent leaves of the
/// machine's `fit`: no bound under 50; from 50 to 99, `fit * (100 - used)
/// / 50` rounded down and at least 1; at 100, none.
pub fn window_share(fit: u32, used: u32) -> Option<u32> {
    match used {
        0..50 => None,
        50..100 => {
            let share = u64::from(fit) * u64::from(100 - used) / 50;
            Some(u32::try_from(share).unwrap_or(u32::MAX).max(1))
        }
        _ => Some(0),
    }
}

/// `cap` bounded by the usage `reading` too, at `now` (seconds since the
/// Unix epoch): the lowest of the machine's fit, each window's share and
/// the user's count. The lower window binds, the weekly one on a tie; on
/// a tie with the machine or the user's count, those bind. A reading of
/// which no window counts leaves `cap` as it is.
pub fn with_usage(mut cap: Cap, reading: Option<&UsageReading>, now: u64) -> Cap {
    let Some(usage) = reading.and_then(|r| r.in_force(now)) else {
        return cap;
    };
    cap.usage = Some(usage);
    let mut lowest: Option<(u32, Window)> = None;
    for w in usage.windows.iter().flatten() {
        if let Some(share) = window_share(cap.fit.sessions, w.used)
            && lowest.is_none_or(|(low, _)| share <= low)
        {
            lowest = Some((share, *w));
        }
    }
    if let Some((share, w)) = lowest
        && share < cap.cap
    {
        cap.cap = share;
        cap.bound = Bound::Usage(w);
    }
    cap
}

/// `seconds` until a reset, in plain words: `2 days`, `4h10m`, `12m`.
pub fn reset_words(seconds: u64) -> String {
    let (d, h, m) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);
    if d > 0 {
        format!("{d} day{}", if d == 1 { "" } else { "s" })
    } else if h > 0 {
        format!("{h}h{m:02}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        "under a minute".to_owned()
    }
}

/// The plain words of one window: `80% of this week's usage used, resets
/// in 2 days`.
pub fn window_words(usage: &Usage, window: &Window) -> String {
    format!(
        "{}% of {} used, resets in {}",
        window.used,
        window.kind.words(),
        reset_words(usage.resets_in(window))
    )
}

/// Why the cap is what it is, in plain words with no id, path or code:
/// `None` when no usage reading is in force, so a cap without one reads as
/// before.
pub fn why(cap: &Cap) -> Option<String> {
    let usage = cap.usage?;
    Some(match cap.bound {
        Bound::Usage(w) if cap.cap == 0 => format!(
            "paused: {} is used up, resets in {}",
            w.kind.words(),
            reset_words(usage.resets_in(&w))
        ),
        Bound::Usage(w) => format!("slowing down: {}", window_words(&usage, &w)),
        Bound::Machine(r) if cap.cap == 0 => {
            format!(
                "the machine can't build one session; its {} is short",
                r.words()
            )
        }
        Bound::Machine(r) => format!("what this machine fits; its {} binds", r.words()),
        Bound::Agents => "the count you gave".to_owned(),
    })
}

/// A JSON number's text as a whole percentage, without a float: its
/// digits before the point, plus one if a nonzero digit follows, clamped
/// to 0..=100. `None` for text that isn't a number.
pub fn percent(text: &str) -> Option<u32> {
    let text = text.trim();
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], Some(&text[i + 1..])),
        None => (text, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((int, frac)) => (int, frac),
        None => (mantissa, ""),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || (mantissa.contains('.') && !digits(frac)) {
        return None;
    }
    let shift: i64 = match exponent {
        None => 0,
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if !digits(unsigned) {
                return None;
            }
            let n: i64 = unsigned.parse().unwrap_or(i64::MAX / 2).min(1_000);
            if e.starts_with('-') { -n } else { n }
        }
    };
    let all: Vec<u8> = int.bytes().chain(frac.bytes()).collect();
    // The point sits after `point` of `all`'s digits.
    let point = i64::try_from(int.len()).unwrap_or(i64::MAX / 2) + shift;
    let mut whole: u64 = 0;
    let mut rest_nonzero = false;
    for (i, &b) in all.iter().enumerate() {
        let i = i64::try_from(i).unwrap_or(i64::MAX);
        if i < point {
            whole = whole.saturating_mul(10).saturating_add(u64::from(b - b'0'));
        } else if b != b'0' {
            rest_nonzero = true;
        }
    }
    // Digits the exponent moves past the text's own are zeros.
    let len = i64::try_from(all.len()).unwrap_or(i64::MAX);
    for _ in len..point.min(len + 4) {
        whole = whole.saturating_mul(10);
    }
    if negative {
        return Some(0);
    }
    let whole = whole.saturating_add(u64::from(rest_nonzero));
    Some(u32::try_from(whole.min(100)).unwrap_or(100))
}

/// The cores each building session's build gets when `sessions` build at
/// once: the machine's cores divided among them, rounded down, and never
/// less than 2, or the cores where there are fewer (ticket 0229). With one
/// session (or none counted), all of them.
pub fn jobs_per_session(cores: u32, sessions: u32) -> u32 {
    (cores / sessions.max(1)).max(cores.clamp(1, 2))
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

    /// Ticket 0188: 4 workers hold 3 GiB each and 21 GiB is free, at a
    /// need of 4 GiB.
    #[test]
    fn what_the_running_workers_hold_is_added_back_up_to_their_need() {
        let free = Measures {
            cores: 64,
            memory_mib: 21 * 1024,
            disk_mib: 1024 * 1024,
            commit_mib: None,
        };
        let memory = |gib: u64| Held {
            memory_mib: gib * 1024,
            ..Held::default()
        };
        let fit = building_sessions_beside(free, &[memory(3); 4], NEED);
        assert_eq!((fit.sessions, fit.bound), (8, Resource::Memory));
        assert_eq!(
            (fit.shares[1].has, fit.shares[1].held),
            (33 * 1024, 12 * 1024)
        );
        // At the need, and past it: only the need comes back.
        for gib in [4, 5, 60] {
            let fit = building_sessions_beside(free, &[memory(gib); 4], NEED);
            assert_eq!(fit.shares[1].has, 37 * 1024, "{gib}");
        }
        // Nothing held, and nobody running: today's answer.
        assert_eq!(
            building_sessions_beside(free, &[Held::default(); 4], NEED),
            building_sessions(free, NEED)
        );
        // Huge figures saturate.
        let huge = Held {
            memory_mib: u64::MAX,
            disk_mib: u64::MAX,
            commit_mib: u64::MAX,
        };
        let need = SessionNeed {
            memory_mib: u64::MAX,
            ..NEED
        };
        assert_eq!(
            building_sessions_beside(free, &[huge; 3], need).shares[1].fits,
            1
        );
    }

    /// Guard of ticket 0188: whatever the need and however much is free, a
    /// worker that takes memory or disk up to its need never moves the cap.
    #[test]
    fn a_worker_taking_up_to_its_need_never_moves_the_cap() {
        for need in [1, 3, 7, 10] {
            for free in 0..45 {
                for workers in 1..4usize {
                    let fit = |taken: u64| {
                        let all = taken * workers as u64;
                        let held = Held {
                            memory_mib: taken,
                            disk_mib: taken,
                            commit_mib: taken,
                        };
                        building_sessions_beside(
                            Measures {
                                cores: 1000,
                                memory_mib: 30 + free - all,
                                disk_mib: 30 + free - all,
                                commit_mib: Some(30 + free - all),
                            },
                            &vec![held; workers],
                            SessionNeed {
                                cores: 1,
                                memory_mib: need,
                                disk_mib: need,
                                commit_mib: Some(need),
                            },
                        )
                    };
                    let fits = |fit: &Fit| fit.all().map(|s| s.fits).collect::<Vec<_>>();
                    let before = fit(0);
                    assert_eq!(fits(&before).len(), 4);
                    for taken in 1..=need {
                        let after = fit(taken);
                        assert_eq!(
                            fits(&after),
                            fits(&before),
                            "need {need}, free {free}, {workers} hold {taken}"
                        );
                        assert_eq!(after.sessions, before.sessions);
                    }
                }
            }
        }
    }

    /// 16 cores, 64 GiB free, 200 GiB of disk: 8 sessions by cores, 16 by
    /// memory, 20 by disk at the default need.
    const BIG: Measures = Measures {
        cores: 16,
        memory_mib: 64 * 1024,
        disk_mib: 200 * 1024,
        commit_mib: None,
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
            commit_mib: None,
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
            commit_mib: Some(u64::MAX),
        };
        let need = SessionNeed::new(1, 1, 1, Some(1)).unwrap_or_else(|e| panic!("{e}"));
        let fit = building_sessions(m, need);
        assert_eq!(fit.sessions, u32::MAX);
    }

    #[test]
    fn a_need_of_zero_is_refused_by_name() {
        let e = SessionNeed::new(2, 0, 1, None)
            .err()
            .map_or_else(String::new, |e| e.to_string());
        assert!(e.contains("session.memory_mib"), "{e}");
        assert_eq!(
            SessionNeed::new(1, 1, 0, None),
            Err(ZeroNeed { field: "disk_mib" })
        );
        assert!(SessionNeed::new(0, 1, 1, None).is_err());
        assert!(SessionNeed::new(1, 1, 0, None).is_err());
        assert_eq!(
            SessionNeed::new(2, 4096, 10240, None),
            Ok(SessionNeed::DEFAULT)
        );
    }

    #[test]
    fn the_cores_are_split_among_the_building_sessions() {
        assert_eq!(jobs_per_session(16, 1), 16);
        assert_eq!(jobs_per_session(16, 0), 16);
        assert_eq!(jobs_per_session(16, 4), 4);
        assert_eq!(jobs_per_session(16, 5), 3);
        assert_eq!(jobs_per_session(16, 10), 2);
        assert_eq!(jobs_per_session(4, 10), 2);
        assert_eq!(jobs_per_session(1, 10), 1);
        // Nick's machine, at 0, 1, 4 and 40 runs.
        let shares = [0, 1, 4, 40].map(|runs| jobs_per_session(24, runs));
        assert_eq!(shares, [24, 24, 6, 2]);
    }

    #[test]
    fn the_jobs_placeholder_is_filled() {
        assert_eq!(
            with_jobs("cargo build --jobs {jobs}", 3),
            "cargo build --jobs 3"
        );
        assert_eq!(with_jobs("make", 3), "make");
    }
    /// A fit of `n` sessions, cores binding.
    fn fit_of(n: u32) -> Fit {
        building_sessions(
            Measures {
                cores: 2 * n,
                ..BIG
            },
            NEED,
        )
    }

    const NOW: u64 = 1_800_000_000;
    const HOUR: u64 = 3_600;

    fn window(kind: WindowKind, used: u32) -> Window {
        Window {
            kind,
            used,
            resets_at: NOW + 4 * HOUR,
        }
    }

    /// A reading of `five` and `seven` (percentages; `None` not read),
    /// recorded `age` seconds before [`NOW`].
    fn reading(five: Option<u32>, seven: Option<u32>, age: u64) -> UsageReading {
        UsageReading {
            recorded_at: NOW - age,
            windows: [
                five.map(|u| window(WindowKind::FiveHour, u)),
                seven.map(|u| window(WindowKind::SevenDay, u)),
            ]
            .into_iter()
            .flatten()
            .collect(),
        }
    }

    fn capped(fit: u32, five: Option<u32>, seven: Option<u32>, agents: Option<u32>) -> Cap {
        with_usage(
            run_cap(agents, fit_of(fit)),
            Some(&reading(five, seven, 60)),
            NOW,
        )
    }

    #[test]
    fn the_weekly_window_alone_at_a_fit_of_ten() {
        for (used, cap) in [
            (0, 10),
            (49, 10),
            (50, 10),
            (60, 8),
            (80, 4),
            (90, 2),
            (99, 1),
            (100, 0),
        ] {
            let c = capped(10, None, Some(used), None);
            assert_eq!(c.cap, cap, "used {used}");
            let line = why(&c).unwrap_or_default();
            match used {
                0..=50 => {
                    assert_eq!(c.bound, Bound::Machine(Resource::Cores), "used {used}");
                    assert_eq!(line, "what this machine fits; its cores binds");
                }
                100 => {
                    assert_eq!(c.bound, Bound::Usage(window(WindowKind::SevenDay, 100)));
                    assert_eq!(
                        line,
                        "paused: this week's usage is used up, resets in 4h00m"
                    );
                }
                _ => {
                    assert_eq!(c.bound, Bound::Usage(window(WindowKind::SevenDay, used)));
                    assert_eq!(
                        line,
                        format!("slowing down: {used}% of this week's usage used, resets in 4h00m")
                    );
                }
            }
        }
    }

    /// fit, five-hour, seven-day, agents → cap, bound (`a` agents, `m`
    /// machine, `5` five-hour, `7` seven-day).
    type Row = (u32, Option<u32>, Option<u32>, Option<u32>, u32, char);

    const TABLE: &[Row] = &[
        (10, None, None, None, 10, 'm'),
        (10, Some(80), None, None, 4, '5'),
        (10, Some(80), Some(60), None, 4, '5'),
        (10, Some(60), Some(80), None, 4, '7'),
        // A tie between the windows: the weekly one binds.
        (10, Some(80), Some(80), None, 4, '7'),
        (10, Some(81), Some(80), None, 3, '5'),
        (10, Some(100), Some(20), None, 0, '5'),
        (10, Some(100), Some(100), None, 0, '7'),
        // A tie with the machine: the machine binds.
        (10, None, Some(50), None, 10, 'm'),
        (4, None, Some(50), None, 4, 'm'),
        (1, None, Some(99), None, 1, 'm'),
        // The user's count.
        (10, None, Some(80), Some(3), 3, 'a'),
        (10, None, Some(80), Some(4), 4, 'a'),
        (10, None, Some(80), Some(5), 4, '7'),
        (10, Some(90), Some(80), Some(5), 2, '5'),
        (10, None, Some(100), Some(1), 0, '7'),
        // A machine that fits none stays at none, bound by the machine.
        (0, None, Some(80), None, 0, 'm'),
        (0, Some(100), None, None, 0, 'm'),
        // Fits of other sizes.
        (8, Some(75), None, None, 4, '5'),
        (3, Some(70), None, None, 1, '5'),
        (16, None, Some(97), None, 1, '7'),
        (16, None, Some(51), None, 15, '7'),
    ];

    #[test]
    fn the_golden_cap_table() {
        for &(fit, five, seven, agents, cap, bound) in TABLE {
            let c = capped(fit, five, seven, agents);
            let row = format!("{fit} {five:?} {seven:?} {agents:?}");
            assert_eq!(c.cap, cap, "{row}");
            let got = match c.bound {
                Bound::Agents => 'a',
                Bound::Machine(_) => 'm',
                Bound::Usage(w) if w.kind == WindowKind::FiveHour => '5',
                Bound::Usage(_) => '7',
            };
            assert_eq!(got, bound, "{row}");
        }
    }

    #[test]
    fn a_readings_age_against_its_reset() {
        let fit = fit_of(10);
        let at = |r: &UsageReading| with_usage(run_cap(None, fit), Some(r), NOW);
        // 60%, 31 minutes old: no bound.
        let c = at(&reading(None, Some(60), 31 * 60));
        assert_eq!((c.cap, c.usage), (10, None));
        assert_eq!(why(&c), None);
        // 60%, 29 minutes old: bound.
        assert_eq!(at(&reading(None, Some(60), 29 * 60)).cap, 8);
        // 100%, 31 minutes old, resets in four hours: still 0.
        let c = at(&reading(None, Some(100), 31 * 60));
        assert_eq!(c.cap, 0);
        // 100%, two days old, not reset yet: still 0.
        assert_eq!(at(&reading(Some(100), None, 2 * 24 * HOUR)).cap, 0);
        // Past its reset, any reading gives no bound.
        for used in [60, 100] {
            let mut r = reading(None, Some(used), 0);
            r.windows[0].resets_at = NOW;
            let c = at(&r);
            assert_eq!((c.cap, c.usage), (10, None), "{used}");
            r.windows[0].resets_at = NOW - 1;
            assert_eq!(at(&r).cap, 10, "{used}");
        }
        // One window past its reset, the other in force.
        let mut r = reading(Some(90), Some(80), 0);
        r.windows[0].resets_at = NOW - 1;
        assert_eq!(at(&r).cap, 4);
        // No reading at all.
        assert_eq!(
            with_usage(run_cap(None, fit), None, NOW),
            run_cap(None, fit)
        );
    }

    #[test]
    fn the_reset_is_worded() {
        assert_eq!(reset_words(2 * 86_400 + 5 * HOUR), "2 days");
        assert_eq!(reset_words(86_400), "1 day");
        assert_eq!(reset_words(4 * HOUR + 10 * 60 + 59), "4h10m");
        assert_eq!(reset_words(12 * 60), "12m");
        assert_eq!(reset_words(59), "under a minute");
        let mut r = reading(None, Some(80), 0);
        r.windows[0].resets_at = NOW + 2 * 86_400 + 3 * HOUR;
        let c = with_usage(run_cap(None, fit_of(10)), Some(&r), NOW);
        assert_eq!(
            why(&c).as_deref(),
            Some("slowing down: 80% of this week's usage used, resets in 2 days")
        );
        let mut r = reading(Some(100), None, 0);
        r.windows[0].resets_at = NOW + 4 * HOUR + 10 * 60;
        let c = with_usage(run_cap(None, fit_of(10)), Some(&r), NOW);
        assert_eq!(
            why(&c).as_deref(),
            Some("paused: the five-hour usage is used up, resets in 4h10m")
        );
        let c = with_usage(run_cap(Some(2), fit_of(10)), Some(&r), NOW);
        assert_eq!(c.cap, 0);
        let r = reading(None, Some(10), 0);
        let c = with_usage(run_cap(Some(2), fit_of(10)), Some(&r), NOW);
        assert_eq!(why(&c).as_deref(), Some("the count you gave"));
    }

    #[test]
    fn the_percentage_reader() {
        for (text, want) in [
            ("0", Some(0)),
            ("0.0", Some(0)),
            ("49.0", Some(49)),
            ("49.000", Some(49)),
            ("79.2", Some(80)),
            ("79.01", Some(80)),
            ("80", Some(80)),
            ("99.9", Some(100)),
            ("100", Some(100)),
            ("100.5", Some(100)),
            ("250", Some(100)),
            ("99999999999999999999999", Some(100)),
            ("-3", Some(0)),
            ("-0.5", Some(0)),
            ("7.92e1", Some(80)),
            ("8E1", Some(80)),
            ("792e-1", Some(80)),
            ("5e-1", Some(1)),
            ("0e5", Some(0)),
            ("1e400", Some(100)),
            (" 41.2 ", Some(42)),
            ("", None),
            ("abc", None),
            ("79.", None),
            (".5", None),
            ("1.2.3", None),
            ("\"79.2\"", None),
            ("1e", None),
            ("null", None),
        ] {
            assert_eq!(percent(text), want, "{text:?}");
        }
    }

    #[test]
    fn the_window_share() {
        assert_eq!(window_share(10, 49), None);
        assert_eq!(window_share(10, 50), Some(10));
        assert_eq!(window_share(10, 99), Some(1));
        assert_eq!(window_share(0, 99), Some(1));
        assert_eq!(window_share(10, 100), Some(0));
        assert_eq!(window_share(u32::MAX, 50), Some(u32::MAX));
    }
}
