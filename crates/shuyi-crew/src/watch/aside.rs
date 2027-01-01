//! The branches' pass of a watcher, on a thread of its own (ticket 0291): a
//! merge held open, or a project's command, keeps no listener waiting. One
//! runs at a time. What it journals its watcher tells of once it is over.
//!
//! It stops between two git calls once its watcher ends, the one that runs
//! stopped with all it started; what it deletes on `origin` or writes to the
//! journal is finished first. What it read of commits is kept for the next
//! ([`super::kept`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use shuyi_crew::deadline::{self, Stop};

use crate::config::Config;
use crate::listen::Waker;
use crate::live;
use crate::store::Store;

/// The notes of a pass, or the store's error that ended it.
type Answer = Result<Vec<String>, String>;

/// The pass at work.
struct Running {
    thread: JoinHandle<Answer>,
    stop: Stop,
    over: Arc<AtomicBool>,
}

/// A watcher's passes. Dropped, it stops the one at work and waits for its
/// end: nothing it started outlives the watcher.
pub struct Aside {
    root: PathBuf,
    config: Arc<Config>,
    store: Store,
    /// What the branches are merged with, where one is given.
    base: Option<String>,
    /// Whether `origin` is fetched first.
    fetch: bool,
    /// The seconds each git call that reaches no remote has.
    pub(super) each: u64,
    running: Option<Running>,
}

impl Aside {
    /// The passes of `store`'s clone from the worktree `root`.
    pub fn new(
        root: &Path,
        config: &Config,
        store: &Store,
        base: Option<&str>,
        fetch: bool,
    ) -> Self {
        Self {
            root: root.to_owned(),
            config: Arc::new(config.clone()),
            store: store.clone(),
            base: base.map(str::to_owned),
            fetch,
            each: deadline::get().command,
            running: None,
        }
    }

    /// Starts a pass, unless one is at work; `waker` is told of its end.
    pub fn start(&mut self, waker: Waker) -> Result<(), String> {
        if self.running.is_some() {
            return Ok(());
        }
        let (root, config, store) = (self.root.clone(), self.config.clone(), self.store.clone());
        let (base, fetch, each) = (self.base.clone(), self.fetch, self.each);
        let (stop, over) = (Stop::default(), Arc::new(AtomicBool::new(false)));
        let (stopped, done) = (stop.clone(), Over(over.clone(), waker));
        let pass = move || {
            let _done = done;
            let _each = deadline::each(each);
            let _stop = deadline::until_stopped(&stopped);
            live::watch_pass(&store, &root, &config, base.as_deref(), fetch).map(|(_, notes)| notes)
        };
        let thread = std::thread::Builder::new()
            .spawn(pass)
            .map_err(|e| format!("the branches' pass didn't start: {e}"))?;
        self.running = Some(Running { thread, stop, over });
        Ok(())
    }

    /// Whether the pass is over, and [`Self::take`] has its notes.
    pub fn is_over(&self) -> bool {
        let over = |r: &Running| r.over.load(Ordering::SeqCst);
        self.running.as_ref().is_some_and(over)
    }

    /// The notes of a pass that is over; none of one at work. Only the
    /// store's errors are one (ticket 0017).
    pub fn take(&mut self) -> Answer {
        match self.running.take_if(|r| r.over.load(Ordering::SeqCst)) {
            Some(running) => match running.thread.join() {
                Ok(answer) => answer,
                Err(panic) => std::panic::resume_unwind(panic),
            },
            None => Ok(Vec::new()),
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        if let Some(running) = self.running.take() {
            // One that was cut short has nothing sure to say.
            running.stop.now();
            let _ = running.thread.join();
        }
    }
}

/// Says that the pass is over as it is dropped, however it ended.
struct Over(Arc<AtomicBool>, Waker);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
        self.1.wake();
    }
}
