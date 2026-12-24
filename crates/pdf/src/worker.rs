//! The same calls as `Document`, run in a child process (`quiet-pdf-worker`, src/bin/worker.rs) so a
//! hostile file can cost neither the app's memory nor its life. The child caps its own heap (an
//! allocator that refuses past `memory`; the refusal aborts it) and the parent gives every call a
//! deadline and kills the child past it. A dead child is started again, and the file reopened, on
//! the next call, so one bad page doesn't take the document with it. Cancelling a call sends the
//! child a message its reader thread passes to the running call (`Cancel`), so cancelling is cheap.
//!
//! Wire format, both ways: a frame is a little-endian u32 length and that many bytes of JSON, then
//! a u32 length and that many raw bytes (the file going in, the pixels coming out, else empty).

use crate::{Annotation, Bitmap, Cancel, Document, Error, Fonts, Limits, Link, Options, OutlineItem, PageInfo, Reader, RenderRequest, TextPage};
use serde::{Deserialize, Serialize};
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The argument the worker binary is started with.
pub const ARG: &str = "--quiet-pdf-worker";

/// Any binary can be the worker: install `Capped` as its global allocator and, first thing in
/// `main`, hand over when started with `ARG`:
///
/// ```ignore
/// #[global_allocator]
/// static ALLOC: quiet_pdf::worker::Capped = quiet_pdf::worker::Capped;
/// fn main() {
///     if std::env::args().nth(1).as_deref() == Some(quiet_pdf::worker::ARG) { return quiet_pdf::worker::main(fonts) }
///     …
/// }
/// ```
///
/// Without the argument nothing is capped: the allocator only counts.
pub fn main(fonts: Fonts) {
    let cap = std::env::var("QUIET_PDF_WORKER_MEMORY").ok().and_then(|v| v.parse().ok()).unwrap_or(1usize << 30);
    CAP.store(cap, Ordering::Relaxed);
    quiet();
    serve(fonts);
}

/// A crash in the worker shows no dialog and leaves no report: the parent tells the caller.
fn quiet() {
    // The cap ends in abort(): leave at once instead, without a crash report (after PR 890).
    #[cfg(unix)]
    {
        unsafe extern "C" { fn signal(sig: i32, handler: usize) -> usize; fn _exit(code: i32) -> !; }
        extern "C" fn leave(_: i32) { unsafe { _exit(3) } }
        const SIGABRT: i32 = 6;
        unsafe { signal(SIGABRT, leave as extern "C" fn(i32) as usize); }
    }
    #[cfg(windows)]
    {
        // SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX (after PR 890 by vinhnt21).
        unsafe extern "system" { fn SetErrorMode(mode: u32) -> u32; }
        unsafe { SetErrorMode(0x0001 | 0x0002 | 0x8000); }
    }
}

static USED: AtomicUsize = AtomicUsize::new(0);
static CAP: AtomicUsize = AtomicUsize::new(usize::MAX);

/// The worker's allocator: counts every allocation and, in a worker (`main`), refuses past the cap
/// (QUIET_PDF_WORKER_MEMORY bytes, 1 GiB when unset), which aborts the process; the parent reports
/// `Error::OutOfMemory` and starts another. Everything allocated is counted, not just big blocks,
/// so a file can't get past it in small pieces.
pub struct Capped;

impl Capped {
    fn take(&self, n: usize) -> bool {
        let before = USED.fetch_add(n, Ordering::Relaxed);
        if before + n <= CAP.load(Ordering::Relaxed) { return true }
        USED.fetch_sub(n, Ordering::Relaxed);
        // Unbuffered and allocation-free, so it can't recurse; the parent looks for this line.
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

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    /// The file comes as the frame's bytes.
    Open { password: Option<String>, limits: Limits },
    Render(RenderRequest),
    Text(usize),
    Outline,
    Links(usize),
    Annotations(usize),
    /// Cancels call `id` if it is still running; no reply.
    Cancel(u64),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Reply {
    /// The pages, and whether the file was rebuilt (`Reader::repaired`).
    Opened(Vec<PageInfo>, bool),
    /// The pixels come as the frame's bytes.
    Rendered(Bitmap),
    Text(TextPage),
    Outline(Vec<OutlineItem>),
    Links(Vec<Link>),
    Annotations(Vec<Annotation>),
    Failed(Error),
}

pub fn write_frame(w: &mut impl Write, id: u64, json: &impl Serialize, bytes: &[u8]) -> std::io::Result<()> {
    let j = serde_json::to_vec(&(id, json)).map_err(std::io::Error::other)?;
    w.write_all(&(j.len() as u32).to_le_bytes())?;
    w.write_all(&j)?;
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(bytes)?;
    w.flush()
}

pub fn read_frame<T: for<'de> Deserialize<'de>>(r: &mut impl Read) -> std::io::Result<(u64, T, Vec<u8>)> {
    let mut len = [0u8; 4];
    let mut chunk = |r: &mut dyn Read| -> std::io::Result<Vec<u8>> {
        r.read_exact(&mut len)?;
        let mut v = vec![0; u32::from_le_bytes(len) as usize];
        r.read_exact(&mut v)?;
        Ok(v)
    };
    let j = chunk(r)?;
    let b = chunk(r)?;
    let (id, t) = serde_json::from_slice(&j).map_err(std::io::Error::other)?;
    Ok((id, t, b))
}

/// The child's side: reads requests from stdin, answers on stdout, until stdin closes. Requests run
/// one at a time on a thread with a large stack (deeply nested forms recurse); a reader thread keeps
/// listening for `Cancel` meanwhile.
pub fn serve(fonts: Fonts) {
    let (tx, rx) = channel::<(u64, Request, Vec<u8>)>();
    let current: Arc<Mutex<(u64, Cancel)>> = Arc::new(Mutex::new((0, Cancel::new())));
    let cur = current.clone();
    std::thread::spawn(move || {
        let mut input = BufReader::new(std::io::stdin().lock());
        while let Ok((id, req, bytes)) = read_frame::<Request>(&mut input) {
            if let Request::Cancel(which) = req {
                let c = cur.lock().unwrap_or_else(|e| e.into_inner());
                if c.0 == which { c.1.cancel() }
                continue;
            }
            if tx.send((id, req, bytes)).is_err() { break }
        }
    });
    let work = std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        let mut out = BufWriter::new(std::io::stdout().lock());
        let mut doc: Option<Document> = None;
        for (id, req, bytes) in rx {
            let cancel = Cancel::new();
            *current.lock().unwrap_or_else(|e| e.into_inner()) = (id, cancel.clone());
            let need = |d: &Option<Document>| d.as_ref().ok_or_else(|| Error::Worker("no file open".into())).map(|_| ());
            let (reply, pixels) = match req {
                Request::Open { password, limits } => match Document::open_in(bytes, password.as_deref(), &Options { limits, fonts: fonts.clone() }, true) {
                    Ok(d) => { let p = d.pages().to_vec(); let r = d.repaired(); doc = Some(d); (Reply::Opened(p, r), Vec::new()) }
                    Err(e) => (Reply::Failed(e), Vec::new()),
                },
                req => match need(&doc).map(|_| doc.as_ref().unwrap_or_else(|| unreachable!())) {
                    Err(e) => (Reply::Failed(e), Vec::new()),
                    Ok(d) => match req {
                        Request::Render(r) => match d.render(&r, Some(&cancel)) {
                            Ok(mut b) => { let px = std::mem::take(&mut b.rgba); (Reply::Rendered(b), px) }
                            Err(e) => (Reply::Failed(e), Vec::new()),
                        },
                        Request::Text(p) => (d.text(p).map_or_else(Reply::Failed, Reply::Text), Vec::new()),
                        Request::Outline => (d.outline().map_or_else(Reply::Failed, Reply::Outline), Vec::new()),
                        Request::Links(p) => (d.links(p).map_or_else(Reply::Failed, Reply::Links), Vec::new()),
                        Request::Annotations(p) => (d.annotations(p).map_or_else(Reply::Failed, Reply::Annotations), Vec::new()),
                        Request::Open { .. } | Request::Cancel(_) => (Reply::Failed(Error::Worker("unexpected request".into())), Vec::new()),
                    },
                },
            };
            if write_frame(&mut out, id, &reply, &pixels).is_err() { break }
        }
    });
    if let Ok(w) = work { let _ = w.join(); }
}

/// The worker process's limits.
#[derive(Clone, Debug)]
pub struct WorkerLimits {
    /// The child's heap cap.
    pub memory: u64,
    /// How long a call may take before the child is killed (rendering stops itself sooner, at
    /// `Limits::time`; this is for what it can't see).
    pub deadline: Duration,
}

impl Default for WorkerLimits {
    fn default() -> Self { WorkerLimits { memory: 1 << 30, deadline: Duration::from_secs(20) } }
}

struct Live {
    child: Child,
    input: ChildStdin,
    replies: Receiver<std::io::Result<(u64, Reply, Vec<u8>)>>,
    /// Set by the stderr reader when the child says it ran out of memory.
    oom: Arc<Mutex<bool>>,
}

/// A PDF open in a worker process. Calls are answered one at a time.
pub struct Client {
    exe: PathBuf,
    file: Arc<Vec<u8>>,
    password: Option<String>,
    limits: Limits,
    worker: WorkerLimits,
    pages: Vec<PageInfo>,
    repaired: bool,
    live: Mutex<(Option<Live>, u64)>,
}

impl Client {
    /// Opens `file` in a worker started from `exe` (the `quiet-pdf-worker` binary, or any binary
    /// that calls `serve` when started with `ARG`).
    pub fn open(exe: impl Into<PathBuf>, file: Vec<u8>, password: Option<&str>, limits: Limits, worker: WorkerLimits) -> Result<Client, Error> {
        let mut c = Client { exe: exe.into(), file: Arc::new(file), password: password.map(str::to_string), limits, worker, pages: Vec::new(), repaired: false, live: Mutex::new((None, 0)) };
        (c.pages, c.repaired) = match c.call(|_| Request::Outline, None, true)? {
            (Reply::Opened(p, r), _) => (p, r),
            _ => return Err(Error::Worker("unexpected reply".into())),
        };
        Ok(c)
    }

    fn spawn(&self) -> Result<Live, Error> {
        let mut child = Command::new(&self.exe).arg(ARG).env("QUIET_PDF_WORKER_MEMORY", self.worker.memory.to_string())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
            .map_err(|e| Error::Worker(format!("can't start {}: {e}", self.exe.display())))?;
        let (input, mut output, mut err) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (tx, replies): (Sender<_>, _) = channel();
        std::thread::spawn(move || {
            let Some(out) = output.as_mut() else { return };
            let mut out = BufReader::new(out);
            loop {
                let r = read_frame::<Reply>(&mut out);
                let stop = r.is_err();
                if tx.send(r).is_err() || stop { break }
            }
        });
        let oom = Arc::new(Mutex::new(false));
        let flag = oom.clone();
        std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(e) = err.as_mut() { let _ = e.read_to_string(&mut s); }
            if s.contains("memory allocation of") || s.contains("quiet-pdf-worker: memory cap") { *flag.lock().unwrap_or_else(|e| e.into_inner()) = true }
        });
        Ok(Live { child, input: input.ok_or_else(|| Error::Worker("no stdin".into()))?, replies, oom })
    }

    /// Sends one request and waits for its reply. `open` is the first call: the file goes with it.
    /// Otherwise a missing child is started and the file reopened first.
    fn call(&self, req: impl Fn(u64) -> Request, cancel: Option<&Cancel>, open: bool) -> Result<(Reply, Vec<u8>), Error> {
        let mut guard = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let (live, next) = &mut *guard;
        let mut started = false;
        if live.is_none() { *live = Some(self.spawn()?); started = true }
        if started && !open {
            *next += 1;
            let id = *next;
            let w = live.as_mut().unwrap_or_else(|| unreachable!());
            self.send(w, id, &Request::Open { password: self.password.clone(), limits: self.limits.clone() }, &self.file).inspect_err(|_| *live = None)?;
            if let (Reply::Failed(e), _) = self.wait(live, id, None)? { return Err(e) }
        }
        *next += 1;
        let id = *next;
        let w = live.as_mut().unwrap_or_else(|| unreachable!());
        if open {
            self.send(w, id, &Request::Open { password: self.password.clone(), limits: self.limits.clone() }, &self.file).inspect_err(|_| *live = None)?;
        } else {
            self.send(w, id, &req(id), &[]).inspect_err(|_| *live = None)?;
        }
        match self.wait(live, id, cancel)? {
            (Reply::Failed(e), _) => Err(e),
            r => Ok(r),
        }
    }

    fn send(&self, w: &mut Live, id: u64, req: &Request, bytes: &[u8]) -> Result<(), Error> {
        write_frame(&mut w.input, id, req, bytes).map_err(|e| Error::Worker(format!("the worker stopped: {e}")))
    }

    fn wait(&self, live: &mut Option<Live>, id: u64, cancel: Option<&Cancel>) -> Result<(Reply, Vec<u8>), Error> {
        let start = web_time::Instant::now();
        let mut cancelled = false;
        loop {
            let w = live.as_mut().ok_or_else(|| Error::Worker("no worker".into()))?;
            if !cancelled && cancel.is_some_and(Cancel::is_cancelled) {
                cancelled = true;
                let _ = write_frame(&mut w.input, 0, &Request::Cancel(id), &[]);
            }
            match w.replies.recv_timeout(Duration::from_millis(20)) {
                Ok(Ok((rid, reply, bytes))) if rid == id => return Ok((reply, bytes)),
                Ok(Ok(_)) => continue, // a reply to a call given up on earlier
                Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => {
                    let mut w = live.take().unwrap_or_else(|| unreachable!());
                    let _ = w.child.wait();
                    // The stderr reader may still be finishing.
                    std::thread::sleep(Duration::from_millis(30));
                    let oom = *w.oom.lock().unwrap_or_else(|e| e.into_inner());
                    return Err(if oom { Error::OutOfMemory } else { Error::Worker("the worker died".into()) });
                }
                Err(RecvTimeoutError::Timeout) => {
                    if start.elapsed() > self.worker.deadline {
                        let mut w = live.take().unwrap_or_else(|| unreachable!());
                        let _ = w.child.kill();
                        let _ = w.child.wait();
                        return Err(Error::TimedOut);
                    }
                }
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(mut w) = self.live.lock().unwrap_or_else(|e| e.into_inner()).0.take() {
            drop(w.input); // closing stdin ends the child's loop
            let _ = w.child.kill();
            let _ = w.child.wait();
        }
    }
}

impl Reader for Client {
    fn pages(&self) -> &[PageInfo] { &self.pages }

    fn render(&self, req: &RenderRequest, cancel: Option<&Cancel>) -> Result<Bitmap, Error> {
        match self.call(|_| Request::Render(req.clone()), cancel, false)? {
            (Reply::Rendered(mut b), px) => {
                if px.len() as u64 != b.width as u64 * b.height as u64 * 4 { return Err(Error::Worker("short pixels".into())) }
                b.rgba = px;
                Ok(b)
            }
            _ => Err(Error::Worker("unexpected reply".into())),
        }
    }

    fn text(&self, page: usize) -> Result<TextPage, Error> {
        match self.call(|_| Request::Text(page), None, false)?.0 { Reply::Text(t) => Ok(t), _ => Err(Error::Worker("unexpected reply".into())) }
    }

    fn outline(&self) -> Result<Vec<OutlineItem>, Error> {
        match self.call(|_| Request::Outline, None, false)?.0 { Reply::Outline(o) => Ok(o), _ => Err(Error::Worker("unexpected reply".into())) }
    }

    fn links(&self, page: usize) -> Result<Vec<Link>, Error> {
        match self.call(|_| Request::Links(page), None, false)?.0 { Reply::Links(l) => Ok(l), _ => Err(Error::Worker("unexpected reply".into())) }
    }

    fn annotations(&self, page: usize) -> Result<Vec<Annotation>, Error> {
        match self.call(|_| Request::Annotations(page), None, false)?.0 { Reply::Annotations(a) => Ok(a), _ => Err(Error::Worker("unexpected reply".into())) }
    }

    fn isolated(&self) -> bool { true }
    fn repaired(&self) -> bool { self.repaired }
}
