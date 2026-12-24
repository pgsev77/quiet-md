//! What one call may cost. The engine has no limits of its own, so the device it draws into counts
//! every call (`step`), checks the deadline and the cancel flag every so often, and refuses canvases
//! and images over the pixel caps. Tripping stops the page: where unwinding is on, at once (an unwind
//! with a `Stop` payload, which `run` catches and turns into the error); in the web build, which
//! aborts on panic, by drawing nothing more until the interpreter reaches the end of the page.
//! Memory a decoder allocates before we see it (a compressed stream that inflates to gigabytes) is
//! out of reach here: that is what the worker process is for (`crate::worker`).

use crate::{Cancel, Error, Limits};
use std::cell::Cell;
use web_time::Instant;

pub(crate) struct Guard {
    limits: Limits,
    cancel: Option<Cancel>,
    started: Instant,
    steps: Cell<u64>,
    ink: Cell<f64>,
    stop: Cell<Option<Error>>,
    pub(crate) skipped_images: Cell<u32>,
}

/// The unwind payload that ends a tripped page.
struct Stop;

impl Guard {
    pub(crate) fn new(limits: &Limits, cancel: Option<&Cancel>) -> Self {
        Guard { limits: limits.clone(), cancel: cancel.cloned(), started: Instant::now(), steps: Cell::new(0), ink: Cell::new(0.), stop: Cell::new(None), skipped_images: Cell::new(0) }
    }

    /// One device call. False once the guard has tripped: draw nothing.
    pub(crate) fn step(&self) -> bool {
        if self.tripped() { return false }
        let n = self.steps.get() + 1;
        self.steps.set(n);
        if n > self.limits.max_ops { self.trip(Error::TooComplex) } else if n.is_multiple_of(64) { self.check() }
        !self.tripped()
    }

    /// A canvas that has had `canvas` pixels of outline so far: past `Limits::max_ink` the page
    /// stops. Every canvas of the page together may have ten times that.
    pub(crate) fn ink(&self, canvas: f64) -> bool {
        if canvas > self.limits.max_ink || self.ink.get() > self.limits.max_ink * 10. { self.trip(Error::TooComplex) }
        !self.tripped()
    }

    /// `px` more pixels of outline anywhere on the page (for the page-wide cap).
    pub(crate) fn inked(&self, px: f64) { self.ink.set(self.ink.get() + px) }

    /// Checks the cancel flag and the deadline.
    pub(crate) fn check(&self) {
        if self.cancel.as_ref().is_some_and(Cancel::is_cancelled) { self.trip(Error::Cancelled) }
        else if self.started.elapsed() > self.limits.time { self.trip(Error::TimedOut) }
    }

    /// A canvas of `pixels` the file asks for (a pattern cell, a stencil): past the cap the page stops.
    pub(crate) fn canvas(&self, pixels: u64) {
        if pixels > self.limits.max_pixels { self.trip(Error::TooLarge) }
    }

    /// An image of `pixels` before it is decoded: past the cap it is left out (the page goes on).
    pub(crate) fn image(&self, pixels: u64) -> bool {
        if pixels <= self.limits.max_image_pixels { return true }
        self.skipped_images.set(self.skipped_images.get() + 1);
        false
    }

    fn tripped(&self) -> bool {
        let e = self.stop.take();
        let t = e.is_some();
        self.stop.set(e);
        t
    }

    fn trip(&self, e: Error) {
        if !self.tripped() { self.stop.set(Some(e)) }
        #[cfg(panic = "unwind")]
        std::panic::resume_unwind(Box::new(Stop));
    }

    /// Runs `f` under the guard: its result, the error the guard tripped with, or `Error::Engine` for a
    /// panic inside the engine (a few files reach unwraps in vello_common 0.4).
    pub(crate) fn run<T>(&self, f: impl FnOnce() -> T) -> Result<T, Error> {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        if let Some(e) = self.stop.take() { return Err(e) }
        match r {
            Ok(v) => Ok(v),
            Err(p) if p.is::<Stop>() => Err(Error::Cancelled),
            Err(p) => Err(Error::Engine(p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default())),
        }
    }
}
