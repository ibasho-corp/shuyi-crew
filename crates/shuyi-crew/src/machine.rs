//! What the machine has to build with: its logical cores, its free memory,
//! and the free disk on the volume that holds the worktrees.
//!
//! The measures sit behind [`Machine`], so the cap's tests give fixed ones
//! and only the program asks the real machine ([`ThisMachine`]).

use std::io;
use std::path::{Path, PathBuf};

/// One reading of the machine, in whole units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measures {
    /// Logical cores the program may use.
    pub cores: u32,
    /// Memory free now, in MiB.
    pub memory_mib: u64,
    /// Disk free on the worktrees' volume, in MiB.
    pub disk_mib: u64,
}

/// Something that measures a machine.
pub trait Machine {
    /// The machine's measures, its free disk read on the volume that holds
    /// `worktrees`.
    fn measure(&self, worktrees: &Path) -> io::Result<Measures>;
}

/// The machine the program runs on.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThisMachine;

const MIB: u64 = 1024 * 1024;

impl Machine for ThisMachine {
    fn measure(&self, worktrees: &Path) -> io::Result<Measures> {
        let cores = std::thread::available_parallelism()?.get();
        let cores = u32::try_from(cores).unwrap_or(u32::MAX);

        let mut system = sysinfo::System::new().map_err(io::Error::other)?;
        system.refresh_memory();
        let memory_mib = system.available_memory() / MIB;

        let path = std::fs::canonicalize(worktrees)?;
        let disks = sysinfo::Disks::new_with_refreshed_list().map_err(io::Error::other)?;
        let disk = disks
            .iter()
            .filter(|d| plain(&path).starts_with(plain(d.mount_point())))
            .max_by_key(|d| d.mount_point().as_os_str().len())
            .ok_or_else(|| io::Error::other(format!("no disk holds `{}`", worktrees.display())))?;
        let disk_mib = disk.available_space() / MIB;

        Ok(Measures {
            cores,
            memory_mib,
            disk_mib,
        })
    }
}

/// `path` without Windows' verbatim prefix (`\\?\`), which `canonicalize`
/// adds and a disk's mount point lacks.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_measures_the_current_directory() {
        let m = ThisMachine
            .measure(Path::new("."))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(m.cores >= 1, "{m:?}");
    }

    #[test]
    fn the_verbatim_prefix_is_dropped() {
        assert_eq!(plain(Path::new(r"\\?\D:\crew")), PathBuf::from(r"D:\crew"));
        assert_eq!(plain(Path::new("/home/x")), PathBuf::from("/home/x"));
    }
}
