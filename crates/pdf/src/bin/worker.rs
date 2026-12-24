//! The PDF worker process (`quiet_pdf::worker`). Its heap is capped: past the cap the allocator says
//! no, which aborts the process, and the parent reports `Error::OutOfMemory` and starts another. The
//! cap comes from QUIET_PDF_WORKER_MEMORY (bytes), 1 GiB when unset.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Capped;

static USED: AtomicUsize = AtomicUsize::new(0);
static CAP: AtomicUsize = AtomicUsize::new(usize::MAX);

impl Capped {
    fn take(&self, n: usize) -> bool {
        let before = USED.fetch_add(n, Ordering::Relaxed);
        if before + n <= CAP.load(Ordering::Relaxed) { return true }
        USED.fetch_sub(n, Ordering::Relaxed);
        // Unbuffered and allocation-free, so it can't recurse; the parent looks for this line.
        use std::io::Write;
        let _ = std::io::stderr().write_all(b"quiet-pdf-worker: memory cap\n");
        false
    }
}

// SAFETY: forwards to the system allocator; only counts, and refuses past the cap.
unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !self.take(l.size()) { return std::ptr::null_mut() }
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !self.take(l.size()) { return std::ptr::null_mut() }
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        USED.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() && !self.take(new - l.size()) { return std::ptr::null_mut() }
        let q = unsafe { System.realloc(p, l, new) };
        if q.is_null() { if new > l.size() { USED.fetch_sub(new - l.size(), Ordering::Relaxed); } }
        else if new < l.size() { USED.fetch_sub(l.size() - new, Ordering::Relaxed); }
        q
    }
}

#[global_allocator]
static ALLOC: Capped = Capped;

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    if std::env::args().nth(1).as_deref() != Some(quiet_pdf::worker::ARG) {
        eprintln!("quiet-pdf-worker: started by Quiet to read PDF files; not meant to be run by hand");
        std::process::exit(2);
    }
    let cap = std::env::var("QUIET_PDF_WORKER_MEMORY").ok().and_then(|v| v.parse().ok()).unwrap_or(1usize << 30);
    CAP.store(cap, Ordering::Relaxed);
    quiet_pdf::worker::serve(quiet_pdf::Fonts::default());
}
