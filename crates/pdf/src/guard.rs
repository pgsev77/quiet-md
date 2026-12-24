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
    /// Pixels of child canvases made so far.
    children: Cell<u64>,
    /// Wide tiles of the transparency groups pushed so far.
    layers: Cell<u64>,
    stop: Cell<Option<Error>>,
    pub(crate) skipped_images: Cell<u32>,
    /// In process: what an inline image may decompress to (`budget`; indirect ones are counted
    /// with the page before it is drawn).
    inline_cap: Option<u64>,
    /// In process: images the page's count refused (`budget::Budget::refused`).
    refused: Option<std::sync::Arc<std::sync::Mutex<std::collections::HashSet<hayro_interpret::hayro_syntax::object::ObjectIdentifier>>>>,
}

/// The unwind payload that ends a tripped page.
struct Stop;

impl Guard {
    pub(crate) fn new(limits: &Limits, cancel: Option<&Cancel>) -> Self {
        Guard { limits: limits.clone(), cancel: cancel.cloned(), started: Instant::now(), steps: Cell::new(0), ink: Cell::new(0.), children: Cell::new(0), layers: Cell::new(0), stop: Cell::new(None), skipped_images: Cell::new(0), inline_cap: None, refused: None }
    }

    /// In process: the budget's caps for images (see the fields).
    pub(crate) fn in_process(mut self, b: Option<&crate::budget::Budget>, cap: u64) -> Self {
        self.inline_cap = b.map(|_| cap);
        self.refused = b.map(|b| b.refused.clone());
        self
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

    /// A canvas of `pixels` the file asks for (a pattern cell, an image's layer): past the cap, or
    /// all of them together past theirs, the page stops.
    pub(crate) fn canvas(&self, pixels: u64) {
        let all = self.children.get().saturating_add(pixels);
        self.children.set(all);
        if pixels > self.limits.max_pixels || all > self.limits.max_child_pixels { self.trip(Error::TooLarge) }
    }

    /// A transparency group on a canvas of `pixels`: past `Limits::max_layer_tiles` the page stops.
    pub(crate) fn layer(&self, pixels: u64) {
        let all = self.layers.get().saturating_add(pixels.div_ceil(1024));
        self.layers.set(all);
        if all > self.limits.max_layer_tiles { self.trip(Error::TooComplex) }
    }

    /// An image of `pixels` (its stream `s`) before it is decoded: past the cap, or in process an
    /// inline one that would decompress past it, it is left out (the page goes on).
    pub(crate) fn image(&self, pixels: u64, s: &hayro_interpret::hayro_syntax::object::Stream<'_>) -> bool {
        let id = s.obj_id();
        let inline = id.obj_number == 0;
        let over = pixels > self.limits.max_image_pixels || (inline && self.inline_cap.is_some_and(|c| crate::budget::decoded_len(s, c).is_none()))
            || (!inline && self.refused.as_ref().is_some_and(|r| r.lock().unwrap_or_else(|e| e.into_inner()).contains(&id)));
        if !over { return true }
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
