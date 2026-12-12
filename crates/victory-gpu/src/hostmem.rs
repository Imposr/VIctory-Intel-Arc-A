//! Where this process's system memory goes, for the periodic `[HOST RAM]`
//! report (`profiler`): numbers only, about this process alone.
//!
//! On a 24 GB PC the layer reached 18.5 GB private in the world, against the
//! Series S title budget of 7.6 GB (`build_test_log.md`), and nothing said
//! where the rest went. This sums the process's committed memory by kind:
//!
//! - **mapped**: file-mapping views. `xmem` shows the title's console
//!   memory through views, often more than one per page (aliases, kept
//!   windows), so this counts the same memory more than once; the title's
//!   real figure comes from [`title_pages`], counted where `xmem` commits it;
//! - **private**: heaps and private allocations: the layer's own copies,
//!   staging and caches, and the graphics driver's memory;
//! - **image**: loaded executables and DLLs, the title's code included.
//!
//! It reads nothing but this process's own counters and address-space
//! layout, and reports byte totals only: no addresses, names or paths.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Bytes of the title's physical pages (`xmem` sections): asked for, and
/// committed (each page counted once, however many views show it).
static TITLE_RESERVED: AtomicU64 = AtomicU64::new(0);
static TITLE_COMMITTED: AtomicU64 = AtomicU64::new(0);

/// `xmem` made (`true`) or freed (`false`) a section of `bytes` of title pages.
pub fn title_pages_reserved(made: bool, bytes: u64) {
    if made {
        TITLE_RESERVED.fetch_add(bytes, Relaxed);
    } else {
        sub(&TITLE_RESERVED, bytes);
    }
}

/// `xmem` committed `bytes` of title pages not committed before.
pub fn title_pages_committed(bytes: u64) {
    TITLE_COMMITTED.fetch_add(bytes, Relaxed);
}

/// `xmem` freed a section whose committed pages came to `bytes`.
pub fn title_pages_released(bytes: u64) {
    sub(&TITLE_COMMITTED, bytes);
}

fn sub(counter: &AtomicU64, bytes: u64) {
    let _ = counter.fetch_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(bytes)));
}

/// Splits this process's private commit into the part Windows charges for
/// the card's own memory and the rest.
///
/// Windows charges a process's commit for every video-memory allocation it
/// makes, so it has somewhere to evict it to: on an A770, 4 GiB of
/// default-heap textures adds 4 GiB to private commit and nothing to the
/// working set. That part takes page-file room, not RAM. Returns
/// `(charged for card memory, the rest)`; the rest holds the layer, the
/// driver, the title's direct allocations and GPU-shared memory, all of
/// which live in RAM or the page file.
pub(crate) fn split_private_commit(private_commit: u64, card_local_used: u64) -> (u64, u64) {
    let card = card_local_used.min(private_commit);
    (card, private_commit - card)
}

/// `(asked for, committed)` bytes of the title's physical pages.
pub(crate) fn title_pages() -> (u64, u64) {
    (TITLE_RESERVED.load(Relaxed), TITLE_COMMITTED.load(Relaxed))
}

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
    fn private_commit_is_split_into_card_memory_and_the_rest() {
        // The 07:24 A770 run: 25483 MiB private, 12551 MiB of it VRAM.
        assert_eq!(split_private_commit(25483 << 20, 12551 << 20), (12551 << 20, 12932 << 20));
        // More card memory than private commit (another process's share, a
        // stale DXGI figure) never goes below zero.
        assert_eq!(split_private_commit(1 << 20, 2 << 20), (1 << 20, 0));
        assert_eq!(split_private_commit(0, 0), (0, 0));
    }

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
    fn title_page_counters_add_and_release_without_going_below_zero() {
        // Other tests in this process may move the counters: compare deltas.
        let (asked0, committed0) = title_pages();
        title_pages_reserved(true, 10 << 20);
        title_pages_committed(4 << 20);
        title_pages_committed(2 << 20);
        let (asked1, committed1) = title_pages();
        assert_eq!(asked1 - asked0, 10 << 20);
        assert_eq!(committed1 - committed0, 6 << 20);
        title_pages_released(6 << 20);
        title_pages_reserved(false, 10 << 20);
        assert_eq!(title_pages(), (asked0, committed0));
        // A release larger than what is counted stops at zero.
        let mut c = AtomicU64::new(1);
        sub(&c, 5);
        assert_eq!(*c.get_mut(), 0);
    }

    #[test]
    fn committed_is_cached_between_walks() {
        let first = committed();
        let second = committed();
        assert_eq!(first, second);
    }
}
