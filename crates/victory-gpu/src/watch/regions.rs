// SPDX-License-Identifier: GPL-3.0-or-later
//! The region tree (`VICTORY_REGION_TREE=1`, #4): what `VirtualQuery` said
//! of title view memory, kept so that [`super::is_view`] asks the system once
//! per view instead of at every asking of a copy's range.
//!
//! What is kept: regions `VirtualQuery` reports as `MEM_MAPPED` (the title's
//! physical pages shown through views, xmem's sections), keyed by base, with
//! their end, state and allocation base, and the generation of their shard
//! when they were kept. Nothing else: holes (reserved, free) and private
//! memory are asked every time, as before. A private allocation can be given
//! back to its placeholder with no word to us (`title_virtual_free` with
//! `MEM_PRESERVE_PLACEHOLDER` tells nothing), and an ordinary commit fills a
//! hole with no word either; a view becomes or stops being one only through
//! the runtime's map and unmap, which always tell.
//!
//! What drops regions, and only this: the runtime's words about title
//! memory, [`super::title_memory_remapped`] (a map, after it),
//! [`super::title_memory_unmapping`] (before an unmap, inside
//! [`super::title_memory_remapping`]), [`super::title_memory_allocated`] and
//! [`super::title_memory_freed`]. No event comes from the wineserver: the
//! view tree in `linux/wineserver` speeds the server's side only, and a
//! client has no channel to hear of its changes. The write watch is not one
//! of the inputs: resetting it, at every asking, changes nothing a region
//! here holds, and what the kernel says was written is still asked of it
//! every time (`kernel_written`), never kept.
//!
//! Races: an answer is kept only if no word about its shard came while it
//! was asked. A miss notes its shard's generation before asking and keeps
//! the answer only if it did not move and no change of that shard is under
//! way. A word given inside [`super::title_memory_remapping`] (an unmap is
//! told before it is done) marks its shards as changing until the change is
//! done ([`change_done`], when the runtime drops what it held), which moves
//! their generation again. Changes elsewhere leave a shard's answers alone:
//! the title maps and unmaps all the time while it streams.
//!
//! Locking: 64 shards, each a read-write lock over an ordered map, a shard
//! chosen by the 256 MiB granule of the address (a region is kept clipped to
//! the granule of the address that asked). A hit takes its shard's lock to
//! read: lookups of different granules share no lock, and those of one
//! granule do not wait for each other, only for a word about that granule.
//! A read-mostly design without locks (a published copy swapped whole) would
//! need a dependency or an epoch scheme of our own; words come rarely
//! (thousands a second at most) against lookups at every asking, so a
//! sharded lock is enough and simple. A hit allocates nothing and asks the
//! system nothing.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_MAPPED, MEMORY_BASIC_INFORMATION, VirtualQuery,
};

const SHARDS: usize = 64;
/// Granules of 256 MiB pick a shard.
const GRANULE_SHIFT: u32 = 28;

/// One region as `VirtualQuery` reported it, clipped to a granule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    pub(super) end: usize,
    pub(super) state: u32,
    pub(super) kind: u32,
    pub(super) allocation: usize,
    /// Its shard's generation when it was kept.
    pub(super) generation: u64,
}

/// A shard, alone on its cache lines.
#[repr(align(128))]
struct Shard {
    regions: RwLock<BTreeMap<usize, Region>>,
    /// Words that dropped regions of this shard, ever.
    generation: AtomicU64,
    /// Changes of this shard under way (told, not done yet).
    changing: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
}

pub(super) struct Tree {
    shards: [Shard; SHARDS],
    invalidations: AtomicU64,
}

static TREE: OnceLock<Option<Tree>> = OnceLock::new();

/// The tree, if `VICTORY_REGION_TREE=1`: read once, when it is first asked
/// for. Unset: none. Any other value (`0`, empty, `yes`): one warning, none.
pub(super) fn tree() -> Option<&'static Tree> {
    TREE.get_or_init(|| match std::env::var_os("VICTORY_REGION_TREE") {
        None => None,
        Some(v) if v == "1" => Some(Tree::new()),
        Some(v) => {
            tracing::warn!(
                "VICTORY_REGION_TREE={v:?} is not 1: the region tree stays off, the poller asks"
            );
            None
        }
    })
    .as_ref()
}

fn shard_of(at: usize) -> usize {
    (at >> GRANULE_SHIFT) % SHARDS
}

fn granule(at: usize) -> (usize, usize) {
    let lo = at >> GRANULE_SHIFT << GRANULE_SHIFT;
    (lo, lo.saturating_add(1 << GRANULE_SHIFT))
}

/// Whether `VirtualQuery`'s answer is one the tree keeps.
fn kept(info: &MEMORY_BASIC_INFORMATION) -> bool {
    info.Type == MEM_MAPPED
}

/// Takes out of `regions` those that overlap `[lo, hi)`; how many.
fn drop_overlapping(regions: &mut BTreeMap<usize, Region>, lo: usize, hi: usize) -> u64 {
    // Kept regions do not overlap: walking down from `hi`, their ends fall too.
    let gone: Vec<usize> = regions
        .range(..hi)
        .rev()
        .take_while(|(_, r)| r.end > lo)
        .map(|(&base, _)| base)
        .collect();
    for base in &gone {
        regions.remove(base);
    }
    gone.len() as u64
}

impl Tree {
    pub(super) fn new() -> Self {
        Tree {
            shards: std::array::from_fn(|_| Shard {
                regions: RwLock::new(BTreeMap::new()),
                generation: AtomicU64::new(0),
                changing: AtomicU64::new(0),
                hits: AtomicU64::new(0),
                misses: AtomicU64::new(0),
            }),
            invalidations: AtomicU64::new(0),
        }
    }

    /// The region holding `at`, as (base, region): kept, or asked of the
    /// system (and kept if it is a view and nothing changed meanwhile).
    /// `None` where `VirtualQuery` answers nothing.
    pub(super) fn query(&self, at: usize) -> Option<(usize, Region)> {
        let shard = &self.shards[shard_of(at)];
        {
            let regions = shard.regions.read().unwrap_or_else(|e| e.into_inner());
            if let Some((&base, region)) = regions.range(..=at).next_back()
                && at < region.end
            {
                shard.hits.fetch_add(1, Ordering::Relaxed);
                return Some((base, *region));
            }
        }
        shard.misses.fetch_add(1, Ordering::Relaxed);
        let generation = shard.generation.load(Ordering::Acquire);
        let quiet = shard.changing.load(Ordering::Acquire) == 0;
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        if unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) } == 0 {
            return None;
        }
        let base = info.BaseAddress as usize;
        let region = Region {
            end: base.saturating_add(info.RegionSize),
            state: info.State,
            kind: info.Type,
            allocation: info.AllocationBase as usize,
            generation,
        };
        if kept(&info) && quiet {
            let (lo, hi) = granule(at);
            let (from, to) = (base.max(lo), region.end.min(hi));
            let mut regions = shard.regions.write().unwrap_or_else(|e| e.into_inner());
            if shard.generation.load(Ordering::Acquire) == generation
                && shard.changing.load(Ordering::Acquire) == 0
            {
                drop_overlapping(&mut regions, from, to);
                regions.insert(from, Region { end: to, ..region });
            }
        }
        Some((base, region))
    }

    /// A word about `[at, at + len)`, the change done: the regions that
    /// overlap it go.
    pub(super) fn invalidate(&self, at: usize, len: usize) {
        self.invalidate_under_way(at, len, None);
    }

    /// The shards `[at, at + len)` lies in, as bits.
    fn shards_of(at: usize, len: usize) -> u64 {
        let end = at.saturating_add(len);
        let (first, last) = (at >> GRANULE_SHIFT, (end - 1) >> GRANULE_SHIFT);
        if last - first >= SHARDS {
            return u64::MAX;
        }
        (first..=last).fold(0, |bits, g| bits | 1 << (g % SHARDS))
    }

    /// [`Self::invalidate`]; with `held`, the change is still under way: the
    /// shards not yet in `held` are marked changing and put in it, until
    /// [`Self::done`] with it.
    pub(super) fn invalidate_under_way(&self, at: usize, len: usize, held: Option<&mut u64>) {
        if len == 0 {
            return;
        }
        let end = at.saturating_add(len);
        let bits = Self::shards_of(at, len);
        let mut marked = held.as_ref().map_or(0, |h| **h);
        for (i, shard) in self.shards.iter().enumerate() {
            if bits & 1 << i == 0 {
                continue;
            }
            if held.is_some() && marked & 1 << i == 0 {
                shard.changing.fetch_add(1, Ordering::AcqRel);
                marked |= 1 << i;
            }
            self.drop_in(shard, |regions| drop_overlapping(regions, at, end));
        }
        if let Some(held) = held {
            *held = marked;
        }
    }

    /// The changes marked in `held` are done: those shards keep answers
    /// again, asked from now on.
    pub(super) fn done(&self, held: u64) {
        for (i, shard) in self.shards.iter().enumerate() {
            if held & 1 << i != 0 {
                let _regions = shard.regions.write().unwrap_or_else(|e| e.into_inner());
                shard.generation.fetch_add(1, Ordering::Release);
                shard.changing.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }

    /// The allocation based at `at` is freed whole: its regions go, wherever
    /// they lie, and whatever holds `at`.
    pub(super) fn invalidate_allocation(&self, at: usize) {
        for shard in &self.shards {
            self.drop_in(shard, |regions| {
                let before = regions.len();
                regions.retain(|_, r| r.allocation != at);
                (before - regions.len()) as u64 + drop_overlapping(regions, at, at + 1)
            });
        }
    }

    fn drop_in(&self, shard: &Shard, drop: impl FnOnce(&mut BTreeMap<usize, Region>) -> u64) {
        let mut regions = shard.regions.write().unwrap_or_else(|e| e.into_inner());
        let gone = drop(&mut regions);
        // Even with nothing kept here: a miss under way must not keep its answer.
        shard.generation.fetch_add(1, Ordering::Release);
        self.invalidations.fetch_add(gone, Ordering::Relaxed);
    }

    /// [`super::is_view`] answered from the tree: the same walk over
    /// regions, holes asked of the system.
    pub(super) fn is_view(&self, start: usize, end: usize, holes: bool) -> bool {
        let mut at = start;
        loop {
            let Some((_, region)) = self.query(at) else {
                return false;
            };
            if region.kind == MEM_MAPPED {
                return true;
            }
            if region.state == MEM_COMMIT || !holes {
                return false;
            }
            let next = region.end;
            if next <= at || next >= end {
                return true;
            }
            at = next;
        }
    }

    /// The counters since the last call, and what is kept now: lookups,
    /// hits, misses (each a `VirtualQuery`), regions dropped, views kept,
    /// their committed bytes and of those, resident (sampled).
    pub(super) fn take(&self) -> [u64; 7] {
        let (mut hits, mut misses, mut views) = (0, 0, 0);
        let mut committed: Vec<(usize, usize)> = Vec::new();
        for shard in &self.shards {
            hits += shard.hits.swap(0, Ordering::Relaxed);
            misses += shard.misses.swap(0, Ordering::Relaxed);
            let regions = shard.regions.read().unwrap_or_else(|e| e.into_inner());
            views += regions.len() as u64;
            committed.extend(
                regions
                    .iter()
                    .filter(|(_, r)| r.state == MEM_COMMIT)
                    .map(|(&base, r)| (base, r.end)),
            );
        }
        let bytes: usize = committed.iter().map(|&(base, end)| end - base).sum();
        [
            hits + misses,
            hits,
            misses,
            self.invalidations.swap(0, Ordering::Relaxed),
            views,
            bytes as u64,
            resident(&committed, bytes) as u64,
        ]
    }
}

/// Of the committed `[base, end)` ranges (`bytes` in all), the bytes in the
/// working set, sampled: at most 4,096 pages a call, evenly spaced, in one
/// `QueryWorkingSetEx`.
fn resident(ranges: &[(usize, usize)], bytes: usize) -> usize {
    use windows_sys::Win32::System::ProcessStatus::{
        K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    const SAMPLES: usize = 4096;
    const PAGE: usize = 4096;
    if bytes == 0 {
        return 0;
    }
    let stride = bytes.div_ceil(SAMPLES).next_multiple_of(PAGE);
    let mut asked: Vec<PSAPI_WORKING_SET_EX_INFORMATION> =
        Vec::with_capacity(SAMPLES + ranges.len());
    // The bytes each page asked stands for.
    let mut weight: Vec<usize> = Vec::with_capacity(asked.capacity());
    for &(base, end) in ranges {
        let mut at = base;
        while at < end {
            asked.push(PSAPI_WORKING_SET_EX_INFORMATION {
                VirtualAddress: at as *mut _,
                ..Default::default()
            });
            weight.push(stride.min(end - at));
            at += stride;
        }
    }
    // SAFETY: our process, and a buffer of as many entries as told.
    let done = unsafe {
        K32QueryWorkingSetEx(
            GetCurrentProcess(),
            asked.as_mut_ptr().cast(),
            size_of_val(asked.as_slice()) as u32,
        )
    } != 0;
    if !done {
        return 0;
    }
    // SAFETY: `Flags` covers the whole block; bit 0 is "valid", in the working set.
    let valid: usize = asked
        .iter()
        .zip(&weight)
        .filter(|(a, _)| unsafe { a.VirtualAttributes.Flags } & 1 != 0)
        .map(|(_, &w)| w)
        .sum();
    valid.min(bytes)
}

thread_local! {
    /// The shards this thread marked changing, inside the change it holds
    /// ([`super::title_memory_remapping`]).
    static HELD: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The runtime's word about `[at, at + len)`, for the tree if there is one:
/// inside a change it holds, the shards stay marked until [`change_done`].
pub(super) fn told(at: usize, len: usize) {
    let Some(tree) = tree() else {
        return;
    };
    if super::CHANGING.get().0 {
        let mut held = HELD.get();
        tree.invalidate_under_way(at, len, Some(&mut held));
        HELD.set(held);
    } else {
        tree.invalidate(at, len);
    }
}

/// The change this thread held is done.
pub(super) fn change_done() {
    let Some(tree) = tree() else {
        return;
    };
    let held = HELD.replace(0);
    if held != 0 {
        tree.done(held);
    }
}

/// The tree's line of every second (`VICTORY_REGION_TREE=1`); nothing
/// without it.
pub(crate) fn line() {
    let Some(tree) = tree() else {
        return;
    };
    let [lookups, hits, misses, dropped, views, committed, resident] = tree.take();
    tracing::info!(
        "regions lookups={lookups} hits={hits} misses={misses} dropped={dropped} views={views} \
         view_committed_mb={} view_resident_mb={}",
        committed >> 20,
        resident >> 20
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_WRITE, MEM_PRIVATE, MEM_RELEASE, MEM_RESERVE,
        MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFileEx, PAGE_READWRITE, UnmapViewOfFile, VirtualAlloc,
        VirtualFree,
    };

    const SIZE: usize = 4 * 64 * 1024;

    /// A pagefile view of `SIZE` bytes, at `at` if given.
    fn map(at: Option<usize>) -> usize {
        // SAFETY: a new section, mapped; the view holds it.
        unsafe {
            let section = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                SIZE as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let view = MapViewOfFileEx(
                section,
                FILE_MAP_WRITE,
                0,
                0,
                SIZE,
                at.map_or(std::ptr::null(), |a| a as *const _),
            );
            CloseHandle(section);
            view.Value as usize
        }
    }

    fn unmap(at: usize) {
        // SAFETY: a view of ours.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: at as *mut _,
            })
        };
    }

    /// Private memory at `at` in place of what was there.
    fn private(at: usize) -> bool {
        // SAFETY: an address just given up; nothing else of ours lies there.
        unsafe {
            VirtualAlloc(
                at as *const _,
                SIZE,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            ) as usize
                == at
        }
    }

    fn release(at: usize) {
        // SAFETY: an allocation of ours.
        unsafe { VirtualFree(at as *mut _, 0, MEM_RELEASE) };
    }

    fn asked(at: usize) -> u32 {
        // SAFETY: plain data, a valid out pointer.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        assert_ne!(
            unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) },
            0
        );
        info.Type
    }

    fn misses(tree: &Tree) -> u64 {
        tree.shards
            .iter()
            .map(|s| s.misses.load(Ordering::Relaxed))
            .sum()
    }

    /// Kept, a region answers without the system: told nothing, the tree
    /// still says "view" where `VirtualQuery` says private memory now. Told
    /// of the unmap, it asks again and says what the system says.
    #[test]
    fn a_hit_is_not_asked_again_until_a_word_drops_it() {
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        assert!(tree.is_view(at, at + SIZE, true));
        let asked_before = misses(&tree);
        assert!(tree.is_view(at + 64 * 1024, at + SIZE, true));
        assert_eq!(misses(&tree), asked_before, "a hit asks nothing");

        unmap(at);
        if !private(at) {
            return; // another thread took the address
        }
        assert_eq!(asked(at), MEM_PRIVATE);
        // Stale on purpose: no word yet.
        assert_eq!(tree.query(at).map(|(_, r)| r.kind), Some(MEM_MAPPED));

        tree.invalidate(at, SIZE);
        let (_, now) = tree.query(at).unwrap();
        assert_eq!(now.kind, asked(at));
        assert!(!tree.is_view(at, at + SIZE, true));
        release(at);
    }

    /// Map, unmap, map again: each word drops what the tree held, and every
    /// answer after a word is the system's.
    #[test]
    fn words_of_map_unmap_and_remap_drop_regions() {
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        let (base, first) = tree.query(at).unwrap();
        assert_eq!((base, first.kind), (at, MEM_MAPPED));
        let kept = first.generation;

        // Unmapped, told; private memory there now.
        tree.invalidate(at, SIZE);
        unmap(at);
        if !private(at) {
            return;
        }
        assert!(!tree.is_view(at, at + SIZE, true));
        // Freed whole, told by its base; a view there again, told.
        tree.invalidate_allocation(at);
        release(at);
        if map(Some(at)) != at {
            return;
        }
        tree.invalidate(at, SIZE);
        let (_, again) = tree.query(at).unwrap();
        assert_eq!(again.kind, MEM_MAPPED);
        assert!(
            again.generation > kept,
            "kept after the words: {} then {}",
            kept,
            again.generation
        );
        assert!(tree.is_view(at, at + SIZE, true));
        tree.invalidate(at, SIZE);
        unmap(at);
    }

    /// Whether asking about `at` twice asks the system twice: the first
    /// answer was not kept.
    fn asked_twice(tree: &Tree, at: usize) -> bool {
        tree.query(at);
        let before = misses(tree);
        tree.query(at);
        misses(tree) != before
    }

    /// Told inside a change (an unmap is told before it is done), the shard
    /// keeps nothing until the change is done; then it keeps again.
    #[test]
    fn nothing_is_kept_while_a_change_is_under_way() {
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        let mut held = 0;
        tree.invalidate_under_way(at, SIZE, Some(&mut held));
        assert_ne!(held, 0);
        assert!(
            asked_twice(&tree, at),
            "kept while the change was under way"
        );
        // Told again in the same change: marked once.
        tree.invalidate_under_way(at, SIZE, Some(&mut held));
        tree.done(held);
        assert!(!asked_twice(&tree, at), "not kept once the change was done");
        unmap(at);
    }

    /// A change under way in one granule leaves another's answers kept.
    #[test]
    fn a_change_elsewhere_leaves_a_shard_alone() {
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        let mut held = 0;
        // A granule whose shard is not `at`'s.
        let elsewhere = (at >> GRANULE_SHIFT ^ 1) << GRANULE_SHIFT;
        tree.invalidate_under_way(elsewhere, 64 * 1024, Some(&mut held));
        assert_eq!(held & 1 << shard_of(at), 0);
        assert!(
            !asked_twice(&tree, at),
            "a change elsewhere stopped this shard keeping"
        );
        tree.done(held);
        unmap(at);
    }

    /// A word over a range wider than all the granules drops what it covers
    /// from every shard.
    #[test]
    fn a_word_without_end_reaches_every_shard() {
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        tree.query(at);
        tree.invalidate(0, usize::MAX);
        let before = misses(&tree);
        tree.query(at);
        assert_eq!(misses(&tree), before + 1);
        unmap(at);
    }

    /// The lookup path: a kept region against `VirtualQuery`, ns per lookup,
    /// one thread then eight on the same view.
    #[test]
    #[ignore = "benchmark"]
    fn a_hit_against_the_system() {
        const N: usize = 1_000_000;
        let tree = Tree::new();
        let at = map(None);
        assert_ne!(at, 0);
        tree.query(at);
        let time = |f: &(dyn Fn() + Sync), threads: usize| {
            let began = std::time::Instant::now();
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        for _ in 0..N / threads {
                            f();
                        }
                    });
                }
            });
            began.elapsed().as_nanos() as f64 / N as f64
        };
        for threads in [1, 8] {
            let hit = time(
                &|| assert!(tree.is_view(std::hint::black_box(at), at + SIZE, true)),
                threads,
            );
            let system = time(
                &|| assert_eq!(asked(std::hint::black_box(at)), MEM_MAPPED),
                threads,
            );
            println!(
                "{threads} thread(s): tree hit {hit:.1} ns, VirtualQuery {system:.1} ns per lookup"
            );
        }
        unmap(at);
    }
}
