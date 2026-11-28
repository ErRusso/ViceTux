//! A fixed set of worker threads taking jobs from a queue of the caller's,
//! with a watchdog that replaces a worker whose thread ended (#5).
//!
//! A worker's thread can end in the middle of a job: under Proton,
//! vkd3d-proton recursed until the stack ran out on some title pipelines
//! (`library::LOST_FILE`), and a panic unwinds it as well. The job it held is
//! handed to [`Hooks::died`] (the pipelines' watchdog wrote it down as lost)
//! and another worker of the same kind takes the dead one's place, always:
//! the set never shrinks, so the queue never stalls behind dead workers.
//! Replacements are paced instead ([`REPLACE_EVERY`]) so that jobs that
//! kill every worker cannot spin up threads without end.
//!
//! What a job produces is the caller's: the pool only decides which thread
//! runs it. Results that depend on which worker, or in which order, would
//! not be the pool's doing; a job is run once, by one worker, whole.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the watchdog looks at the workers.
const WATCH_EVERY: Duration = Duration::from_millis(250);
/// After this many replacements in a row, each next one waits this long
/// behind the last (a worker killed by every job it takes).
const REPLACE_FREELY: u32 = 64;
const REPLACE_EVERY: Duration = Duration::from_secs(1);

/// What the pool's threads do: `next` waits for and takes a job for a
/// worker (`true`: one of the kind that takes only some jobs, the caller's
/// queue decides which), `run` does it, `finished` follows a job that was
/// run to its end, `died` one whose worker's thread ended with it.
pub(super) struct Hooks<J> {
    pub(super) name: &'static str,
    pub(super) next: Box<dyn Fn(bool) -> J + Send + Sync>,
    pub(super) run: Box<dyn Fn(&J) + Send + Sync>,
    pub(super) finished: Box<dyn Fn(&J) + Send + Sync>,
    pub(super) died: Box<dyn Fn(&J, usize) + Send + Sync>,
    /// Whether a worker of this kind runs at the lowest priority (else
    /// below normal).
    pub(super) lowest: Box<dyn Fn(bool) -> bool + Send + Sync>,
    pub(super) stack: Option<usize>,
}

/// A worker: its thread (a handle of its own, to tell it has ended), its
/// index and kind, and the job it is running.
struct Worker<J> {
    thread: usize,
    index: usize,
    only_some: bool,
    running: Option<J>,
}

pub(super) struct Pool<J> {
    hooks: Hooks<J>,
    workers: Mutex<Vec<Worker<J>>>,
    /// Replacements so far, and when the last was made.
    replaced: Mutex<(u32, Option<Instant>)>,
}

impl<J: Clone + Send + Sync + 'static> Pool<J> {
    /// Starts `all` workers (the last `only_some` of them of the kind that
    /// takes only some jobs) and the watchdog. `None` if no worker started.
    pub(super) fn start(hooks: Hooks<J>, all: usize, only_some: usize) -> Option<Arc<Self>> {
        let pool = Arc::new(Pool {
            hooks,
            workers: Mutex::new(Vec::new()),
            replaced: Mutex::new((0, None)),
        });
        let mut running = false;
        for i in 0..all {
            running |= pool.spawn(i, i >= all - only_some.min(all));
        }
        if !running {
            return None;
        }
        let watched = pool.clone();
        let _ = std::thread::Builder::new()
            .name(format!("{}-watch", pool.hooks.name))
            .spawn(move || {
                loop {
                    std::thread::sleep(WATCH_EVERY);
                    watched.watch();
                }
            });
        Some(pool)
    }

    /// Workers whose threads are alive now.
    #[cfg(test)]
    pub(super) fn alive(&self) -> usize {
        self.workers.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Replacements made so far.
    #[cfg(test)]
    pub(super) fn replaced(&self) -> u32 {
        self.replaced.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    /// Whether worker `index` started.
    fn spawn(self: &Arc<Self>, index: usize, only_some: bool) -> bool {
        let mut builder = std::thread::Builder::new().name(format!("{}-{index}", self.hooks.name));
        if let Some(size) = self.hooks.stack {
            builder = builder.stack_size(size);
        }
        let pool = self.clone();
        let spawned = builder.spawn(move || {
            use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
            use windows::Win32::System::Threading::*;
            let mut thread = HANDLE::default();
            // SAFETY: plain calls on our own thread and process.
            let duplicated = unsafe {
                let priority = if (pool.hooks.lowest)(only_some) {
                    THREAD_PRIORITY_LOWEST
                } else {
                    THREAD_PRIORITY_BELOW_NORMAL
                };
                let _ = SetThreadPriority(GetCurrentThread(), priority);
                DuplicateHandle(
                    GetCurrentProcess(),
                    GetCurrentThread(),
                    GetCurrentProcess(),
                    &mut thread,
                    0,
                    false,
                    DUPLICATE_SAME_ACCESS,
                )
                .is_ok()
            };
            let thread = thread.0 as usize;
            let slot = |f: &mut dyn FnMut(&mut Worker<J>)| {
                let mut workers = pool.workers.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(w) = workers.iter_mut().find(|w| w.thread == thread) {
                    f(w);
                }
            };
            if duplicated {
                pool.workers
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(Worker {
                        thread,
                        index,
                        only_some,
                        running: None,
                    });
            }
            loop {
                let job = (pool.hooks.next)(only_some);
                slot(&mut |w| w.running = Some(job.clone()));
                (pool.hooks.run)(&job);
                slot(&mut |w| w.running = None);
                (pool.hooks.finished)(&job);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "no pipeline worker");
            return false;
        }
        true
    }

    /// One look: the workers whose threads ended are taken out, their jobs
    /// handed to [`Hooks::died`], and each is replaced.
    fn watch(self: &Arc<Self>) {
        use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::WaitForSingleObject;
        let dead: Vec<Worker<J>> = {
            let mut workers = self.workers.lock().unwrap_or_else(|e| e.into_inner());
            let mut dead = Vec::new();
            let mut i = 0;
            while i < workers.len() {
                // SAFETY: a handle of ours, closed only below.
                if unsafe { WaitForSingleObject(HANDLE(workers[i].thread as *mut _), 0) }
                    == WAIT_OBJECT_0
                {
                    dead.push(workers.swap_remove(i));
                } else {
                    i += 1;
                }
            }
            dead
        };
        for w in dead {
            // SAFETY: the handle the worker duplicated for us.
            let _ = unsafe { CloseHandle(HANDLE(w.thread as *mut _)) };
            match &w.running {
                Some(job) => (self.hooks.died)(job, w.index),
                None => tracing::warn!(
                    worker = w.index,
                    "a pipeline worker ended between pipelines: replaced"
                ),
            }
            self.pace();
            self.spawn(w.index, w.only_some);
        }
    }

    /// Waits before a replacement past the first [`REPLACE_FREELY`].
    fn pace(&self) {
        let wait = {
            let mut replaced = self.replaced.lock().unwrap_or_else(|e| e.into_inner());
            replaced.0 += 1;
            let wait = match replaced.1 {
                Some(last) if replaced.0 > REPLACE_FREELY => {
                    REPLACE_EVERY.saturating_sub(last.elapsed())
                }
                _ => Duration::ZERO,
            };
            if replaced.0 == REPLACE_FREELY + 1 {
                tracing::warn!(
                    pool = self.hooks.name,
                    "workers keep dying: replaced one a second from now on"
                );
            }
            replaced.1 = Some(Instant::now() + wait);
            wait
        };
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::Condvar;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A synthetic queue: jobs are numbers, each producing a value of its
    /// own (`job * 31 + 7`) after `slow` ms; some panic, some end their
    /// thread outright as a stack overflow would.
    #[derive(Default)]
    struct Work {
        queue: Mutex<VecDeque<u32>>,
        more: Condvar,
        results: Mutex<BTreeMap<u32, u64>>,
        lost: Mutex<Vec<u32>>,
        done: Condvar,
        ran_by: Mutex<BTreeMap<u32, usize>>,
    }

    #[derive(Clone, Copy)]
    enum Kind {
        Plain,
        Slow,
        Panics,
        EndsThread,
    }

    fn kind(job: u32) -> Kind {
        match job % 10 {
            3 => Kind::Panics,
            7 => Kind::EndsThread,
            5 => Kind::Slow,
            _ => Kind::Plain,
        }
    }

    fn hooks(work: &Arc<Work>, workers_seen: Arc<AtomicUsize>) -> Hooks<u32> {
        let (next, run, finished, died) = (work.clone(), work.clone(), work.clone(), work.clone());
        Hooks {
            name: "victory-test-pool",
            next: Box::new(move |_| {
                let mut queue = next.queue.lock().unwrap();
                loop {
                    if let Some(job) = queue.pop_front() {
                        return job;
                    }
                    queue = next.more.wait(queue).unwrap();
                }
            }),
            run: Box::new(move |&job| {
                let me = workers_seen.fetch_add(1, Ordering::Relaxed);
                run.ran_by.lock().unwrap().insert(job, me);
                match kind(job) {
                    Kind::Panics => panic!("synthetic job {job} panics"),
                    Kind::EndsThread => {
                        // As the stack overflow did: the thread ends with no unwinding.
                        // SAFETY: ends this test worker's thread only.
                        unsafe { windows::Win32::System::Threading::ExitThread(1) }
                    }
                    Kind::Slow => std::thread::sleep(Duration::from_millis(30)),
                    Kind::Plain => {}
                }
                run.results
                    .lock()
                    .unwrap()
                    .insert(job, u64::from(job) * 31 + 7);
            }),
            finished: Box::new(move |_| finished.done.notify_all()),
            died: Box::new(move |&job, _| {
                died.lost.lock().unwrap().push(job);
                died.done.notify_all();
            }),
            lowest: Box::new(|_| false),
            stack: None,
        }
    }

    /// Runs jobs `0..n` on `workers` workers; their results by job, the jobs
    /// lost, and the pool.
    fn run_all(n: u32, workers: usize) -> (BTreeMap<u32, u64>, Vec<u32>, Arc<Pool<u32>>) {
        let work = Arc::new(Work::default());
        work.queue.lock().unwrap().extend(0..n);
        let pool =
            Pool::start(hooks(&work, Arc::new(AtomicUsize::new(0))), workers, 0).expect("workers");
        work.more.notify_all();
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut results = work.results.lock().unwrap();
        loop {
            let lost = work.lost.lock().unwrap().len();
            if results.len() + lost == n as usize {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "stalled: {} of {n} done, {lost} lost",
                results.len()
            );
            results = work
                .done
                .wait_timeout(results, Duration::from_millis(50))
                .unwrap()
                .0;
        }
        let mut lost = work.lost.lock().unwrap().clone();
        lost.sort_unstable();
        (results.clone(), lost, pool)
    }

    /// Whatever the number of workers, every job is run once, those that
    /// kill their worker are lost and only those, each result is the same,
    /// and the pool is back at its size.
    #[test]
    fn results_do_not_depend_on_the_workers() {
        const N: u32 = 200;
        let expected_lost: Vec<u32> = (0..N)
            .filter(|&j| matches!(kind(j), Kind::Panics | Kind::EndsThread))
            .collect();
        let mut first: Option<BTreeMap<u32, u64>> = None;
        for workers in [1, 4, 16] {
            let (results, lost, pool) = run_all(N, workers);
            assert_eq!(lost, expected_lost, "{workers} workers");
            assert_eq!(results.len() + lost.len(), N as usize);
            assert!(results.iter().all(|(&j, &v)| v == u64::from(j) * 31 + 7));
            if let Some(first) = &first {
                assert_eq!(&results, first, "{workers} workers gave other results");
            }
            first = Some(results);
            // Every death replaced: back at full strength once the watchdog looked.
            let deadline = Instant::now() + Duration::from_secs(10);
            while pool.alive() < workers {
                assert!(
                    Instant::now() < deadline,
                    "{} of {workers} workers alive",
                    pool.alive()
                );
                std::thread::sleep(WATCH_EVERY);
            }
            assert_eq!(pool.replaced() as usize, expected_lost.len());
        }
    }

    /// More deaths than the old cap of 64 replacements: the queue still
    /// drains (the cap had left a pool with no workers and a queue that
    /// never moved).
    #[test]
    fn a_pool_outlives_more_deaths_than_it_has_workers() {
        let work = Arc::new(Work::default());
        // 80 jobs that end their thread, then 20 plain ones.
        let killers: Vec<u32> = (0..80).map(|i| i * 10 + 7).collect();
        let plain: Vec<u32> = (0..20).map(|i| i * 10).collect();
        work.queue
            .lock()
            .unwrap()
            .extend(killers.iter().chain(&plain));
        let pool = Pool::start(hooks(&work, Arc::new(AtomicUsize::new(0))), 2, 0).expect("workers");
        work.more.notify_all();
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let (done, lost) = (
                work.results.lock().unwrap().len(),
                work.lost.lock().unwrap().len(),
            );
            if done == plain.len() && lost == killers.len() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "stalled: {done} done, {lost} lost"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(pool.replaced() >= 80);
    }
}
