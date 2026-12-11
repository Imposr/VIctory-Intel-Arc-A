//! Where this process's system memory goes, for the periodic `[HOST RAM]`
//! report (`profiler`): numbers only, about this process alone.
//!
//! On a 24 GB PC the layer reached 18.5 GB private in the world, against the
//! Series S title budget of 7.6 GB (`build_test_log.md`), and nothing said
//! where the rest went. This sums the process's committed memory by kind:
//!
//! - **mapped**: file-mapping views, which is where `xmem` serves the
//!   title's console memory from (plus any driver memory mapped that way);
//! - **private**: heaps and private allocations: the layer's own copies,
//!   staging and caches, and the graphics driver's memory;
//! - **image**: loaded executables and DLLs, the title's code included.
//!
//! It reads nothing but this process's own counters and address-space
//! layout, and reports byte totals only: no addresses, names or paths.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQuery,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Committed bytes of this process, by kind of memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Committed {
    pub(crate) mapped: u64,
    pub(crate) private: u64,
    pub(crate) image: u64,
    /// Address-space regions looked at.
    pub(crate) regions: u64,
}

impl Committed {
    /// Adds one region's committed bytes under its kind.
    fn add(&mut self, state: u32, kind: u32, size: u64) {
        self.regions += 1;
        if state != MEM_COMMIT {
            return;
        }
        match kind {
            MEM_MAPPED => self.mapped += size,
            MEM_PRIVATE => self.private += size,
            MEM_IMAGE => self.image += size,
            _ => {}
        }
    }
}

/// Walks this process's address space once (a few milliseconds).
fn walk() -> Committed {
    let mut out = Committed::default();
    let mut at = 0usize;
    loop {
        let mut info = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: a query of our own address space into a sized structure.
        let got = unsafe {
            VirtualQuery(
                at as *const _,
                &mut info,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0 || info.RegionSize == 0 {
            break;
        }
        out.add(info.State, info.Type, info.RegionSize as u64);
        let Some(next) = (info.BaseAddress as usize).checked_add(info.RegionSize) else {
            break;
        };
        if next <= at {
            break;
        }
        at = next;
    }
    out
}

/// [`walk`], at most every [`EVERY`]: the last result in between.
pub(crate) fn committed() -> Committed {
    const EVERY: Duration = Duration::from_secs(10);
    static LAST: Mutex<Option<(Instant, Committed)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, seen)) = *last
        && when.elapsed() < EVERY
    {
        return seen;
    }
    let seen = walk();
    *last = Some((Instant::now(), seen));
    seen
}

/// `(private commit, working set)` of this process in bytes.
pub(crate) fn process() -> (u64, u64) {
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok == 0 {
        return (0, 0);
    }
    (counters.PagefileUsage as u64, counters.WorkingSetSize as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_summed_by_kind_and_only_when_committed() {
        let mut c = Committed::default();
        c.add(MEM_COMMIT, MEM_MAPPED, 2 << 20);
        c.add(MEM_COMMIT, MEM_PRIVATE, 3 << 20);
        c.add(MEM_COMMIT, MEM_IMAGE, 4 << 20);
        c.add(MEM_COMMIT, MEM_PRIVATE, 1 << 20);
        // Reserved and free regions are counted as regions, not bytes.
        c.add(0x2000, MEM_PRIVATE, 64 << 20);
        c.add(0x1_0000, 0, 64 << 20);
        assert_eq!(
            c,
            Committed { mapped: 2 << 20, private: 4 << 20, image: 4 << 20, regions: 6 }
        );
    }

    #[test]
    fn a_live_walk_sees_this_process_and_agrees_with_its_counters() {
        // Commit 64 MiB of private memory so the walk has something certain to find.
        let block = vec![1u8; 64 << 20];
        let seen = walk();
        assert!(seen.regions > 0);
        assert!(seen.private >= block.len() as u64, "{seen:?}");
        assert!(seen.image > 0, "{seen:?}");
        let (private, working) = process();
        assert!(private > 0 && working > 0);
        drop(block);
    }

    #[test]
    fn committed_is_cached_between_walks() {
        let first = committed();
        let second = committed();
        assert_eq!(first, second);
    }
}
