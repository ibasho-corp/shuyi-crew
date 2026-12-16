//! Whether a process still runs, by its id and its start time: a process
//! that started at another time is another one with the same id. Land's
//! lock record (ticket 3704) and a pending claim (ticket 0059) name their
//! process so.

/// When the process `pid` started, in seconds since the Unix epoch, if it
/// runs.
pub fn started(pid: u32) -> Option<u64> {
    let mut system = sysinfo::System::new().ok()?;
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map(sysinfo::Process::start_time)
}

/// Whether the process `pid`, started at `at`, still runs: one that
/// started at another time is another process with its id.
pub fn alive(pid: u32, at: u64) -> bool {
    match sysinfo::System::new() {
        // Unable to look: taken as alive, so nothing is freed on a guess.
        Err(_) => true,
        Ok(_) => started(pid) == Some(at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_alive_and_another_start_time_is_not() {
        let pid = std::process::id();
        let at = started(pid).unwrap_or_else(|| panic!("this process has no start time"));
        assert!(alive(pid, at), "{at}");
        assert!(!alive(pid, at + 1));
    }
}
