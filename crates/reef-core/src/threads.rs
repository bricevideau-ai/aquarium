//! Threads that work while the viewer draws, and leave it the processor whenever it wants it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// Let the other threads of the computer go first from now on, this one works in what they leave.
#[cfg(windows)]
pub fn step_back() {
    const THREAD_PRIORITY_LOWEST: i32 = -2;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    }
    // SAFETY: both take and return plain numbers, and the handle stands for the calling thread. If it fails, the
    // thread goes on as before.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
}

/// Elsewhere all threads count the same.
#[cfg(not(windows))]
pub fn step_back() {}

/// One thread for every `share` that the computer has, which [`step_back`].
pub fn pool(name: &'static str, share: usize) -> rayon::ThreadPool {
    let all = std::thread::available_parallelism().map_or(2, |n| n.get());
    rayon::ThreadPoolBuilder::new()
        .num_threads((all / share).max(2))
        .thread_name(move |i| format!("{name}-{i}"))
        .start_handler(|_| step_back())
        .build()
        .expect("threads to work in the background")
}

/// While a viewer draws, a flow takes one thread in so many: with all of them a picture of a large tank takes more than
/// twice as long.
pub(crate) const FOR_FLOW: usize = 4;

/// A viewer draws while the simulation works.
static VIEWED: AtomicBool = AtomicBool::new(false);
/// So many threads are at work on something that takes most of the memory's speed.
static HEAVY: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn a_viewer_draws() {
    VIEWED.store(true, Ordering::Relaxed);
}

pub(crate) fn is_viewed() -> bool {
    VIEWED.load(Ordering::Relaxed)
}

/// Something that reads and writes a lot of memory goes on for as long as this lives.
pub(crate) struct Heavy;

impl Heavy {
    pub fn begin() -> Self {
        HEAVY.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for Heavy {
    fn drop(&mut self) {
        HEAVY.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Wait for [`Heavy`] work to end if a viewer draws, unless `hurried` says not to: with two such things at once the
/// drawing gets too little of the memory.
pub(crate) fn let_heavy_pass(hurried: impl Fn() -> bool) {
    while is_viewed() && HEAVY.load(Ordering::Relaxed) > 0 && !hurried() {
        std::thread::sleep(Duration::from_millis(1));
    }
}
