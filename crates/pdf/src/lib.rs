//! Quiet's PDF kernel. Opens a file (with its password), lists its pages, renders any region of a
//! page at any scale, reads its text with positions (for selection and search), its outline, links
//! and existing annotations, and adds a highlight by an incremental update that keeps the original
//! bytes in front. No GPUI, and nothing of the engine underneath shows through: callers see this
//! crate's types only, through `Reader`, so the engine can change without them knowing.
//!
//! The engine is hayro (hayro-interpret and hayro-syntax, MIT/Apache-2.0), chosen over zpdf and
//! Darkline's reader-core on 846 test files and 20 of our own (local-docs/handoff/pdf.md). Its CPU
//! renderer is ported into `raster/` so every drawing call goes through a budget (`guard`).
//!
//! PDF is untrusted input. Every call is bounded by `Limits`: canvases and decoded images over a
//! pixel cap are refused before they are allocated, the number of drawing calls, the outline given
//! to the rasteriser, the extra canvases, the transparency layers and the time are capped, a
//! cancelled call stops within a few dozen calls, and an engine panic comes back as `Error::Engine`.
//! On the desktop, open files through `worker::Client`, which runs the same calls in a child process
//! with a memory cap and kills it past a deadline: nothing a file does reaches the app
//! (`Reader::isolated`). A `Document` in the caller's own process (iOS, Android, the web) has no such
//! wall, so it always runs under `Limits::in_process` at most and counts what each page's streams
//! decompress to before hayro decodes them (`budget`): a stream, an image (by the size in its JPEG,
//! JPEG 2000 or fax header) or a page's contents over the cap are refused undecoded. What is left
//! there, and why phones stay off until it is measured on one: time is checked between drawing
//! calls, so a decoder slow on a small input (JPEG 2000, JBIG2) runs past the deadline; memory a
//! decoder takes past its header; hayro keeps each page's decoded contents for the life of the
//! `Document` (reopen to let go); object streams are decoded at open; and 50 nested forms want a
//! stack of 8 MB (call from such a thread).
//!
//! A file that won't open as it is (a download cut before its catalog) is rebuilt from the pages
//! still in it (`repair`, `Reader::repaired`).
//!
//! Space: every rectangle is in the page as shown, in points, origin top left, y down, after the
//! page's rotation and crop box. A render at `scale` maps that space to pixels by `scale`.

mod budget;
mod geometry;
mod guard;
mod objects;
mod raster;
mod repair;
mod text;
// A browser starts no processes: the web build reads in its own worker thread instead.
#[cfg(not(target_family = "wasm"))]
pub mod worker;
mod write;

use hayro_interpret::font::FontQuery;
use hayro_interpret::hayro_cmap::CidFamily;
use hayro_interpret::hayro_syntax::object::ObjectIdentifier;
use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use hayro_interpret::InterpreterSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub use text::TextPage;

/// What one call may cost (see the crate docs).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Limits {
    /// The largest canvas a render or a pattern cell may have, in pixels.
    pub max_pixels: u64,
    /// The largest image the file may ask to decode, in pixels; bigger ones are left out.
    pub max_image_pixels: u64,
    /// Drawing calls in one render.
    pub max_ops: u64,
    /// Outline given to the rasteriser in one render, in pixels of path length: what its memory
    /// grows with (raster/mod.rs, `outline`).
    pub max_ink: f64,
    /// Time for one render.
    pub time: Duration,
    /// Pixels of all the canvases one render may make besides its own (pattern cells, images drawn
    /// through a layer the size of the target): they live until the page is finished. A page of 87
    /// masked images at 1× took 2.8 GB this way (MOZILLA-649676 in the test set).
    #[serde(default = "Limits::default_children")]
    pub max_child_pixels: u64,
    /// Transparency groups times the wide tiles (256 × 4 pixels) of the canvas they are drawn on:
    /// vello writes a group's layer into every wide tile, about 170 bytes each, kept until the page
    /// is finished. 717 groups on a 20 MP page took 2.3 GB this way (MOZILLA-721008 at 2×).
    #[serde(default = "Limits::default_layers")]
    pub max_layer_tiles: u64,
    /// Bytes one page's streams may decompress to, counted before they are decoded. Only in process
    /// (`Document` without a worker): the worker's memory cap covers it there.
    #[serde(default = "Limits::default_decoded")]
    pub max_decoded: u64,
}

impl Default for Limits {
    fn default() -> Self {
        // 64 MP is a 400% tile of an A0 sheet's width; 150 MP images are a 300 dpi A0 scan. An A0
        // street plan of 120 000 strokes is 9 million pixels of outline at 2×; 100 million keeps
        // vello's coverage to a few hundred MB.
        Limits { max_pixels: 64 << 20, max_image_pixels: 150_000_000, max_ops: 4_000_000, max_ink: 1e8, time: Duration::from_secs(15), max_child_pixels: Self::default_children(),
            max_layer_tiles: Self::default_layers(), max_decoded: Self::default_decoded() }
    }
}

impl Limits {
    fn default_decoded() -> u64 { 256 << 20 }
    fn default_children() -> u64 { 1 << 30 }
    fn default_layers() -> u64 { 6_000_000 }

    /// The most a call may cost with no worker around it: what a phone can lose without being
    /// killed. 24 MP is a 2× tile of an A3 page and then some; 40 MP images are a 300 dpi A2 scan;
    /// 256 MB decompressed is fifty pages' worth of scans; 96 MP of extra canvases is 400 MB; 2
    /// million layer tiles are 340 MB (a hundred groups over an A4 page at 4×).
    pub fn in_process() -> Self {
        Limits { max_pixels: 24 << 20, max_image_pixels: 40_000_000, max_ops: 2_000_000, max_ink: 4e7, time: Duration::from_secs(8),
            max_child_pixels: 96 << 20, max_layer_tiles: 2_000_000, max_decoded: 256 << 20 }
    }

    /// The tighter of the two, field by field.
    fn min(&self, o: &Limits) -> Limits {
        Limits { max_pixels: self.max_pixels.min(o.max_pixels), max_image_pixels: self.max_image_pixels.min(o.max_image_pixels), max_ops: self.max_ops.min(o.max_ops),
            max_ink: self.max_ink.min(o.max_ink), time: self.time.min(o.time), max_child_pixels: self.max_child_pixels.min(o.max_child_pixels),
            max_layer_tiles: self.max_layer_tiles.min(o.max_layer_tiles), max_decoded: self.max_decoded.min(o.max_decoded) }
    }
}

/// How fonts a file names but doesn't embed are found. The 14 standard fonts (and a sans, serif or
/// mono stand-in for others) are built in; Chinese, Japanese and Korean ones come from the system.
#[derive(Clone, Default)]
pub struct Fonts {
    /// A CJK font file and face index to use instead of looking in the system's font folders (for
    /// platforms without them: iOS, Android, the web).
    pub cjk: Option<(Arc<Vec<u8>>, u32)>,
}

/// Opening options.
#[derive(Clone, Default)]
pub struct Options {
    pub limits: Limits,
    pub fonts: Fonts,
}

/// Cancels a call in flight, from any thread.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self { Self::default() }
    pub fn cancel(&self) { self.0.store(true, Ordering::Relaxed) }
    pub fn is_cancelled(&self) -> bool { self.0.load(Ordering::Relaxed) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Error {
    /// Not a PDF, or too damaged to read.
    Invalid(String),
    /// The file needs a password, or this one is wrong.
    Password,
    /// Encrypted in a way the engine can't open.
    Encryption(String),
    NoPage(usize),
    /// The canvas asked for (or one the page asks for) is over `Limits::max_pixels`.
    TooLarge,
    /// The page has more than `Limits::max_ops` drawing calls.
    TooComplex,
    TimedOut,
    Cancelled,
    /// The engine failed (a panic inside it, caught).
    Engine(String),
    /// The worker process went over its memory cap.
    OutOfMemory,
    /// The worker process died or couldn't be started.
    Worker(String),
    /// Something this kernel doesn't do (yet), e.g. writing into an encrypted file.
    Unsupported(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for Error {}

/// A rectangle in view space (see the crate docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }

impl Rect {
    pub fn width(&self) -> f32 { self.x1 - self.x0 }
    pub fn height(&self) -> f32 { self.y1 - self.y0 }
    pub fn union(&self, o: &Rect) -> Rect { Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
    pub(crate) fn of(r: kurbo::Rect) -> Rect { Rect { x0: r.x0 as f32, y0: r.y0 as f32, x1: r.x1 as f32, y1: r.y1 as f32 } }
}

/// A page as shown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageInfo {
    /// Points, after rotation.
    pub width: f32,
    pub height: f32,
    /// The page's own clockwise rotation (already applied to width and height).
    pub rotation: u16,
}

/// Pixels of the page rendered at a scale, origin top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderRequest {
    pub page: usize,
    /// Pixels per point: 1.0 is 72 dpi; a 2× screen at 100% is 2.0.
    pub scale: f32,
    /// The part of the page to draw, in pixels at `scale`; the whole page when absent.
    pub region: Option<Region>,
}

impl RenderRequest {
    pub fn page(page: usize, scale: f32) -> Self { RenderRequest { page, scale, region: None } }
    pub fn region(mut self, r: Region) -> Self { self.region = Some(r); self }
}

/// Premultiplied RGBA, 8 bits a channel, rows top to bottom, on an opaque white page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    #[serde(skip)]
    pub rgba: Vec<u8>,
    /// Images left out for being over `Limits::max_image_pixels`.
    pub skipped_images: u32,
}

/// Where a link or an outline entry goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Page(Dest),
    Uri(String),
    /// Another file (GoToR, Launch), as the file names it.
    File(String),
    /// A viewer action by name: NextPage, PrevPage, FirstPage, LastPage.
    Named(String),
}

/// A place in this document: a page, and where on it when the file says (view space).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dest { pub page: usize, pub x: Option<f32>, pub y: Option<f32>, pub zoom: Option<f32> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutlineItem {
    pub title: String,
    pub target: Option<Target>,
    /// Shown expanded when the file opens.
    pub open: bool,
    pub children: Vec<OutlineItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link { pub rect: Rect, pub target: Target }

/// An annotation already in the file (links are `links`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    /// The PDF subtype: Highlight, Underline, StrikeOut, Squiggly, Text, FreeText, Ink, Square…
    pub kind: String,
    pub rect: Rect,
    /// For text markup, the marked boxes (bounding boxes of the file's QuadPoints).
    pub quads: Vec<Rect>,
    /// RGB, 0–1.
    pub color: Option<[f32; 3]>,
    pub contents: Option<String>,
    pub author: Option<String>,
    /// As the file has it (PDF date string).
    pub modified: Option<String>,
}

/// A match of `search`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit { pub page: usize, pub rects: Vec<Rect> }

/// One open PDF: in this process (`Document`) or in a worker process (`worker::Client`).
pub trait Reader: Send + Sync {
    fn pages(&self) -> &[PageInfo];
    fn render(&self, req: &RenderRequest, cancel: Option<&Cancel>) -> Result<Bitmap, Error>;
    fn text(&self, page: usize) -> Result<TextPage, Error>;
    fn outline(&self) -> Result<Vec<OutlineItem>, Error>;
    fn links(&self, page: usize) -> Result<Vec<Link>, Error>;
    fn annotations(&self, page: usize) -> Result<Vec<Annotation>, Error>;
    /// Whether the file is read in a process of its own, so nothing it does can cost the caller its
    /// memory or its life (`worker::Client`); false for a `Document` in the caller's process.
    fn isolated(&self) -> bool;
    /// Whether the file couldn't be read as it is and was rebuilt from the pages left in it (a
    /// download cut short): some pages, links or the outline may be missing.
    fn repaired(&self) -> bool;
}

/// Every place `query` occurs, page by page (case and runs of white space ignored).
pub fn search(doc: &dyn Reader, query: &str, cancel: Option<&Cancel>) -> Result<Vec<Hit>, Error> {
    let mut hits = Vec::new();
    for page in 0..doc.pages().len() {
        if cancel.is_some_and(Cancel::is_cancelled) { return Err(Error::Cancelled) }
        let t = doc.text(page)?;
        hits.extend(t.find(query).into_iter().map(|r| Hit { page, rects: t.rects(r) }));
    }
    Ok(hits)
}

/// A PDF open in this process.
pub struct Document {
    pdf: Pdf,
    pages: Vec<PageInfo>,
    geometry: Vec<geometry::Geometry>,
    ids: HashMap<ObjectIdentifier, usize>,
    settings: InterpreterSettings,
    limits: Limits,
    /// None in a worker process (`worker::serve`), whose memory cap stands in for it.
    budget: Option<budget::Budget>,
    repaired: bool,
}

impl Document {
    /// Opens `data` in this process, under `Limits::in_process` at most (see the crate docs).
    pub fn open(data: Vec<u8>, password: Option<&str>, options: &Options) -> Result<Document, Error> {
        Self::open_in(data, password, options, false)
    }

    /// `isolated`: this is a worker process, the parent bounds its memory and time.
    pub(crate) fn open_in(data: Vec<u8>, password: Option<&str>, options: &Options, isolated: bool) -> Result<Document, Error> {
        let limits = if isolated { options.limits.clone() } else { options.limits.min(&Limits::in_process()) };
        let data = Arc::new(data);
        let first = Self::load(data.clone(), password, &limits);
        // Rebuilt only when it can't be read as it is: a wrong password stays an error.
        let (pdf, geometry, ids, repaired) = match first {
            Err(Error::Invalid(e)) => match repair::rebuild(&data) {
                Some(fixed) => { let (p, g, i) = Self::load(Arc::new(fixed), password, &limits).map_err(|_| Error::Invalid(e))?; (p, g, i, true) }
                None => return Err(Error::Invalid(e)),
            },
            r => { let (p, g, i) = r?; (p, g, i, false) }
        };
        drop(data);
        let pages = geometry.iter().map(|g| PageInfo { width: g.size.0 as f32, height: g.size.1 as f32, rotation: g.rotation }).collect();
        Ok(Document { pdf, pages, geometry, ids, settings: settings(&options.fonts), budget: (!isolated).then(budget::Budget::default), limits, repaired })
    }

    #[allow(clippy::type_complexity)]
    fn load(data: Arc<Vec<u8>>, password: Option<&str>, limits: &Limits) -> Result<(Pdf, Vec<geometry::Geometry>, HashMap<ObjectIdentifier, usize>), Error> {
        let guard = guard::Guard::new(limits, None);
        let pdf = guard.run(|| Pdf::new_with_password(data, password.unwrap_or("")))?.map_err(|e| match e {
            LoadPdfError::Decryption(hayro_interpret::hayro_syntax::DecryptionError::PasswordProtected) => Error::Password,
            LoadPdfError::Decryption(e) => Error::Encryption(e.to_string()),
            LoadPdfError::Invalid => Error::Invalid("not a readable PDF".into()),
        })?;
        let (geometry, ids) = guard.run(|| {
            let pages = pdf.pages();
            let ids = pages.iter().enumerate().filter_map(|(i, p)| Some((p.raw().obj_id()?, i))).collect();
            (pages.iter().map(geometry::of).collect::<Vec<_>>(), ids)
        })?;
        if geometry.is_empty() { return Err(Error::Invalid("no pages".into())) }
        Ok((pdf, geometry, ids))
    }

    /// In process: refuses a page whose streams would decompress past `Limits::max_decoded`.
    fn within_budget(&self, page: usize) -> Result<(), Error> {
        let Some(b) = &self.budget else { return Ok(()) };
        let p = &self.pdf.pages()[page];
        guard::Guard::new(&self.limits, None).run(|| b.page(page, p.raw(), self.limits.max_decoded))?
    }

    /// A copy of the file with a highlight over `rects` (view space) on `page`, appended as an
    /// incremental update: the original bytes come first, unchanged.
    pub fn add_highlight(&self, page: usize, rects: &[Rect], color: [f32; 3], note: Option<&str>) -> Result<Vec<u8>, Error> {
        let g = self.geometry.get(page).ok_or(Error::NoPage(page))?;
        let p = &self.pdf.pages()[page];
        write::highlight(self.pdf.data().as_ref(), p, g, rects, color, note)
    }

    fn page_geometry(&self, page: usize) -> Result<&geometry::Geometry, Error> {
        self.geometry.get(page).ok_or(Error::NoPage(page))
    }
}

impl Reader for Document {
    fn pages(&self) -> &[PageInfo] { &self.pages }

    fn render(&self, req: &RenderRequest, cancel: Option<&Cancel>) -> Result<Bitmap, Error> {
        use vello_cpu::color::palette::css::WHITE;
        let g = self.page_geometry(req.page)?;
        if !(req.scale.is_finite() && req.scale > 0.) { return Err(Error::TooLarge) }
        let s = req.scale as f64;
        let full = Region { x: 0, y: 0, width: (g.size.0 * s).ceil().max(1.) as u32, height: (g.size.1 * s).ceil().max(1.) as u32 };
        let r = req.region.unwrap_or(full);
        // vello's canvases are at most 65535 a side; the pixel cap is far below that anyway.
        if r.width == 0 || r.height == 0 || r.width > u16::MAX as u32 || r.height > u16::MAX as u32
            || r.width as u64 * r.height as u64 > self.limits.max_pixels { return Err(Error::TooLarge) }
        self.within_budget(req.page)?;
        let transform = kurbo::Affine::translate((-r.x as f64, -r.y as f64)) * kurbo::Affine::scale(s) * g.to_view;
        let guard = guard::Guard::new(&self.limits, cancel).in_process(self.budget.as_ref(), self.limits.max_decoded);
        let page = &self.pdf.pages()[req.page];
        let pixmap = guard.run(|| {
            let cache = raster::RenderCache::new();
            let mut ctx = vello_cpu::RenderContext::new(r.width as u16, r.height as u16);
            raster::render_into(page, g.crop, &cache, &self.settings, &raster::RenderSettings::default(), &guard, &mut ctx, transform);
            guard.check();
            ctx.flush();
            let mut pm = vello_cpu::Pixmap::new(r.width as u16, r.height as u16);
            ctx.render_with(&mut pm, &mut vello_cpu::Resources::default(),
                vello_cpu::RasterizerSettings { target_init: vello_cpu::TargetInit::Clear(WHITE), ..Default::default() });
            pm
        })?;
        Ok(Bitmap { width: r.width, height: r.height, rgba: pixmap.take_rgba8(vello_cpu::peniko::ImageAlphaType::AlphaPremultiplied), skipped_images: guard.skipped_images.get() })
    }

    fn text(&self, page: usize) -> Result<TextPage, Error> {
        let g = self.page_geometry(page)?;
        self.within_budget(page)?;
        let guard = guard::Guard::new(&self.limits, None);
        guard.run(|| text::extract(&self.pdf.pages()[page], g, &self.settings, &guard))
    }

    fn outline(&self) -> Result<Vec<OutlineItem>, Error> {
        guard::Guard::new(&self.limits, None).run(|| objects::outline(&self.pdf, &self.ids, &self.geometry))
    }

    fn links(&self, page: usize) -> Result<Vec<Link>, Error> {
        let g = self.page_geometry(page)?;
        guard::Guard::new(&self.limits, None).run(|| objects::links(&self.pdf, &self.pdf.pages()[page], g, &self.ids, &self.geometry))
    }

    fn annotations(&self, page: usize) -> Result<Vec<Annotation>, Error> {
        let g = self.page_geometry(page)?;
        guard::Guard::new(&self.limits, None).run(|| objects::annotations(&self.pdf.pages()[page], g))
    }

    fn isolated(&self) -> bool { false }
    fn repaired(&self) -> bool { self.repaired }
}

/// Where each platform keeps a font with Chinese, Japanese or Korean in it.
const CJK_FONTS: &[(&str, u32)] = &[
    ("/System/Library/Fonts/STHeiti Light.ttc", 0), ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
    ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
    ("C:\\Windows\\Fonts\\msyh.ttc", 0), ("C:\\Windows\\Fonts\\simsun.ttc", 0), ("C:\\Windows\\Fonts\\malgun.ttf", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0), ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 0), ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
];

fn system_cjk(family: &CidFamily) -> Option<(Arc<Vec<u8>>, u32)> {
    // Korean first looks for a Hangul font; the Chinese ones have none.
    let korean = matches!(family, CidFamily::AdobeKorea1);
    let mut order: Vec<&(&str, u32)> = CJK_FONTS.iter().collect();
    if korean { order.sort_by_key(|(p, _)| !(p.contains("Gothic") || p.contains("malgun") || p.contains("Noto"))) }
    order.into_iter().find_map(|(p, i)| std::fs::read(p).ok().map(|d| (Arc::new(d), *i)))
}

/// The system CJK fonts found so far (Korean or not), read once a process: they are tens of MB.
static FOUND: std::sync::Mutex<Option<HashMap<bool, Option<(Arc<Vec<u8>>, u32)>>>> = std::sync::Mutex::new(None);

fn settings(fonts: &Fonts) -> InterpreterSettings {
    let given = fonts.cjk.clone();
    InterpreterSettings {
        font_resolver: Arc::new(move |q| match q {
            FontQuery::Standard(s) => Some(s.get_font_data()),
            FontQuery::Fallback(f) => {
                let cjk = f.character_collection.as_ref().map(|c| &c.family)
                    .filter(|f| matches!(f, CidFamily::AdobeGB1 | CidFamily::AdobeCNS1 | CidFamily::AdobeJapan1 | CidFamily::AdobeKorea1));
                match cjk {
                    Some(family) => {
                        let font = given.clone().or_else(|| {
                            let mut m = FOUND.lock().unwrap_or_else(|e| e.into_inner());
                            m.get_or_insert_default().entry(matches!(family, CidFamily::AdobeKorea1)).or_insert_with(|| system_cjk(family)).clone()
                        });
                        font.map(|(d, i)| (d as hayro_interpret::font::FontData, i)).or_else(|| Some(f.pick_standard_font().get_font_data()))
                    }
                    None => Some(f.pick_standard_font().get_font_data()),
                }
            }
        }),
        ..Default::default()
    }
}
