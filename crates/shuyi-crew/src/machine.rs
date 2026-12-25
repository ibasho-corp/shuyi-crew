//! What the machine has to build with: its logical cores, its free memory,
//! and the free disk on the volume that holds the worktrees; and what the
//! running workers hold of it already (ticket 0188).
//!
//! The measures sit behind [`Machine`], so the cap's tests give fixed ones
//! and only the program asks the real machine ([`ThisMachine`]).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::process::{held_now, key};

/// One reading of the machine, in whole units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measures {
    /// Logical cores the program may use.
    pub cores: u32,
    /// Memory free now, in MiB.
    pub memory_mib: u64,
    /// Disk free on the worktrees' volume, in MiB.
    pub disk_mib: u64,
    /// What can still be committed under Windows' commit limit, in MiB
    /// (ticket 0220): `None` on another system, or when it can't be read.
    pub commit_mib: Option<u64>,
}

/// The memory a worktree's processes hold, in whole MiB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryHeld {
    /// What is resident.
    pub resident_mib: u64,
    /// What is committed: 0 on another system than Windows.
    pub commit_mib: u64,
}

/// Something that measures a machine.
pub trait Machine {
    /// The machine's measures, its free disk read on the volume that holds
    /// `worktrees`.
    fn measure(&self, worktrees: &Path) -> io::Result<Measures>;

    /// The memory of the processes of each of `trees` (worktrees), a process counted for the deepest one alone; `None`
    /// when no process can be listed.
    fn memory_held(&self, trees: &[PathBuf]) -> Option<Vec<MemoryHeld>>;

    /// The volume that holds `path`, by its mount point.
    fn volume(&self, path: &Path) -> Option<String>;

    /// The size, in MiB, of the worktree `tree` less those of `trees`
    /// inside it, counted up to `most`: 0 when it lies on another volume
    /// than `root`, whose free disk it doesn't lower. It walks the folder,
    /// so the pane never calls it.
    fn disk_held(&self, root: &Path, tree: &Path, trees: &[PathBuf], most: u64) -> u64;
}

/// The most entries a folder's size is summed over: past it, the size is
/// a lower bound, and says so. A status never walks a disk for minutes.
const ENTRIES: usize = 200_000;

/// The bytes of the files under `dir`, and whether the count stopped at
/// [`ENTRIES`]. A link is counted as itself, never followed; what can't
/// be read counts nothing.
pub fn disk_use(dir: &Path) -> (u64, bool) {
    walk(dir, &HashSet::new(), u64::MAX, |meta| Some(meta.len()))
}

/// What the files under `dir` take of its volume, in bytes, without the
/// folders of `skip` (as [`key`] gives them), counted up to `most`. On Unix
/// a file counts what is allocated to it, once however many links it has,
/// and another volume mounted inside counts nothing. On Windows the
/// standard library tells neither a file's allocation nor its links, so its
/// length counts; a volume mounted inside is a link there, never followed.
fn disk_taken(dir: &Path, skip: &HashSet<String>, most: u64) -> u64 {
    #[cfg(unix)]
    let taken = {
        use std::os::unix::fs::MetadataExt as _;
        let volume = fs::symlink_metadata(dir).map(|m| m.dev()).ok();
        let mut linked = HashSet::new();
        move |meta: &fs::Metadata| {
            if Some(meta.dev()) != volume {
                return None;
            }
            if !meta.is_dir() && meta.nlink() > 1 && !linked.insert(meta.ino()) {
                return Some(0);
            }
            Some(meta.len().min(meta.blocks().saturating_mul(512)))
        }
    };
    #[cfg(not(unix))]
    let taken = |meta: &fs::Metadata| Some(meta.len());
    walk(dir, skip, most, taken).0.min(most)
}

/// The sum of `taken` over the files under `dir`, without the folders of
/// `skip` and those `taken` gives nothing for, and whether it stopped early:
/// at [`ENTRIES`], or at `most` bytes.
fn walk(
    dir: &Path,
    skip: &HashSet<String>,
    most: u64,
    mut taken: impl FnMut(&fs::Metadata) -> Option<u64>,
) -> (u64, bool) {
    let (mut bytes, mut seen) = (0u64, 0usize);
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > ENTRIES || bytes >= most {
                return (bytes, true);
            }
            // The entry's own: Windows gives it with the listing, and
            // opens no file for it (ticket 0234). It follows no link.
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Some(size) = taken(&meta) else {
                continue;
            };
            if !meta.is_dir() {
                bytes = bytes.saturating_add(size);
            } else if skip.is_empty() || !skip.contains(&key(&entry.path())) {
                folders.push(entry.path());
            }
        }
    }
    (bytes, false)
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

        let disks = sysinfo::Disks::new_with_refreshed_list().map_err(io::Error::other)?;
        let disk = disk_of(&disks, worktrees)?;
        let disk_mib = disk.available_space() / MIB;

        Ok(Measures {
            cores,
            memory_mib,
            disk_mib,
            commit_mib: commit_room(),
        })
    }

    fn memory_held(&self, trees: &[PathBuf]) -> Option<Vec<MemoryHeld>> {
        // One that is gone holds nothing, and its name is no other's.
        let keys: Vec<String> = trees
            .iter()
            .map(|t| key(&fs::canonicalize(t).unwrap_or_else(|_| t.clone())))
            .collect();
        // Up, as the free memory is rounded down: a worker that takes a part
        // of a MiB never lowers the sum.
        let held = held_now(&keys)?;
        let held = held.into_iter().map(|b| MemoryHeld {
            resident_mib: b.resident.div_ceil(MIB),
            commit_mib: b.committed.div_ceil(MIB),
        });
        Some(held.collect())
    }

    fn volume(&self, path: &Path) -> Option<String> {
        let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
        Some(key(disk_of(&disks, path).ok()?.mount_point()))
    }

    fn disk_held(&self, root: &Path, tree: &Path, trees: &[PathBuf], most: u64) -> u64 {
        let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
            return 0;
        };
        let mount = |path| disk_of(&disks, path).map(|d| d.mount_point().to_path_buf());
        let (Ok(whole), Ok(here), Ok(there)) = (fs::canonicalize(tree), mount(root), mount(tree))
        else {
            return 0;
        };
        if here != there {
            return 0;
        }
        let skip = trees
            .iter()
            .filter_map(|t| fs::canonicalize(t).ok())
            .map(|t| key(&t))
            .collect();
        disk_taken(&whole, &skip, most.saturating_mul(MIB)).div_ceil(MIB)
    }
}

/// What can still be committed under Windows' commit limit, in MiB, as
/// `GetPerformanceInfo` counts it: `sysinfo` gives no figure for it while
/// less is committed than the machine has memory.
#[cfg(windows)]
fn commit_room() -> Option<u64> {
    let info = winsafe::GetPerformanceInfo().ok()?;
    let pages = info.CommitLimit.saturating_sub(info.CommitTotal);
    let bytes = u64::try_from(pages)
        .ok()?
        .saturating_mul(u64::try_from(info.PageSize).ok()?);
    Some(bytes / MIB)
}

/// No other system's own limit is read (ticket 0220).
#[cfg(not(windows))]
fn commit_room() -> Option<u64> {
    None
}

/// The one of `disks` that holds `path`.
fn disk_of<'a>(disks: &'a sysinfo::Disks, path: &Path) -> io::Result<&'a sysinfo::Disk> {
    let whole = plain(&fs::canonicalize(path)?);
    disks
        .iter()
        .filter(|d| whole.starts_with(plain(d.mount_point())))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .ok_or_else(|| io::Error::other(format!("no disk holds `{}`", path.display())))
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
        assert_eq!(m.commit_mib.is_some(), cfg!(windows), "{m:?}");
    }

    #[test]
    fn a_worktrees_disk_leaves_out_those_inside_it_and_stops_at_the_need() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-disk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let inner = dir.join("sub").join("inner");
        fs::create_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
        let mib = vec![1u8; 1024 * 1024];
        for file in [dir.join("a"), dir.join("sub").join("b"), inner.join("c")] {
            fs::write(file, &mib).unwrap_or_else(|e| panic!("{e}"));
        }
        let trees = [dir.clone(), inner.clone()];
        let held = |tree: &Path, most| ThisMachine.disk_held(&dir, tree, &trees, most);
        assert_eq!(held(&dir, 100), 2);
        assert_eq!(held(&dir, 1), 1);
        assert_eq!(held(&inner, 100), 1);
        assert_eq!(held(&dir.join("none"), 100), 0);
        // A link inside is counted as itself, never followed (ticket 0234).
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&inner, dir.join("link"));
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&inner, dir.join("link"));
        // Windows makes one only with the right to.
        if linked.is_ok() {
            let bytes = 3 * MIB;
            let whole = disk_use(&dir).0;
            assert!((bytes..bytes + 4096).contains(&whole), "{whole}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A sparse file takes nothing it wasn't given, and a second link to a
    /// file takes nothing.
    #[cfg(unix)]
    #[test]
    fn a_sparse_file_and_a_second_link_take_no_disk() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-sparse-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("a"), vec![1u8; 1024 * 1024]).unwrap_or_else(|e| panic!("{e}"));
        fs::hard_link(dir.join("a"), dir.join("b")).unwrap_or_else(|e| panic!("{e}"));
        fs::File::create(dir.join("sparse"))
            .and_then(|f| f.set_len(64 * 1024 * 1024))
            .unwrap_or_else(|e| panic!("{e}"));
        let taken = disk_taken(&dir, &HashSet::new(), u64::MAX);
        assert!(taken <= 1024 * 1024, "{taken}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_verbatim_prefix_is_dropped() {
        assert_eq!(plain(Path::new(r"\\?\D:\crew")), PathBuf::from(r"D:\crew"));
        assert_eq!(plain(Path::new("/home/x")), PathBuf::from("/home/x"));
    }
}
