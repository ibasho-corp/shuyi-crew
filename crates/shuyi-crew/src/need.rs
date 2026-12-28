//! The memory one building session needs, learned from the runs Shuyi Crew
//! checked on this machine (ticket 0189): what is kept of each
//! (`<git common dir>/shuyi-crew/session-need.json`), the arithmetic over
//! it, and which number the cap uses.
//!
//! All of it fails open: what can't be read, written or sampled is as if
//! it never was, and the default stands.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::cap::{Fit, Held, Resource, SessionNeed, building_sessions_beside};
use crate::machine::{Machine as _, Measures, ThisMachine};

/// The file in the store's folder.
pub const FILE: &str = "session-need.json";
/// Held while the file is changed, so no writer loses another's run.
const LOCK: &str = "session-need.lock";
/// The version of the file this build reads and writes.
const VERSION: u32 = 1;
/// The runs it takes to learn from.
pub const RUNS: usize = 5;
/// The last runs learned from: an older peak ages out.
const LAST: usize = 20;
/// The most runs kept whose checks haven't passed.
const OPEN: usize = 100;
/// A learned need is a whole number of these, in MiB.
const STEP: u64 = 256;

/// What one building session needs of memory, as learned from the `peaks`
/// of the runs whose checks passed, in MiB, oldest first: `None` under
/// [`RUNS`] of them. It is the highest of the last [`LAST`], and a quarter
/// (0187's record says why), rounded up to [`STEP`].
pub fn learned(peaks: &[u64]) -> Option<u64> {
    if peaks.len() < RUNS {
        return None;
    }
    let highest = peaks.iter().rev().take(LAST).max()?;
    let margin = highest.div_ceil(4);
    let steps = highest.saturating_add(margin).div_ceil(STEP).max(1);
    Some(steps.saturating_mul(STEP))
}

/// Whose the memory need in use is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The project's: `session.memory_mib` in its `shuyi-crew.ron`.
    File,
    /// Learned from the runs checked here.
    Learned,
    /// [`SessionNeed::DEFAULT`]'s.
    Default,
}

impl Source {
    /// Its word in `status`.
    pub fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Learned => "learned",
            Self::Default => "default",
        }
    }
}

/// The memory need in use, and what it rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryNeed {
    /// The need, in MiB.
    pub mib: u64,
    /// Whose it is.
    pub source: Source,
    /// The runs learned from so far, [`LAST`] at most.
    pub runs: u32,
    /// What they say, in MiB, once they are enough, used or not.
    pub learned: Option<u64>,
}

impl MemoryNeed {
    /// `shuyi-crew cap`'s words for it: the number, whose it is, and what
    /// was learned beside the project's own.
    pub fn words(&self) -> String {
        let runs = match self.runs {
            1 => "1 run".to_owned(),
            n => format!("{n} runs"),
        };
        let so_far = match self.learned {
            Some(mib) => format!("{mib} MiB learned from {runs} here"),
            None => format!("{} of the {RUNS} runs to learn it from are in", self.runs),
        };
        match self.source {
            Source::File => format!("{} MiB, shuyi-crew.ron's; {so_far}", self.mib),
            Source::Learned => format!("{} MiB, learned from {runs} here", self.mib),
            Source::Default => format!("{} MiB, the default; {so_far}", self.mib),
        }
    }
}

/// What one building session needs, its memory from the first of: the
/// project's file, what was learned here, the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// The need the cap divides by.
    pub session: SessionNeed,
    /// Its memory, and whose that is.
    pub memory: MemoryNeed,
}

impl Need {
    /// The need of a project whose file asks for `asked`, its memory among
    /// it when `memory_set`, on a machine whose checked runs peaked at
    /// `peaks`.
    pub fn of(asked: Option<SessionNeed>, memory_set: bool, peaks: &[u64]) -> Self {
        let mut session = asked.unwrap_or_default();
        let learned = learned(peaks);
        let source = match learned {
            _ if memory_set => Source::File,
            Some(mib) => {
                session.memory_mib = mib;
                Source::Learned
            }
            None => {
                session.memory_mib = SessionNeed::DEFAULT.memory_mib;
                Source::Default
            }
        };
        Self {
            session,
            memory: MemoryNeed {
                mib: session.memory_mib,
                source,
                runs: u32::try_from(peaks.len().min(LAST)).unwrap_or(0),
                learned,
            },
        }
    }

    /// How many building sessions `machine` fits beside what the running
    /// ones hold ([`building_sessions_beside`]). A learned need never stops
    /// the last session the default would let build: one that finds less
    /// than itself free takes what there is.
    pub fn fit(&self, machine: Measures, held: &[Held]) -> Fit {
        let at = |memory_mib| {
            let need = SessionNeed {
                memory_mib,
                ..self.session
            };
            building_sessions_beside(machine, held, need)
        };
        let fit = at(self.session.memory_mib);
        let has = fit
            .all()
            .find(|s| s.resource == Resource::Memory && s.fits == 0)
            .map(|s| s.has);
        match has {
            Some(has)
                if self.memory.source == Source::Learned
                    && at(SessionNeed::DEFAULT.memory_mib).sessions > 0 =>
            {
                at(has)
            }
            _ => fit,
        }
    }
}

/// The machine a peak was read on, by what tells it from another: no name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Its system: `windows`, `linux`, `macos`.
    pub system: String,
    /// Its logical cores.
    pub cores: u32,
    /// Its whole memory, in MiB.
    pub memory_mib: u64,
}

impl Place {
    /// This machine; `None` when it can't be measured.
    pub fn here() -> Option<Self> {
        let cores = std::thread::available_parallelism().ok()?.get();
        let mut system = sysinfo::System::new().ok()?;
        system.refresh_memory();
        Some(Self {
            system: std::env::consts::OS.to_owned(),
            cores: u32::try_from(cores).ok()?,
            memory_mib: system.total_memory() / (1024 * 1024),
        })
    }
}

/// What a run held at most.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Row {
    /// The run, as its caller names it.
    run: String,
    peak_mib: u64,
    /// Its checks all ran and passed: only then is it learned from.
    passed: bool,
}

/// The file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    v: u32,
    machine: Place,
    /// Those that passed in the order they did.
    runs: Vec<Row>,
}

impl Kept {
    /// What `dir` keeps for the machine `here`; nothing yet when the file
    /// is missing, damaged, another version's or another machine's.
    fn read(dir: &Path, here: &Place) -> Self {
        fs::read(dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .filter(|kept: &Self| kept.v == VERSION && kept.machine == *here)
            .unwrap_or_else(|| Self {
                v: VERSION,
                machine: here.clone(),
                runs: Vec::new(),
            })
    }

    fn peaks(&self) -> Vec<u64> {
        let passed = self.runs.iter().filter(|r| r.passed);
        passed.map(|r| r.peak_mib).collect()
    }

    /// `run` held `peak_mib`, which only ever raises its peak; `passed` when
    /// its checks did, which a later sample doesn't undo.
    fn add(&mut self, run: &str, peak_mib: u64, passed: bool) {
        let at = self.runs.iter().position(|r| r.run == run);
        match at {
            Some(i) if self.runs[i].passed || !passed => {
                let row = &mut self.runs[i];
                row.peak_mib = row.peak_mib.max(peak_mib);
            }
            _ => {
                let before = at.map_or(0, |i| self.runs.remove(i).peak_mib);
                self.runs.push(Row {
                    run: run.to_owned(),
                    peak_mib: peak_mib.max(before),
                    passed,
                });
            }
        }
        for (kind, most) in [(true, LAST), (false, OPEN)] {
            let of_kind = self.runs.iter().filter(|r| r.passed == kind).count();
            let mut over = of_kind.saturating_sub(most);
            self.runs.retain(|r| {
                let goes = over > 0 && r.passed == kind;
                over -= usize::from(goes);
                !goes
            });
        }
    }
}

/// The peaks learned from in the store's folder `dir`, oldest first; none
/// when there is no such folder, or nothing in it this machine can use.
pub fn peaks(dir: Option<&Path>) -> Vec<u64> {
    let Some(dir) = dir.filter(|d| d.join(FILE).is_file()) else {
        return Vec::new();
    };
    Place::here().map_or_else(Vec::new, |here| Kept::read(dir, &here).peaks())
}

/// Keeps in the store's folder `dir` what each run of `held` held, in MiB;
/// `passed` when its checks all ran and passed. An error means nothing was
/// kept, and is nobody's to handle but a test's.
pub fn keep(dir: &Path, held: &[(String, u64)], passed: bool) -> io::Result<()> {
    let here = Place::here().ok_or_else(|| io::Error::other("no machine to be read"))?;
    keep_on(&here, dir, held, passed)
}

/// [`keep`], on the machine `here`.
fn keep_on(here: &Place, dir: &Path, held: &[(String, u64)], passed: bool) -> io::Result<()> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))?;
    // Held for a read and a write; one that stays held costs a sample.
    let end = Instant::now() + Duration::from_secs(1);
    while let Err(e) = lock.try_lock() {
        if Instant::now() >= end {
            return Err(e.into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let before = Kept::read(dir, here);
    let mut kept = before.clone();
    for (run, peak) in held.iter().filter(|(_, peak)| *peak > 0) {
        kept.add(run, *peak, passed);
    }
    if kept == before {
        return Ok(());
    }
    // Beside, then renamed over: a reader sees the old or the new.
    let file = dir.join(FILE);
    let new = file.with_extension(format!("{}.new", std::process::id()));
    let written = serde_json::to_string(&kept)
        .map_err(io::Error::other)
        .and_then(|text| fs::write(&new, text))
        .and_then(|()| fs::rename(&new, &file));
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

/// The pause between two samples.
const EVERY: Duration = Duration::from_secs(1);

/// Samples what a worktree's processes hold, once a second on a thread of
/// its own, until it is asked for the peak or dropped. The checks it runs
/// beside never wait for it.
#[derive(Debug)]
pub struct Sampler {
    peak: Arc<AtomicU64>,
    /// Its thread ends once this is gone.
    _running: mpsc::Sender<()>,
}

impl Sampler {
    /// Samples the first of `trees`, worktrees: the others' processes are
    /// their own, when they lie inside it.
    pub fn start(trees: Vec<PathBuf>) -> Self {
        Self::with(move || Some(ThisMachine.memory_held(&trees)?.first()?.resident_mib))
    }

    /// One that reads `sample`, in MiB; `None` is a sample that failed.
    fn with(mut sample: impl FnMut() -> Option<u64> + Send + 'static) -> Self {
        let peak = Arc::new(AtomicU64::new(0));
        let (running, ended) = mpsc::channel();
        let seen = Arc::clone(&peak);
        // One that can't start leaves no peak.
        let _ = std::thread::Builder::new()
            .name("memory-sampler".to_owned())
            .spawn(move || {
                loop {
                    let began = Instant::now();
                    if let Some(mib) = sample() {
                        seen.fetch_max(mib, Ordering::Relaxed);
                    }
                    // On a machine too busy to list its processes quickly, a
                    // tenth of a core at most.
                    let pause = EVERY.max(began.elapsed() * 9);
                    if ended.recv_timeout(pause) != Err(RecvTimeoutError::Timeout) {
                        return;
                    }
                }
            });
        Self {
            peak,
            _running: running,
        }
    }

    /// The highest sample so far, in MiB, which ends it: 0 for none.
    pub fn peak(self) -> u64 {
        self.peak.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024;

    fn here() -> Place {
        Place {
            system: "windows".to_owned(),
            cores: 24,
            memory_mib: 64 * GIB,
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-need-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        dir
    }

    fn row(run: &str, peak: u64) -> [(String, u64); 1] {
        [(run.to_owned(), peak)]
    }

    #[test]
    fn five_runs_are_enough_and_four_are_not() {
        assert_eq!(learned(&[]), None);
        assert_eq!(learned(&[4000; 4]), None);
        // 4000 and a quarter is 5000: 19.5 steps of 256.
        assert_eq!(learned(&[4000; 5]), Some(5120));
        assert_eq!(learned(&[1, 2, 4000, 3, 4]), Some(5120));
    }

    #[test]
    fn the_need_is_rounded_up_to_whole_steps() {
        for (peak, need) in [
            (0, 256),
            (1, 256),
            (204, 256),
            (205, 512),
            (1024, 1280),
            (1025, 1536),
            // 0187's build and its harness's share.
            (4307 + 325, 5888),
        ] {
            assert_eq!(learned(&[peak; 5]), Some(need), "{peak}");
        }
        assert!(learned(&[u64::MAX; 5]).is_some());
    }

    #[test]
    fn an_outlier_ages_out_after_twenty_runs() {
        let mut peaks = vec![1024; 3];
        peaks.push(9000);
        peaks.extend([1024; 19]);
        assert_eq!(learned(&peaks), Some(11264));
        peaks.push(1024);
        assert_eq!(learned(&peaks), Some(1280));
    }

    #[test]
    fn the_files_need_wins_then_the_learned_one_then_the_default() {
        let asked = SessionNeed {
            cores: 8,
            memory_mib: 6000,
            ..SessionNeed::DEFAULT
        };
        let need = |asked, set, runs| {
            let n = Need::of(asked, set, &vec![1024; runs]);
            assert_eq!(n.memory.mib, n.session.memory_mib);
            (
                n.session.cores,
                n.memory.source,
                n.memory.mib,
                n.memory.runs,
            )
        };
        assert_eq!(need(Some(asked), true, 9), (8, Source::File, 6000, 9));
        assert_eq!(need(Some(asked), true, 0), (8, Source::File, 6000, 0));
        assert_eq!(need(Some(asked), false, 5), (8, Source::Learned, 1280, 5));
        assert_eq!(need(Some(asked), false, 4), (8, Source::Default, 4096, 4));
        assert_eq!(need(None, false, 40), (2, Source::Learned, 1280, 20));
        assert_eq!(need(None, false, 0), (2, Source::Default, 4096, 0));
    }

    #[test]
    fn the_words_say_the_number_and_whose_it_is() {
        let words = |set, runs| {
            let asked = SessionNeed {
                memory_mib: 6000,
                ..SessionNeed::DEFAULT
            };
            Need::of(Some(asked), set, &vec![1024; runs]).memory.words()
        };
        assert_eq!(
            words(true, 7),
            "6000 MiB, shuyi-crew.ron's; 1280 MiB learned from 7 runs here"
        );
        assert_eq!(
            words(true, 1),
            "6000 MiB, shuyi-crew.ron's; 1 of the 5 runs to learn it from are in"
        );
        assert_eq!(words(false, 7), "1280 MiB, learned from 7 runs here");
        assert_eq!(
            words(false, 3),
            "4096 MiB, the default; 3 of the 5 runs to learn it from are in"
        );
    }

    /// Whatever is free and held, a learned need fits one session wherever
    /// the default does, and no more than itself elsewhere.
    #[test]
    fn a_learned_need_never_stops_the_last_session_the_default_lets_build() {
        let need = Need::of(None, false, &[8 * GIB; 5]);
        assert_eq!(need.memory.mib, 10 * GIB);
        let (mut kept, mut none) = (0, 0);
        for free in (0..24 * GIB).step_by(500) {
            for held in [vec![], vec![GIB], vec![3 * GIB, 6 * GIB], vec![20 * GIB]] {
                let machine = Measures {
                    cores: 64,
                    memory_mib: free,
                    disk_mib: 1024 * GIB,
                    commit_mib: None,
                };
                let held: Vec<Held> = held
                    .into_iter()
                    .map(|memory_mib| Held {
                        memory_mib,
                        ..Held::default()
                    })
                    .collect();
                let plain = building_sessions_beside(machine, &held, need.session);
                let default = building_sessions_beside(machine, &held, SessionNeed::DEFAULT);
                let fit = need.fit(machine, &held);
                if plain.sessions > 0 {
                    assert_eq!(fit, plain, "{free} {held:?}");
                } else if default.sessions > 0 {
                    assert_eq!(fit.sessions, 1, "{free} {held:?}: {fit:?}");
                    kept += 1;
                } else {
                    assert_eq!(fit.sessions, 0, "{free} {held:?}");
                    none += 1;
                }
                // The project's own number is taken at its word.
                let set = Need::of(Some(need.session), true, &[]);
                assert_eq!(set.fit(machine, &held), plain);
            }
        }
        assert!(kept > 0 && none > 0, "{kept} {none}");
    }

    #[test]
    fn a_run_counts_once_at_its_peak_and_only_when_its_checks_passed() {
        let dir = folder("rows");
        let add = |run: &str, peak, passed| {
            keep_on(&here(), &dir, &row(run, peak), passed).unwrap_or_else(|e| panic!("{e}"));
            Kept::read(&dir, &here()).peaks()
        };
        assert_eq!(add("a", 900, false), Vec::<u64>::new());
        assert_eq!(add("a", 500, false), Vec::<u64>::new());
        // Its checks pass: what the watcher saw stands.
        assert_eq!(add("a", 700, true), [900]);
        assert_eq!(add("b", 100, true), [900, 100]);
        // Again, or seen by the watcher since: still one run.
        assert_eq!(add("a", 1000, true), [1000, 100]);
        assert_eq!(add("b", 300, false), [1000, 300]);
        assert_eq!(add("b", 200, true), [1000, 300]);
        // No sample is no peak.
        assert_eq!(add("c", 0, true), [1000, 300]);
        for i in 0..30 {
            add(&format!("n{i}"), 10 + i, true);
        }
        assert_eq!(add("last", 1, false), (20..40).collect::<Vec<u64>>());
        for i in 0..200 {
            add(&format!("o{i}"), 10, false);
        }
        assert_eq!(Kept::read(&dir, &here()).runs.len(), LAST + OPEN);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_machines_file_a_damaged_one_and_a_missing_one_start_over() {
        let dir = folder("machine");
        let read = |here: &Place| Kept::read(&dir, here).peaks();
        let fill = || {
            for run in ["a", "b"] {
                keep_on(&here(), &dir, &row(run, 900), true).unwrap_or_else(|e| panic!("{e}"));
            }
        };
        assert_eq!(read(&here()), Vec::<u64>::new());
        fill();
        assert_eq!(read(&here()), [900, 900]);
        for other in [
            Place {
                system: "linux".to_owned(),
                ..here()
            },
            Place { cores: 8, ..here() },
            Place {
                memory_mib: 32 * GIB,
                ..here()
            },
        ] {
            assert_eq!(read(&other), Vec::<u64>::new(), "{other:?}");
        }
        // The other machine's first run takes the file over.
        let other = Place { cores: 8, ..here() };
        keep_on(&other, &dir, &row("c", 7), true).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(read(&other), [7]);
        assert_eq!(read(&here()), Vec::<u64>::new());
        for damaged in ["", "{", "[]", "{\"v\":1}", "{\"v\":2,\"machine\":0}"] {
            fs::write(dir.join(FILE), damaged).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(read(&here()), Vec::<u64>::new(), "{damaged}");
        }
        fill();
        assert_eq!(read(&here()), [900, 900]);
        // Nothing in it names the machine or who uses it.
        let text = fs::read_to_string(dir.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
        let value: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            value["machine"],
            serde_json::json!({"system": "windows", "cores": 24, "memory_mib": 65536})
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_cant_be_written_keeps_nothing() {
        let dir = folder("unwritable");
        // A folder where the file goes: no user can write a file over it.
        fs::create_dir_all(dir.join(FILE).join("x")).unwrap_or_else(|e| panic!("{e}"));
        assert!(keep_on(&here(), &dir, &row("a", 1), true).is_err());
        assert_eq!(peaks(Some(&dir)), Vec::<u64>::new());
        assert_eq!(peaks(None), Vec::<u64>::new());
        let left: Vec<_> = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{e}"))
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "new"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sampler_that_fails_or_never_answers_has_no_peak_and_holds_nobody() {
        assert_eq!(Sampler::with(|| None).peak(), 0);
        let (hold, waits) = mpsc::channel::<()>();
        let sampler = Sampler::with(move || {
            let _ = waits.recv();
            Some(5)
        });
        // Its first sample hasn't ended, and the peak doesn't wait for it.
        assert_eq!(sampler.peak(), 0);
        drop(hold);
        let (sent, seen) = mpsc::channel();
        let sampler = Sampler::with(move || {
            let _ = sent.send(());
            Some(5)
        });
        // The second sample begins once the first is kept.
        for _ in 0..2 {
            seen.recv().unwrap_or_else(|e| panic!("{e}"));
        }
        assert_eq!(sampler.peak(), 5);
    }
}
