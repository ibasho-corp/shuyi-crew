//! What a real process holds of the machine is found under the worktree it
//! runs in (ticket 0188).

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use shuyi_crew::machine::{Machine, MemoryHeld, ThisMachine};

/// A process waiting on its input in a worktree is that worktree's, and not
/// the one's around it.
#[test]
fn a_real_process_in_a_worktree_is_found_there_and_not_around_it() {
    let outer = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("held-outer");
    let inner = outer.join("inner");
    fs::create_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
    // Git moves to its repository's root, so the folder is one.
    let made = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&inner)
        .status()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(made.success(), "{made}");
    let mut child = Command::new("git")
        .args(["hash-object", "--stdin"])
        .current_dir(&inner)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    let trees = [outer, inner];
    // A process just made may not be readable yet.
    let mut found = None;
    for _ in 0..50 {
        found = ThisMachine.memory_held(&trees);
        if found.as_ref().is_some_and(|f| f[1].resident_mib > 0) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Its input ends, and so does it.
    drop(child.stdin.take());
    let _ = child.wait();
    let found = found.unwrap_or_else(|| panic!("no process is listed"));
    assert!(found[1].resident_mib > 0, "{found:?}");
    // Only Windows has a commit limit to weigh it against (ticket 0220).
    assert_eq!(found[1].commit_mib > 0, cfg!(windows), "{found:?}");
    assert_eq!(found[0], MemoryHeld::default(), "{found:?}");
}
